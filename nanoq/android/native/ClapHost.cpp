#include "ClapHost.h"

#include "AppLog.h"
#include "MidiDevices.h"

#include <android/log.h>
#include <unistd.h>

#include <cstdio>
#include <cstring>
#include <string>

// Nano Q's plugin, linked into the app's library (nanoq/src/clap_entry.cpp).
extern "C" const clap_plugin_entry_t clap_entry;

namespace nanoq::android
{
namespace
{
thread_local bool tAudioThread = false;
pid_t gMainThread = 0;

ClapHost& Self(const clap_host_t* host)
{
    return *static_cast<ClapHost*>(host->host_data);
}

// ── Host extensions ────────────────────────────────────────────────────────────
// What QPlug and Nano Q ask for. A standalone app has no automation, no project to mark dirty
// and no window to resize, so most of it is acknowledging (as the iOS app's).

void ParamsRescan(const clap_host_t*, clap_param_rescan_flags) {}
void ParamsClear(const clap_host_t*, clap_id, clap_param_clear_flags) {}
void ParamsRequestFlush(const clap_host_t*) {}
const clap_host_params_t kParams = {ParamsRescan, ParamsClear, ParamsRequestFlush};

void GuiResizeHintsChanged(const clap_host_t*) {}
// The view fills the screen; the app decides its size, not the plugin.
bool GuiRequestResize(const clap_host_t*, uint32_t, uint32_t)
{
    return false;
}
bool GuiRequestShow(const clap_host_t*)
{
    return true;
}
bool GuiRequestHide(const clap_host_t*)
{
    return false;
}
void GuiClosed(const clap_host_t*, bool) {}
const clap_host_gui_t kGui = {GuiResizeHintsChanged, GuiRequestResize, GuiRequestShow, GuiRequestHide, GuiClosed};

void StateMarkDirty(const clap_host_t*) {}
const clap_host_state_t kState = {StateMarkDirty};

void LatencyChanged(const clap_host_t*) {}
const clap_host_latency_t kLatency = {LatencyChanged};

void Log(const clap_host_t*, clap_log_severity severity, const char* msg)
{
    __android_log_print(severity >= CLAP_LOG_ERROR ? ANDROID_LOG_ERROR : ANDROID_LOG_INFO, "NanoQ", "plugin [%d] %s",
                        int(severity), msg != nullptr ? msg : "");
}
const clap_host_log_t kLog = {Log};

bool IsMainThread(const clap_host_t*)
{
    return gettid() == gMainThread;
}
bool IsAudioThread(const clap_host_t*)
{
    return tAudioThread;
}
const clap_host_thread_check_t kThreadCheck = {IsMainThread, IsAudioThread};

// ── Events ─────────────────────────────────────────────────────────────────────
// MIDI is all that arrives from a host here (no automation), and what the plugin sends back, the
// GUI's parameter gestures, has nowhere to go.

bool DropEvent(const clap_output_events_t*, const clap_event_header_t*)
{
    return true;
}
const clap_output_events_t kDropEvents = {nullptr, DropEvent};

constexpr uint32_t kChannels = 2;

// Where the plugin reads its input when there is none (no microphone permission).
constexpr uint32_t kSilenceFrames = 4096;
float gSilence[kSilenceFrames] = {};
} // namespace

ClapHost::ClapHost()
{
    mHost.clap_version = CLAP_VERSION;
    mHost.host_data = this;
    mHost.name = "Soundshed Nano Q (Android)";
    mHost.vendor = "Soundshed";
    mHost.url = "https://soundshed.com";
    mHost.version = NANOQ_VERSION;
    mHost.get_extension = GetExtension;
    mHost.request_restart = RequestRestart;
    mHost.request_process = RequestProcess;
    mHost.request_callback = RequestCallback;
}

ClapHost::~ClapHost()
{
    Unload();
}

bool ClapHost::Load(const char* libraryPath)
{
    if (mPlugin != nullptr)
        return true;

    gMainThread = gettid();
    mEntry = &clap_entry;
    if (!mEntry->init(libraryPath != nullptr ? libraryPath : ""))
    {
        mEntry = nullptr;
        return false;
    }

    const auto* factory = static_cast<const clap_plugin_factory_t*>(mEntry->get_factory(CLAP_PLUGIN_FACTORY_ID));
    if (factory == nullptr || factory->get_plugin_count(factory) == 0)
        return false;
    const auto* descriptor = factory->get_plugin_descriptor(factory, 0);
    if (descriptor == nullptr)
        return false;

    mPlugin = factory->create_plugin(factory, &mHost, descriptor->id);
    if (mPlugin == nullptr)
        return false;
    if (!mPlugin->init(mPlugin))
    {
        mPlugin->destroy(mPlugin);
        mPlugin = nullptr;
        return false;
    }
    mGui = static_cast<const clap_plugin_gui_t*>(mPlugin->get_extension(mPlugin, CLAP_EXT_GUI));
    mState = static_cast<const clap_plugin_state_t*>(mPlugin->get_extension(mPlugin, CLAP_EXT_STATE));
    return true;
}

bool ClapHost::SaveState(const char* path)
{
    if (mPlugin == nullptr || mState == nullptr)
        return false;
    // Written beside and renamed over, so a kill mid-write leaves the last good state.
    const std::string temp = std::string(path) + ".tmp";
    FILE* file = std::fopen(temp.c_str(), "wb");
    if (file == nullptr)
        return false;
    clap_ostream_t stream{};
    stream.ctx = file;
    stream.write = [](const clap_ostream_t* s, const void* data, uint64_t size) -> int64_t {
        return int64_t(std::fwrite(data, 1, size_t(size), static_cast<FILE*>(s->ctx)));
    };
    const bool ok = mState->save(mPlugin, &stream);
    const bool closed = std::fclose(file) == 0;
    if (!ok || !closed || std::rename(temp.c_str(), path) != 0)
    {
        std::remove(temp.c_str());
        return false;
    }
    return true;
}

bool ClapHost::LoadState(const char* path)
{
    if (mPlugin == nullptr || mState == nullptr)
        return false;
    FILE* file = std::fopen(path, "rb");
    if (file == nullptr)
        return false;
    clap_istream_t stream{};
    stream.ctx = file;
    stream.read = [](const clap_istream_t* s, void* data, uint64_t size) -> int64_t {
        auto* f = static_cast<FILE*>(s->ctx);
        const auto n = std::fread(data, 1, size_t(size), f);
        return n == 0 && std::ferror(f) ? -1 : int64_t(n);
    };
    const bool ok = mState->load(mPlugin, &stream);
    std::fclose(file);
    return ok;
}

void ClapHost::Unload()
{
    DetachView();
    Deactivate();
    if (mPlugin != nullptr)
    {
        mPlugin->destroy(mPlugin);
        mPlugin = nullptr;
    }
    if (mEntry != nullptr)
    {
        mEntry->deinit();
        mEntry = nullptr;
    }
    mCallbackQueued = false;
}

bool ClapHost::Activate(double sampleRate, uint32_t maxFrames)
{
    if (mPlugin == nullptr)
        return false;
    if (mActive)
        Deactivate();
    mProcessing = false;
    // Nothing pressed while the sound was off should happen now.
    DropMidiInput();
    mActive = mPlugin->activate(mPlugin, sampleRate, 1, maxFrames);
    return mActive;
}

void ClapHost::Deactivate()
{
    if (mPlugin == nullptr || !mActive)
        return;
    // The streams have stopped, so no data callback can be running: the audio thread's last
    // call is over, and stop_processing can come from here.
    if (mProcessing)
        mPlugin->stop_processing(mPlugin);
    mProcessing = false;
    mPlugin->deactivate(mPlugin);
    mActive = false;
}

void ClapHost::TakeMidiInput()
{
    MidiMessage message;
    for (mMidiCount = 0; mMidiCount < mMidi.size() && PopMidiInput(message); ++mMidiCount)
    {
        auto& event = mMidi[mMidiCount];
        event = {};
        event.header.size = sizeof(event);
        event.header.space_id = CLAP_CORE_EVENT_SPACE_ID;
        event.header.type = CLAP_EVENT_MIDI;
        event.header.flags = CLAP_EVENT_IS_LIVE;
        event.data[0] = message.status;
        event.data[1] = message.data1;
        event.data[2] = message.data2;
    }
}

void ClapHost::Process(const float* const* in, float* const* out, uint32_t frames)
{
    tAudioThread = true;
    if (mPlugin == nullptr || !mActive)
    {
        for (uint32_t ch = 0; ch < kChannels; ++ch)
            std::memset(out[ch], 0, frames * sizeof(float));
        return;
    }
    if (!mProcessing)
        mProcessing = mPlugin->start_processing(mPlugin);

    const float* silence[kChannels] = {gSilence, gSilence};
    if (in == nullptr && frames > kSilenceFrames)
    {
        for (uint32_t ch = 0; ch < kChannels; ++ch)
            std::memset(out[ch], 0, frames * sizeof(float));
        return;
    }

    clap_audio_buffer_t input{};
    input.data32 = const_cast<float**>(in != nullptr ? in : silence);
    input.channel_count = kChannels;

    clap_audio_buffer_t output{};
    output.data32 = const_cast<float**>(out);
    output.channel_count = kChannels;

    TakeMidiInput();
    clap_input_events_t events{};
    events.ctx = this;
    events.size = [](const clap_input_events_t* list) { return static_cast<const ClapHost*>(list->ctx)->mMidiCount; };
    events.get = [](const clap_input_events_t* list, uint32_t index) -> const clap_event_header_t* {
        const auto& self = *static_cast<const ClapHost*>(list->ctx);
        return index < self.mMidiCount ? &self.mMidi[index].header : nullptr;
    };

    clap_process_t process{};
    process.steady_time = int64_t(mSteadyTime);
    process.frames_count = frames;
    process.transport = nullptr;
    process.audio_inputs = &input;
    process.audio_outputs = &output;
    process.audio_inputs_count = 1;
    process.audio_outputs_count = 1;
    process.in_events = &events;
    process.out_events = &kDropEvents;

    mPlugin->process(mPlugin, &process);
    mSteadyTime += frames;
}

bool ClapHost::AttachView(void* parent, uint32_t width, uint32_t height)
{
    if (mPlugin == nullptr || mGui == nullptr || parent == nullptr)
        return false;
    // QPlug speaks X11 everywhere but Windows and Apple; the "window id" is the activity's
    // window object (nanoq/android/q_plug_host_view.cpp).
    if (!mGuiCreated)
    {
        if (!mGui->is_api_supported(mPlugin, CLAP_WINDOW_API_X11, false))
            return false;
        if (!mGui->create(mPlugin, CLAP_WINDOW_API_X11, false))
            return false;
        mGuiCreated = true;
    }

    clap_window_t window{};
    window.api = CLAP_WINDOW_API_X11;
    window.x11 = static_cast<clap_xwnd>(reinterpret_cast<uintptr_t>(parent));
    if (!mGui->set_parent(mPlugin, &window))
        return false;
    ResizeView(width, height);
    mGui->show(mPlugin);
    return true;
}

void ClapHost::ResizeView(uint32_t width, uint32_t height)
{
    if (mPlugin == nullptr || mGui == nullptr || !mGuiCreated || width == 0 || height == 0)
        return;
    // The plugin keeps a size inside its limits; the view fills the window whatever it answers,
    // so a refusal only means its layout is clamped.
    uint32_t w = width, h = height;
    if (mGui->can_resize(mPlugin))
        mGui->adjust_size(mPlugin, &w, &h);
    mGui->set_size(mPlugin, w, h);
}

void ClapHost::DetachView()
{
    if (mPlugin != nullptr && mGui != nullptr && mGuiCreated)
    {
        mGui->hide(mPlugin);
        mGui->destroy(mPlugin);
    }
    mGuiCreated = false;
}

void ClapHost::RunMainThreadCallbacks()
{
    if (mPlugin != nullptr && mCallbackQueued.exchange(false))
        mPlugin->on_main_thread(mPlugin);
}

const void* ClapHost::GetExtension(const clap_host_t*, const char* id)
{
    if (id == nullptr)
        return nullptr;
    if (std::strcmp(id, CLAP_EXT_PARAMS) == 0)
        return &kParams;
    if (std::strcmp(id, CLAP_EXT_GUI) == 0)
        return &kGui;
    if (std::strcmp(id, CLAP_EXT_STATE) == 0)
        return &kState;
    if (std::strcmp(id, CLAP_EXT_LATENCY) == 0)
        return &kLatency;
    if (std::strcmp(id, CLAP_EXT_LOG) == 0)
        return &kLog;
    if (std::strcmp(id, CLAP_EXT_THREAD_CHECK) == 0)
        return &kThreadCheck;
    return nullptr;
}

// A restart (new latency, new ports) needs the audio stopped and the plugin reactivated; Nano
// Q's ports never change, and its latency is reported to nobody here.
void ClapHost::RequestRestart(const clap_host_t*) {}

// The streams run whenever the app does.
void ClapHost::RequestProcess(const clap_host_t*) {}

// Any thread. Run at the next display frame (RunMainThreadCallbacks): one queued call covers
// any number of requests.
void ClapHost::RequestCallback(const clap_host_t* host)
{
    Self(host).mCallbackQueued = true;
}
} // namespace nanoq::android
