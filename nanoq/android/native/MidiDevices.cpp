#include "MidiDevices.h"

#include "AppLog.h"
#include "MidiOutQueue.h"
#include "StandaloneDevices.h"
#include "i18n/Strings.h"

#include <jni.h>
#include <nlohmann/json.hpp>

#include <algorithm>
#include <array>
#include <atomic>
#include <cstdint>
#include <mutex>
#include <string>
#include <string_view>

namespace nanoq::android
{
namespace
{
// The queue has one producer; each port has a thread of its own, so they take turns. The audio
// thread never touches the mutex.
std::mutex gInputMutex;
MidiOutQueue<256, 3> gInput;

// The Java object, while the activity is alive. Main thread only, but for the flag.
JavaVM* gJvm = nullptr;
jobject gDevices = nullptr;
jmethodID gState = nullptr;
jmethodID gSetInputEnabled = nullptr;
jmethodID gSetOutput = nullptr;
jmethodID gIsOutputOpen = nullptr;
jmethodID gSend = nullptr;
jmethodID gReadSetting = nullptr;
jmethodID gWriteSetting = nullptr;
std::atomic<bool> gChanged{false};

/// The main thread's environment, or null with no Java object to call.
JNIEnv* Env()
{
    JNIEnv* env = nullptr;

    if (gJvm == nullptr || gDevices == nullptr ||
        gJvm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK)
    {
        return nullptr;
    }

    return env;
}

bool Failed(JNIEnv* env)
{
    if (!env->ExceptionCheck())
    {
        return false;
    }

    env->ExceptionDescribe();
    env->ExceptionClear();
    return true;
}

// Text crosses as UTF-8 bytes: JNI's own strings are modified UTF-8, and a device can be called
// anything.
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

std::string TakeBytes(JNIEnv* env, jobject object)
{
    std::string text;

    if (Failed(env) || object == nullptr)
    {
        return text;
    }

    auto bytes = static_cast<jbyteArray>(object);
    text.resize(static_cast<std::size_t>(env->GetArrayLength(bytes)));
    env->GetByteArrayRegion(bytes, 0, static_cast<jsize>(text.size()), reinterpret_cast<jbyte*>(text.data()));
    env->DeleteLocalRef(bytes);
    return text;
}

class AndroidDevices final : public DeviceBackend
{
public:
    [[nodiscard]] bool ControlsAudio() const override
    {
        return false;
    }

    [[nodiscard]] bool TakeDevicesChanged() override
    {
        return gChanged.exchange(false);
    }

    [[nodiscard]] DeviceSnapshot Snapshot(bool) override
    {
        DeviceSnapshot s;
        JNIEnv* env = Env();

        if (env == nullptr)
        {
            return s;
        }

        // {"inputs": [{"name", "enabled"}], "outputs": [name]}
        const auto state =
            nlohmann::json::parse(TakeBytes(env, env->CallObjectMethod(gDevices, gState)), nullptr, false);

        if (!state.is_object())
        {
            return s;
        }

        for (const auto& input : state.value("inputs", nlohmann::json::array()))
        {
            s.midiInputs.push_back(input.value("name", ""));
            s.midiEnabled.push_back(input.value("enabled", false));
        }

        for (const auto& output : state.value("outputs", nlohmann::json::array()))
        {
            s.midiOutputs.push_back(output.get<std::string>());
        }

        return s;
    }

    std::string SetMidiInput(const std::string& name, bool enabled) override
    {
        if (JNIEnv* env = Env())
        {
            jbyteArray bytes = ToBytes(env, name);
            env->CallVoidMethod(gDevices, gSetInputEnabled, bytes, enabled ? JNI_TRUE : JNI_FALSE);
            Failed(env);
            env->DeleteLocalRef(bytes);
        }

        return {};
    }

    // Android opens a device in its own time: with no error and MidiOutputOpen still false, it is on
    // its way, and StandaloneDevices looks again.
    std::string SetMidiOutput(const std::string& name) override
    {
        JNIEnv* env = Env();

        if (env == nullptr)
        {
            return name.empty() ? std::string() : guitarfx::Tr("app.thereIsNoMidiSystem");
        }

        jbyteArray bytes = ToBytes(env, name);
        const bool found = env->CallBooleanMethod(gDevices, gSetOutput, bytes) == JNI_TRUE;
        const bool failed = Failed(env);
        env->DeleteLocalRef(bytes);

        if (name.empty() || (found && !failed))
        {
            return {};
        }

        return guitarfx::Tr("app.thereIsNoMidiOutput", {{"name", name}});
    }

    [[nodiscard]] bool MidiOutputOpen() const override
    {
        JNIEnv* env = Env();

        if (env == nullptr)
        {
            return false;
        }

        const bool open = env->CallBooleanMethod(gDevices, gIsOutputOpen) == JNI_TRUE;
        return !Failed(env) && open;
    }

    void SendMidiOutput(std::span<const std::uint8_t> message) override
    {
        if (JNIEnv* env = Env())
        {
            jbyteArray bytes = ToBytes(env, {reinterpret_cast<const char*>(message.data()), message.size()});
            env->CallVoidMethod(gDevices, gSend, bytes);
            Failed(env);
            env->DeleteLocalRef(bytes);
        }
    }

    [[nodiscard]] std::string ReadSetting(const std::string& key) override
    {
        JNIEnv* env = Env();

        if (env == nullptr)
        {
            return {};
        }

        jbyteArray bytes = ToBytes(env, key);
        auto value = TakeBytes(env, env->CallObjectMethod(gDevices, gReadSetting, bytes));
        env->DeleteLocalRef(bytes);
        return value;
    }

    void WriteSetting(const std::string& key, const std::string& value) override
    {
        if (JNIEnv* env = Env())
        {
            jbyteArray keyBytes = ToBytes(env, key);
            jbyteArray valueBytes = ToBytes(env, value);
            env->CallVoidMethod(gDevices, gWriteSetting, keyBytes, valueBytes);
            Failed(env);
            env->DeleteLocalRef(keyBytes);
            env->DeleteLocalRef(valueBytes);
        }
    }

    // ── Audio: Android's, not the app's ─────────────────────────────────────────
    // No UI offers these where ControlsAudio is false.
    std::string SetApi(const std::string&) override
    {
        return {};
    }
    std::string SetDevice(bool, const std::string&) override
    {
        return {};
    }
    std::string SetLinkedDevice(const std::string&) override
    {
        return {};
    }
    std::string SetSampleRate(int) override
    {
        return {};
    }
    std::string SetBufferSize(int) override
    {
        return {};
    }
    std::string Restart() override
    {
        return {};
    }
    [[nodiscard]] int StreamLatencySamples() override
    {
        return 0;
    }
    [[nodiscard]] int Dropouts() override
    {
        return -1;
    }
};

const bool gRegistered = [] {
    static AndroidDevices devices;
    RegisterDeviceBackend(&devices);
    return true;
}();
} // namespace

bool PopMidiInput(MidiMessage& out)
{
    MidiOutQueue<256, 3>::Message message;

    if (!gInput.Pop(message))
    {
        return false;
    }

    out = {message.bytes[0], message.bytes[1], message.bytes[2]};
    return true;
}

void DropMidiInput()
{
    MidiMessage dropped;

    while (PopMidiInput(dropped))
    {
    }
}
} // namespace nanoq::android

using namespace nanoq::android;

extern "C"
{
/// Main thread: this object has the ports from now on.
JNIEXPORT void JNICALL Java_com_soundshed_audio_MidiDevices_nativeAttach(JNIEnv* env, jobject self)
{
    env->GetJavaVM(&gJvm);

    if (gDevices != nullptr)
    {
        env->DeleteGlobalRef(gDevices);
    }

    gDevices = env->NewGlobalRef(self);
    jclass type = env->GetObjectClass(self);
    gState = env->GetMethodID(type, "state", "()[B");
    gSetInputEnabled = env->GetMethodID(type, "setInputEnabled", "([BZ)V");
    gSetOutput = env->GetMethodID(type, "setOutput", "([B)Z");
    gIsOutputOpen = env->GetMethodID(type, "isOutputOpen", "()Z");
    gSend = env->GetMethodID(type, "send", "([B)V");
    gReadSetting = env->GetMethodID(type, "readSetting", "([B)[B");
    gWriteSetting = env->GetMethodID(type, "writeSetting", "([B[B)V");
    env->DeleteLocalRef(type);
    gChanged = true;
}

/// Main thread. Another activity's object may have taken over already; it stays.
JNIEXPORT void JNICALL Java_com_soundshed_audio_MidiDevices_nativeDetach(JNIEnv* env, jobject self)
{
    if (gDevices != nullptr && env->IsSameObject(gDevices, self))
    {
        env->DeleteGlobalRef(gDevices);
        gDevices = nullptr;
    }
}

/// Main thread: a port came, went, or would not open.
JNIEXPORT void JNICALL Java_com_soundshed_audio_MidiDevices_nativeDevicesChanged(JNIEnv*, jclass)
{
    gChanged = true;
}

JNIEXPORT jlong JNICALL Java_com_soundshed_audio_MidiDevices_nativeCreateParser(JNIEnv*, jclass)
{
    return static_cast<jlong>(reinterpret_cast<std::intptr_t>(new nanoq::MidiStreamParser()));
}

JNIEXPORT void JNICALL Java_com_soundshed_audio_MidiDevices_nativeDestroyParser(JNIEnv*, jclass, jlong parser)
{
    delete reinterpret_cast<nanoq::MidiStreamParser*>(static_cast<std::intptr_t>(parser));
}

/// The port's own thread. Java never calls this and nativeDestroyParser together.
JNIEXPORT void JNICALL Java_com_soundshed_audio_MidiDevices_nativeReceive(JNIEnv* env, jclass, jlong parser,
                                                                          jbyteArray bytes, jint offset, jint count)
{
    auto& stream = *reinterpret_cast<nanoq::MidiStreamParser*>(static_cast<std::intptr_t>(parser));
    std::array<jbyte, 256> chunk;

    while (count > 0)
    {
        const auto size = std::min<jint>(count, static_cast<jint>(chunk.size()));
        env->GetByteArrayRegion(bytes, offset, size, chunk.data());

        if (env->ExceptionCheck())
        {
            return; // out of the array's bounds: Java throws it
        }

        const std::lock_guard lock(gInputMutex);
        stream.Parse({reinterpret_cast<const std::uint8_t*>(chunk.data()), static_cast<std::size_t>(size)},
                     [](const nanoq::MidiMessage& m) {
                         const std::array<std::uint8_t, 3> message{m.status, m.data1, m.data2};
                         gInput.Push(message);
                     });
        offset += size;
        count -= size;
    }
}
}
