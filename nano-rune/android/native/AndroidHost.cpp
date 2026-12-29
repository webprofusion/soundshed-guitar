// The native side of SoundshedRuneActivity: the audio device under the engine, and the Java calls
// the engine makes. The UI is not here: Rune's own Android host draws it (libsoundshed_nano_rune_ui.so).

#include "AndroidHost.h"

#include "JniHelpers.h"

#include "AndroidUsbAudioPath.h"
#include "AppLog.h"
#include "AudioIO.h"
#include "AudioProcessor.h"
#include "EngineMidiOutput.h"
#include "Log.h"
#include "MidiDevices.h"
#include "NoDenormals.h"

#include <android/log.h>
#include <jni.h>

#include <algorithm>
#include <atomic>
#include <cstdarg>
#include <cstdio>
#include <mutex>
#include <optional>
#include <utility>
#include <vector>

namespace nanoq::android
{
// AudioIO's lines go to this app's logcat tag.
void AppLog(const char* format, ...)
{
    va_list args;
    va_start(args, format);
    __android_log_vprint(ANDROID_LOG_INFO, "SoundshedRune", format, args);
    va_end(args);
}
} // namespace nanoq::android

namespace nanoq
{
// StandaloneDevices' lines, likewise.
void Log(const std::string& line)
{
    android::AppLog("%s", line.c_str());
}
} // namespace nanoq

namespace soundshed::rune_bridge::android
{
using nanoq::android::AppLog;

namespace
{
JavaVM* gJvm = nullptr;
jclass gActivityClass = nullptr;
jmethodID gOpenUrl = nullptr;

/// Between AudioIO and the engine.
class EngineProcessor final : public nanoq::android::AudioProcessor
{
public:
    explicit EngineProcessor(EngineAudio engine) : mEngine(std::move(engine)) {}

    bool Activate(double sampleRate, uint32_t maxFrames) override
    {
        for (auto& channel : mSilence)
        {
            channel.assign(maxFrames, 0.0f);
        }

        // Nothing pressed while the sound was off should happen now.
        nanoq::android::DropMidiInput();
        mEngine.prepare(sampleRate, static_cast<int>(maxFrames));
        mActive = true;
        return true;
    }

    void Deactivate() override
    {
        if (mActive.exchange(false))
        {
            mEngine.reset();
        }
    }

    bool IsActive() const override
    {
        return mActive.load();
    }

    void Process(const float* const* in, float* const* out, uint32_t frames) override
    {
        const nanoq::ScopedNoDenormals noDenormals;

        float* inputs[2];
        float* outputs[2];

        for (int ch = 0; ch < 2; ++ch)
        {
            if (in != nullptr)
            {
                // AudioIO's own buffer, which it fills afresh for each block.
                inputs[ch] = const_cast<float*>(in[ch]);
            }
            else
            {
                std::fill_n(mSilence[ch].begin(), frames, 0.0f);
                inputs[ch] = mSilence[ch].data();
            }

            outputs[ch] = out[ch];
            std::fill_n(outputs[ch], frames, 0.0f);
        }

        const bool active = mActive.load(std::memory_order_acquire);

        for (nanoq::MidiMessage message; active && nanoq::android::PopMidiInput(message);)
        {
            mEngine.controller->EnqueueMidi({message.status, message.data1, message.data2, 0});
        }

        if (!active || !mEngine.controller->ProcessAudio(inputs, outputs, static_cast<int>(frames)))
        {
            for (float* output : outputs)
            {
                std::fill_n(output, frames, 0.0f);
            }
        }

        if (active)
        {
            nanoq::QueueEngineMidiOutput(*mEngine.controller, *mEngine.devices);
        }
    }

    void PumpDevices()
    {
        mEngine.devices->Pump();
    }

private:
    EngineAudio mEngine;
    std::atomic<bool> mActive{false};
    std::vector<float> mSilence[2];
};

// The audio follows two things that come and go separately: the engine, which lives as long as the
// UI's state, and the activity, which wants sound while it is on screen. All of it is used on the
// main thread; the mutex is for an engine that is destroyed on another.
struct Audio
{
    std::recursive_mutex mutex;
    std::unique_ptr<EngineProcessor> processor;
    std::unique_ptr<nanoq::android::AudioIO> io;
    bool wanted = false;
    bool withInput = false;
    double retryAt = 0;
};

Audio& TheAudio()
{
    static Audio audio;
    return audio;
}

/// How long to leave a device that would not open before trying it again.
constexpr double kRetrySeconds = 2.0;
} // namespace

JNIEnv* Env()
{
    if (gJvm == nullptr)
    {
        return nullptr;
    }

    JNIEnv* env = nullptr;

    if (gJvm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) == JNI_OK)
    {
        return env;
    }

    if (gJvm->AttachCurrentThread(&env, nullptr) != JNI_OK)
    {
        return nullptr;
    }

    // Detaches when the thread ends: a thread that ends attached aborts the process.
    struct Detach
    {
        ~Detach()
        {
            gJvm->DetachCurrentThread();
        }
    };
    thread_local const Detach detach;
    (void)detach;
    return env;
}

jbyteArray ToBytes(JNIEnv* env, std::string_view text)
{
    const auto size = static_cast<jsize>(text.size());
    jbyteArray bytes = env->NewByteArray(size);

    if (bytes != nullptr && size > 0)
    {
        env->SetByteArrayRegion(bytes, 0, size, reinterpret_cast<const jbyte*>(text.data()));
    }

    return bytes;
}

std::string FromBytes(JNIEnv* env, jbyteArray bytes)
{
    std::string text;

    if (bytes != nullptr)
    {
        text.resize(static_cast<size_t>(env->GetArrayLength(bytes)));
        env->GetByteArrayRegion(bytes, 0, static_cast<jsize>(text.size()), reinterpret_cast<jbyte*>(text.data()));
    }

    return text;
}

bool ClearException(JNIEnv* env)
{
    if (!env->ExceptionCheck())
    {
        return false;
    }

    env->ExceptionDescribe();
    env->ExceptionClear();
    return true;
}

void AttachEngine(EngineAudio engine)
{
    auto& audio = TheAudio();
    const std::lock_guard lock(audio.mutex);
    audio.io.reset();
    audio.processor = std::make_unique<EngineProcessor>(std::move(engine));
    audio.io = std::make_unique<nanoq::android::AudioIO>(*audio.processor);
    audio.retryAt = 0;
}

void DetachEngine()
{
    auto& audio = TheAudio();
    const std::lock_guard lock(audio.mutex);
    // Stops the streams and waits for the last callback.
    audio.io.reset();
    audio.processor.reset();
}

void OpenUrl(const std::string& url)
{
    JNIEnv* env = Env();

    if (env == nullptr || gActivityClass == nullptr)
    {
        return;
    }

    jbyteArray bytes = ToBytes(env, url);
    env->CallStaticVoidMethod(gActivityClass, gOpenUrl, bytes);
    ClearException(env);
    env->DeleteLocalRef(bytes);
}
} // namespace soundshed::rune_bridge::android

using namespace soundshed::rune_bridge::android;

extern "C"
{
JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM* vm, void*)
{
    gJvm = vm;
    JNIEnv* env = nullptr;

    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK)
    {
        return JNI_ERR;
    }

    jclass activity = env->FindClass("com/soundshed/rune/SoundshedRuneActivity");

    if (activity == nullptr)
    {
        return JNI_ERR;
    }

    gActivityClass = static_cast<jclass>(env->NewGlobalRef(activity));
    gOpenUrl = env->GetStaticMethodID(gActivityClass, "openUrl", "([B)V");
    env->DeleteLocalRef(activity);

    if (gOpenUrl == nullptr || !BindHttp(env))
    {
        return JNI_ERR;
    }

    return JNI_VERSION_1_6;
}

/// The activity came on screen, or went: whether it wants sound, and may use the microphone.
JNIEXPORT void JNICALL Java_com_soundshed_rune_SoundshedRuneActivity_nativeSetAudio(JNIEnv*, jclass, jboolean wanted,
                                                                                   jboolean withInput)
{
    auto& audio = TheAudio();
    const std::lock_guard lock(audio.mutex);
    const bool inputChanged = audio.withInput != (withInput == JNI_TRUE);
    audio.wanted = wanted == JNI_TRUE;
    audio.withInput = withInput == JNI_TRUE;
    audio.retryAt = 0;

    if (audio.io && audio.io->Running() && (!audio.wanted || inputChanged))
    {
        audio.io->Stop();
    }
}

/// Several times a second while the activity is on screen: opens the device once the engine is
/// there, and reopens it after it was lost.
JNIEXPORT void JNICALL Java_com_soundshed_rune_SoundshedRuneActivity_nativePollAudio(JNIEnv*, jclass,
                                                                                    jlong nowMillis)
{
    auto& audio = TheAudio();
    const std::lock_guard lock(audio.mutex);

    if (audio.processor)
    {
        audio.processor->PumpDevices();
    }

    if (!audio.io || !audio.wanted)
    {
        return;
    }

    const double now = static_cast<double>(nowMillis) * 1e-3;

    if (audio.io->Running())
    {
        audio.io->Poll(now);
        return;
    }

    if (now < audio.retryAt)
    {
        return;
    }

    // Reopens on the path now allowed when a USB interface that AAudio's MMAP path mangles comes or
    // goes. Set here, and not cleared: it looks the streams up each time.
    soundshed::android_audio::SetUsbAudioPathHandler([] {
        auto& current = TheAudio();
        const std::lock_guard handlerLock(current.mutex);

        if (current.io)
        {
            current.io->Restart();
        }
    });

    if (!audio.io->Start(audio.withInput))
    {
        audio.retryAt = now + kRetrySeconds;
    }
}
}
