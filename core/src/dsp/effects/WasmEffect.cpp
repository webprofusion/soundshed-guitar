#include "dsp/effects/WasmEffect.h"

#include "dsp/effects/WasmDescriptor.h"
#include "dsp/effects/WasmPlatform.h"

#include "dsp/FiniteCheck.h"
#include "resources/CustomEffectLibrary.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"
#include "util/Sha256.h"

#include <algorithm>
#include <atomic>
#include <cctype>
#include <chrono>
#include <condition_variable>
#include <map>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <cwctype>
#include <list>
#include <memory>
#include <mutex>
#include <optional>
#include <random>
#include <sstream>
#include <string_view>
#include <thread>
#include <unordered_set>
#include <utility>

#include <nlohmann/json.hpp>

namespace guitarfx
{
namespace
{
using wasm_descriptor::BuildDescriptorFromEntries;
using wasm_descriptor::IsAsciiDigit;
using wasm_descriptor::IsAsciiLetter;
using wasm_descriptor::kAbiMigrationHint;
using wasm_descriptor::ParseDescriptorBlob;

constexpr std::size_t kModuleSlot = 0;

// The shared engine's epoch advances once per tick; a deadline is a number of ticks.
constexpr std::chrono::milliseconds kEpochTick{10};
// Instantiation (the start function), the descriptor exports, prepare, the buffer and the latency
// query run off the audio thread and may do real work, such as parsing a resource. They share one
// budget per load, so a module can't take it once per call; the 32-bit interpreter gets more.
constexpr double kSetupBudgetSeconds = WasmEffect::kSmallAddressSpace ? 8.0 : 2.0;
// A block gets four times its own duration, and never less than the floor: a hang costs the audio
// thread one floor's worth, once. Offline renders may run slower than real time, so while one is
// running the floor is a generous one.
constexpr double kProcessMinBudgetSeconds = 0.03;
constexpr double kOfflineProcessMinBudgetSeconds = 0.2;
constexpr double kProcessBudgetBlockMultiple = 4.0;
// The CPU watchdog: a moving average (weight 1/16) of guest time over block time, each block's
// share capped so a few slow first blocks can't trip it, and judged once 16 blocks have run. A
// block shorter than the floor counts as the floor, so timer noise on tiny blocks can't add up.
constexpr double kWatchdogWeight = 1.0 / 16.0;
constexpr double kWatchdogMaxRatio = 4.0;
constexpr int kWatchdogMinBlocks = 16;
constexpr double kWatchdogMinBlockSeconds = 0.001;

// The descriptor a module exports reaches the UI and presets; bound its size.
constexpr std::size_t kMaxDescriptorBytes = 2u * 1024u * 1024u;
// Compiled modules kept for reuse once no effect uses them.
constexpr std::size_t kMaxCachedModules = 16;

std::atomic<bool> gHostingEnabled{false};
std::atomic<int> gOfflineRenderers{0};
std::atomic<std::size_t> gLiveInstances{0};
std::atomic<std::int64_t> gAccountedGuestBytes{0};

// A sample the guest left non-finite is taken as the fallback; a finite one is clamped.
float ClampGuestSample(float value, float fallback)
{
    if (!IsFinite(value))
    {
        return fallback;
    }

    return std::clamp(value, -WasmEffect::kMaxGuestOutputSample, WasmEffect::kMaxGuestOutputSample);
}

// Modules (by hash) that ran out of their setup budget. One is not instantiated again this
// session: each try would freeze whichever thread loads it for the whole budget again. Kept apart
// from the shared runtime, which goes whenever no Custom Effect is left.
std::mutex gSetupTimedOutMutex;
std::unordered_set<std::string> gSetupTimedOut;

void MarkSetupTimedOut(const std::string& hash)
{
    std::lock_guard<std::mutex> lock(gSetupTimedOutMutex);
    gSetupTimedOut.insert(hash);
}

bool SetupTimedOut(const std::string& hash)
{
    std::lock_guard<std::mutex> lock(gSetupTimedOutMutex);
    return gSetupTimedOut.contains(hash);
}

bool IsInterruptTrap(const wasm_trap_t* trap)
{
    wasmtime_trap_code_t code = 0;
    return trap && wasmtime_trap_code(trap, &code) && code == WASMTIME_TRAP_CODE_INTERRUPT;
}

std::string Megabytes(std::int64_t bytes)
{
    return std::to_string(bytes / (1024 * 1024)) + " MB";
}

double DbToLinear(double value)
{
    return std::pow(10.0, value / 20.0);
}

std::optional<std::size_t> ParseResourceSlotIndex(const ResourceRef& ref)
{
    const auto it = ref.metadata.find("resourceSlotIndex");

    if (it == ref.metadata.end())
    {
        return std::nullopt;
    }

    try
    {
        return static_cast<std::size_t>(std::stoul(it->second));
    }
    catch (...)
    {
        return std::nullopt;
    }
}

using FunctionTypePtr = std::unique_ptr<wasm_functype_t, decltype(&wasm_functype_delete)>;

std::string CopyWasmMessage(const wasm_name_t& message)
{
    if (!message.data || message.size == 0)
    {
        return {};
    }

    std::size_t size = message.size;

    if (size > 0 && message.data[size - 1] == '\0')
    {
        --size;
    }

    return std::string(message.data, size);
}

std::string TakeErrorMessage(wasmtime_error_t* error)
{
    if (!error)
    {
        return {};
    }

    wasm_name_t message;
    wasmtime_error_message(error, &message);
    std::string text = CopyWasmMessage(message);
    wasm_byte_vec_delete(&message);
    wasmtime_error_delete(error);
    return text;
}

std::string TakeTrapMessage(wasm_trap_t* trap)
{
    if (!trap)
    {
        return {};
    }

    if (wasmtime_trap_code_t code = 0; wasmtime_trap_code(trap, &code) && code == WASMTIME_TRAP_CODE_INTERRUPT)
    {
        wasm_trap_delete(trap);
        return "the module ran past its time limit and was stopped";
    }

    wasm_name_t message;
    wasm_trap_message(trap, &message);
    std::string text = CopyWasmMessage(message);
    wasm_byte_vec_delete(&message);
    wasm_trap_delete(trap);
    return text;
}

FunctionTypePtr MakeFunctionType(wasm_functype_t* type)
{
    return FunctionTypePtr(type, wasm_functype_delete);
}

// (i32, i32, i32, i32) -> i32; the C API has no four-param shorthand.
FunctionTypePtr MakeResourceReadType()
{
    wasm_valtype_vec_t params;
    wasm_valtype_vec_t results;
    std::array<wasm_valtype_t*, 4> paramTypes{wasm_valtype_new_i32(), wasm_valtype_new_i32(), wasm_valtype_new_i32(),
                                              wasm_valtype_new_i32()};
    std::array<wasm_valtype_t*, 1> resultTypes{wasm_valtype_new_i32()};
    wasm_valtype_vec_new(&params, paramTypes.size(), paramTypes.data());
    wasm_valtype_vec_new(&results, resultTypes.size(), resultTypes.data());
    return MakeFunctionType(wasm_functype_new(&params, &results));
}

struct GuestMemoryView
{
    std::uint8_t* data = nullptr;
    std::size_t size = 0;
};

// The calling guest's exported memory, valid until it next runs. Looked up on every call:
// memory.grow can move it.
std::optional<GuestMemoryView> GuestMemory(wasmtime_caller_t* caller)
{
    if (!caller)
    {
        return std::nullopt;
    }

    wasmtime_extern_t memoryItem{};

    if (!wasmtime_caller_export_get(caller, "memory", std::strlen("memory"), &memoryItem))
    {
        return std::nullopt;
    }

    if (memoryItem.kind != WASMTIME_EXTERN_MEMORY)
    {
        wasmtime_extern_delete(&memoryItem);
        return std::nullopt;
    }

    wasmtime_context_t* context = wasmtime_caller_context(caller);
    GuestMemoryView view{wasmtime_memory_data(context, &memoryItem.of.memory),
                         wasmtime_memory_data_size(context, &memoryItem.of.memory)};
    wasmtime_extern_delete(&memoryItem);

    if (!view.data)
    {
        return std::nullopt;
    }

    return view;
}

// The guest's bytes at [pointer, pointer + length) in its exported memory, valid until it next runs.
std::optional<std::string_view> ReadGuestString(wasmtime_caller_t* caller, int32_t pointer, int32_t length,
                                                std::size_t maxLength)
{
    if (pointer < 0 || length <= 0 || static_cast<std::size_t>(length) > maxLength)
    {
        return std::nullopt;
    }

    const auto memory = GuestMemory(caller);
    const auto offset = static_cast<std::size_t>(pointer);
    const auto size = static_cast<std::size_t>(length);

    if (!memory || offset > memory->size || size > memory->size - offset)
    {
        return std::nullopt;
    }

    return std::string_view(reinterpret_cast<const char*>(memory->data + offset), size);
}

wasm_trap_t* BadHandleTrap(const char* import, const char* lookup, int32_t handle)
{
    const std::string message =
        std::string(import) + " was given handle " + std::to_string(handle) + ", which " + lookup + " did not return";
    return wasmtime_trap_new(message.data(), message.size());
}

// The lookups and resource reads belong in audiofx_prepare; from process or reset they trap.
wasm_trap_t* AudioThreadImportTrap(void* env, const char* import)
{
    if (!env || !static_cast<const WasmEffect*>(env)->InAudioThreadCall())
    {
        return nullptr;
    }

    const std::string message = std::string(import) +
                                " was called from audiofx_process or audiofx_reset; call it in audiofx_prepare, "
                                "since only param_value and tempo_bpm may run on the audio thread";
    return wasmtime_trap_new(message.data(), message.size());
}

// The host imports are linked unchecked: the linker has already checked the module's import types
// against these signatures, so `values` holds exactly the arguments, and the results go back over
// them from index 0. Read every argument before writing a result.

// param_handle(idPtr, idLen) -> handle, or -1 for an id the descriptor doesn't declare.
extern "C" wasm_trap_t* HostParamHandleRaw(void* env, wasmtime_caller_t* caller, wasmtime_val_raw_t* values,
                                           size_t count)
{
    if (count < 2)
    {
        return nullptr;
    }

    if (wasm_trap_t* trap = AudioThreadImportTrap(env, "param_handle"))
    {
        return trap;
    }

    const int32_t pointer = values[0].i32;
    const int32_t length = values[1].i32;
    const auto id = ReadGuestString(caller, pointer, length, WasmEffect::kMaxGuestIdLength);
    values[0].i32 = env && id ? static_cast<WasmEffect*>(env)->GuestParamHandle(*id) : -1;
    return nullptr;
}

// param_value(handle) -> value. A handle param_handle never gave traps: reading the wrong knob
// quietly is what ABI 1 did, so a bad handle stops the module instead.
extern "C" wasm_trap_t* HostParamValueRaw(void* env, wasmtime_caller_t* caller, wasmtime_val_raw_t* values,
                                          size_t count)
{
    (void)caller;

    if (!env || count < 1)
    {
        return nullptr;
    }

    const int32_t handle = values[0].i32;
    float value = 0.0f;

    if (!static_cast<WasmEffect*>(env)->ReadGuestParamHandle(handle, value))
    {
        return BadHandleTrap("param_value", "param_handle", handle);
    }

    values[0].f32 = value;
    return nullptr;
}

extern "C" wasm_trap_t* HostTempoBpmRaw(void* env, wasmtime_caller_t* caller, wasmtime_val_raw_t* values, size_t count)
{
    (void)caller;

    if (count < 1)
    {
        return nullptr;
    }

    values[0].f32 = env ? static_cast<WasmEffect*>(env)->GuestTempoBpm() : 120.0f;
    return nullptr;
}

// resource_handle(idPtr, idLen) -> handle, or -1 for an id the descriptor doesn't declare.
extern "C" wasm_trap_t* HostResourceHandleRaw(void* env, wasmtime_caller_t* caller, wasmtime_val_raw_t* values,
                                              size_t count)
{
    if (count < 2)
    {
        return nullptr;
    }

    if (wasm_trap_t* trap = AudioThreadImportTrap(env, "resource_handle"))
    {
        return trap;
    }

    const int32_t pointer = values[0].i32;
    const int32_t length = values[1].i32;
    const auto id = ReadGuestString(caller, pointer, length, WasmEffect::kMaxGuestIdLength);
    values[0].i32 = env && id ? static_cast<WasmEffect*>(env)->GuestResourceHandle(*id) : -1;
    return nullptr;
}

// resource_size(handle) -> bytes, 0 when no file is chosen. A bad handle traps, as in param_value.
extern "C" wasm_trap_t* HostResourceSizeRaw(void* env, wasmtime_caller_t* caller, wasmtime_val_raw_t* values,
                                            size_t count)
{
    (void)caller;

    if (!env || count < 1)
    {
        return nullptr;
    }

    if (wasm_trap_t* trap = AudioThreadImportTrap(env, "resource_size"))
    {
        return trap;
    }

    const int32_t handle = values[0].i32;
    const auto* bytes = static_cast<WasmEffect*>(env)->GuestResourceBytes(handle);

    if (!bytes)
    {
        return BadHandleTrap("resource_size", "resource_handle", handle);
    }

    // LoadResources refuses a file larger than guest memory can hold, so this fits an i32.
    values[0].i32 = static_cast<int32_t>(bytes->size());
    return nullptr;
}

// resource_read(handle, offset, dstPtr, len) -> bytes copied: the resource's bytes from offset, as
// many as len, the rest of the resource and guest memory from dstPtr allow. 0 for a negative
// argument or an offset past the end. A bad handle traps.
extern "C" wasm_trap_t* HostResourceReadRaw(void* env, wasmtime_caller_t* caller, wasmtime_val_raw_t* values,
                                            size_t count)
{
    if (!env || count < 4)
    {
        return nullptr;
    }

    if (wasm_trap_t* trap = AudioThreadImportTrap(env, "resource_read"))
    {
        return trap;
    }

    const int32_t handle = values[0].i32;
    const int32_t offset = values[1].i32;
    const int32_t destination = values[2].i32;
    const int32_t length = values[3].i32;
    values[0].i32 = 0;
    const auto* bytes = static_cast<WasmEffect*>(env)->GuestResourceBytes(handle);

    if (!bytes)
    {
        return BadHandleTrap("resource_read", "resource_handle", handle);
    }

    const auto memory = GuestMemory(caller);

    if (!memory || offset < 0 || destination < 0 || length <= 0 || static_cast<std::size_t>(offset) >= bytes->size() ||
        static_cast<std::size_t>(destination) >= memory->size)
    {
        return nullptr;
    }

    const std::size_t copied =
        std::min({static_cast<std::size_t>(length), bytes->size() - static_cast<std::size_t>(offset),
                  memory->size - static_cast<std::size_t>(destination)});
    std::memcpy(memory->data + destination, bytes->data() + offset, copied);
    values[0].i32 = static_cast<int32_t>(copied);
    return nullptr;
}

const char* ValueKindName(wasm_valkind_t kind)
{
    switch (kind)
    {
    case WASM_I32:
        return "i32";
    case WASM_I64:
        return "i64";
    case WASM_F32:
        return "f32";
    case WASM_F64:
        return "f64";
    default:
        return "ref";
    }
}

std::string ValueKindList(const wasm_valtype_vec_t& types)
{
    std::string text = "(";

    for (std::size_t i = 0; i < types.size; ++i)
    {
        text += (i > 0 ? ", " : "") + std::string(ValueKindName(wasm_valtype_kind(types.data[i])));
    }

    return text + ")";
}

std::string ValueKindList(std::initializer_list<wasm_valkind_t> kinds)
{
    std::string text = "(";

    for (const auto kind : kinds)
    {
        text += (text.size() > 1 ? ", " : "") + std::string(ValueKindName(kind));
    }

    return text + ")";
}

bool SameValueKinds(const wasm_valtype_vec_t& types, std::initializer_list<wasm_valkind_t> kinds)
{
    if (types.size != kinds.size())
    {
        return false;
    }

    std::size_t index = 0;

    for (const auto kind : kinds)
    {
        if (wasm_valtype_kind(types.data[index++]) != kind)
        {
            return false;
        }
    }

    return true;
}
} // namespace

// One engine for every Custom Effect in the process, and a thread that advances its epoch each
// tick so the deadline on every guest call means something. Held by shared_ptr from each effect:
// the last one out stops the thread and frees the engine, so nothing outlives a plugin unload.
class WasmSharedRuntime
{
  public:
    static std::shared_ptr<WasmSharedRuntime> Acquire()
    {
        static std::mutex acquireMutex;
        static std::weak_ptr<WasmSharedRuntime> current;
        std::lock_guard<std::mutex> lock(acquireMutex);

        if (auto runtime = current.lock())
        {
            return runtime;
        }

        auto runtime = std::shared_ptr<WasmSharedRuntime>(new WasmSharedRuntime());
        current = runtime;
        return runtime;
    }

    WasmSharedRuntime(const WasmSharedRuntime&) = delete;
    WasmSharedRuntime& operator=(const WasmSharedRuntime&) = delete;

    ~WasmSharedRuntime()
    {
        {
            std::lock_guard<std::mutex> lock(mTickMutex);
            mStopping = true;
        }

        mTickWake.notify_all();

        if (mTicker.joinable())
        {
            mTicker.join();
        }

        for (auto& entry : mModules)
        {
            if (entry.module)
            {
                wasmtime_module_delete(entry.module);
            }
        }

        mModules.clear();

        if (mEngine)
        {
            wasm_engine_delete(mEngine);
        }
    }

    [[nodiscard]] wasm_engine_t* Engine() const
    {
        return mEngine;
    }

    // The compiled module for these bytes, as a handle of the caller's own to delete, or null with
    // the reason in `error`. Each module compiles once per process: compiling is the one step no
    // deadline reaches, and every Prepare, dual-mono twin and inspection would otherwise pay it. A
    // module that failed to compile is remembered as failed.
    wasmtime_module_t* CompiledModule(const std::string& hash, const std::vector<uint8_t>& bytes, std::string& error)
    {
        {
            std::lock_guard<std::mutex> lock(mCacheMutex);

            if (auto* entry = FindModule(hash))
            {
                return TakeModule(*entry, error);
            }
        }

        // Compiled unlocked, so one slow module doesn't hold up every other effect's load.
        wasmtime_module_t* module = nullptr;
        std::string compileError;

        if (wasmtime_error_t* compileFailure = wasmtime_module_new(mEngine, bytes.data(), bytes.size(), &module))
        {
            compileError = TakeErrorMessage(compileFailure);
            module = nullptr;
        }

        std::lock_guard<std::mutex> lock(mCacheMutex);

        // Another thread compiled the same module meanwhile; keep the one already cached.
        if (auto* entry = FindModule(hash))
        {
            if (module)
            {
                wasmtime_module_delete(module);
            }

            return TakeModule(*entry, error);
        }

        mModules.push_front({hash, module, compileError});

        while (mModules.size() > kMaxCachedModules)
        {
            if (mModules.back().module)
            {
                wasmtime_module_delete(mModules.back().module);
            }

            mModules.pop_back();
        }

        return TakeModule(mModules.front(), error);
    }

  private:
    WasmSharedRuntime()
    {
        wasm_config_t* config = wasm_config_new();

        if (!config)
        {
            return;
        }

        wasmtime_config_epoch_interruption_set(config, true);
        wasmtime_config_max_wasm_stack_set(config, WasmEffect::kMaxGuestStackBytes);
        // Cranelift only: the April 2026 sandbox escape in the Winch backend is why.
        wasmtime_config_strategy_set(config, WASMTIME_STRATEGY_CRANELIFT);
        // Proposals an audio effect has no use for are off, so their runtime code is out of reach.
        // GC, exceptions and stack switching have carried most of 2026's advisories.
        wasmtime_config_wasm_threads_set(config, false);
        wasmtime_config_shared_memory_set(config, false);
        wasmtime_config_wasm_gc_set(config, false);
        wasmtime_config_wasm_exceptions_set(config, false);
        wasmtime_config_wasm_stack_switching_set(config, false);
        wasmtime_config_wasm_memory64_set(config, false);

        // In a host that would kill the process for running generated code, there is no engine
        // (WasmPlatform.h); every load then reports why.
        if (!WasmGeneratedCodeAllowed())
        {
            wasm_config_delete(config);
            return;
        }

        mEngine = wasm_engine_new_with_config(config);

        if (mEngine)
        {
            mTicker = std::thread([this]() { TickLoop(); });
        }
    }

    void TickLoop()
    {
        std::unique_lock<std::mutex> lock(mTickMutex);

        while (!mTickWake.wait_for(lock, kEpochTick, [this]() { return mStopping; }))
        {
            wasmtime_engine_increment_epoch(mEngine);
        }
    }

    struct CachedModule
    {
        std::string hash;
        wasmtime_module_t* module = nullptr;
        std::string error;
    };

    // Under mCacheMutex. Moves the entry to the front, as the most recently used.
    CachedModule* FindModule(const std::string& hash)
    {
        for (auto it = mModules.begin(); it != mModules.end(); ++it)
        {
            if (it->hash == hash)
            {
                mModules.splice(mModules.begin(), mModules, it);
                return &mModules.front();
            }
        }

        return nullptr;
    }

    static wasmtime_module_t* TakeModule(const CachedModule& entry, std::string& error)
    {
        if (!entry.module)
        {
            error = entry.error;
            return nullptr;
        }

        return wasmtime_module_clone(entry.module);
    }

    wasm_engine_t* mEngine = nullptr;
    std::mutex mCacheMutex;
    std::list<CachedModule> mModules;
    std::mutex mTickMutex;
    std::condition_variable mTickWake;
    bool mStopping = false;
    std::thread mTicker;
};

void WasmEffect::SetHostingEnabled(bool enabled)
{
    gHostingEnabled.store(enabled, std::memory_order_relaxed);
}

bool WasmEffect::IsHostingEnabled()
{
    return gHostingEnabled.load(std::memory_order_relaxed);
}

void WasmEffect::NoteOfflineRendering(bool offline)
{
    if (offline)
    {
        gOfflineRenderers.fetch_add(1, std::memory_order_relaxed);
        return;
    }

    int current = gOfflineRenderers.load(std::memory_order_relaxed);

    while (current > 0 && !gOfflineRenderers.compare_exchange_weak(current, current - 1, std::memory_order_relaxed))
    {
    }
}

bool WasmEffect::IsAnyOfflineRendering()
{
    return gOfflineRenderers.load(std::memory_order_relaxed) > 0;
}

bool WasmEffect::AcquireInstanceSlot()
{
    if (mIsProbe || mHoldsInstanceSlot)
    {
        return true;
    }

    std::size_t current = gLiveInstances.load(std::memory_order_relaxed);

    do
    {
        if (current >= kMaxLiveInstances)
        {
            SetError("Only " + std::to_string(kMaxLiveInstances) +
                     " Custom Effects can run at once (one that runs dual mono counts twice), so this one passes its "
                     "input through. Remove another to make room.");
            return false;
        }
    } while (!gLiveInstances.compare_exchange_weak(current, current + 1, std::memory_order_relaxed));

    mHoldsInstanceSlot = true;
    return true;
}

void WasmEffect::ReleaseInstanceSlot()
{
    if (mHoldsInstanceSlot)
    {
        gLiveInstances.fetch_sub(1, std::memory_order_relaxed);
        mHoldsInstanceSlot = false;
    }
}

// This effect's share of kMaxTotalGuestBytes becomes resourceBytes + memoryBytes, or stays as it
// was (lastError set) if that would take the process past it.
bool WasmEffect::AccountGuestBytes(std::int64_t resourceBytes, std::int64_t memoryBytes)
{
    if (mIsProbe)
    {
        return true;
    }

    const std::int64_t mine = mAccountedResourceBytes + mAccountedMemoryBytes;
    const std::int64_t wanted = resourceBytes + memoryBytes;
    std::int64_t total = gAccountedGuestBytes.load(std::memory_order_relaxed);

    do
    {
        if (wanted > mine && total - mine + wanted > kMaxTotalGuestBytes)
        {
            SetError("Custom Effects already use most of the " + Megabytes(kMaxTotalGuestBytes) +
                     " of memory and files they may share, and this one needs " + Megabytes(wanted) +
                     ", so it passes its input through. Remove another to make room.");
            return false;
        }
    } while (!gAccountedGuestBytes.compare_exchange_weak(total, total - mine + wanted, std::memory_order_relaxed));

    mAccountedResourceBytes = resourceBytes;
    mAccountedMemoryBytes = memoryBytes;
    return true;
}

void WasmEffect::ReleaseGuestBytes()
{
    gAccountedGuestBytes.fetch_sub(mAccountedResourceBytes + mAccountedMemoryBytes, std::memory_order_relaxed);
    mAccountedResourceBytes = 0;
    mAccountedMemoryBytes = 0;
}

bool WasmEffect::IsNetworkPath(const std::filesystem::path& path)
{
    // \\server\share, //server/share and the \\?\UNC\ long form. A plain \\?\C:\ is local.
    const std::wstring text = path.wstring();

    if (text.size() < 2 || (text[0] != L'\\' && text[0] != L'/') || (text[1] != L'\\' && text[1] != L'/'))
    {
        return false;
    }

    std::wstring upper = text;
    std::transform(upper.begin(), upper.end(), upper.begin(), [](wchar_t ch) { return std::towupper(ch); });
    const bool deviceLocal = (upper.rfind(L"\\\\?\\", 0) == 0 || upper.rfind(L"\\\\.\\", 0) == 0) &&
                             upper.rfind(L"\\\\?\\UNC\\", 0) != 0 && upper.rfind(L"\\\\.\\UNC\\", 0) != 0;
    return !deviceLocal;
}

WasmEffect::WasmEffect()
{
    ResetGuestDescriptor();
    mRuntime = WasmSharedRuntime::Acquire();
    mEngine = mRuntime ? mRuntime->Engine() : nullptr;

    if (!mEngine)
    {
        SetError("Failed to create Wasmtime engine.");
    }
}

WasmEffect::~WasmEffect()
{
    TeardownRuntime();
    ReleaseGuestBytes();
    ReleaseInstanceSlot();
    // The engine is the shared runtime's; dropping mRuntime releases it with the last effect.
    mEngine = nullptr;
}

void WasmEffect::ArmGuestDeadline(double budgetSeconds)
{
    if (!mContext)
    {
        return;
    }

    const double tickSeconds = std::chrono::duration<double>(kEpochTick).count();
    // One more tick than the budget covers, since the current tick is already partly gone.
    const auto ticks = static_cast<std::uint64_t>(std::ceil(budgetSeconds / tickSeconds)) + 1u;
    wasmtime_context_set_epoch_deadline(mContext, ticks);
}

void WasmEffect::BeginSetupBudget()
{
    mSetupDeadline = std::chrono::steady_clock::now() + std::chrono::duration_cast<std::chrono::steady_clock::duration>(
                                                            std::chrono::duration<double>(kSetupBudgetSeconds));
}

void WasmEffect::ArmSetupDeadline()
{
    // A call that starts with the budget spent still gets a tick, and traps on it.
    const double left = std::chrono::duration<double>(mSetupDeadline - std::chrono::steady_clock::now()).count();
    ArmGuestDeadline(std::max(left, 0.0));
}

std::optional<WasmModuleDescriptor> WasmEffect::InspectModuleFile(const std::filesystem::path& modulePath,
                                                                  std::string* error)
{
    if (!IsHostingEnabled())
    {
        if (error)
        {
            *error = "Custom Effects are turned off in Settings, so this module was not inspected.";
        }

        return std::nullopt;
    }

    if (std::string why; !WasmGeneratedCodeAllowed(&why))
    {
        if (error)
        {
            *error = why;
        }

        return std::nullopt;
    }

    if (IsNetworkPath(modulePath))
    {
        if (error)
        {
            *error = "WASM modules are not loaded from network shares: " + util::PathToUtf8(modulePath);
        }

        return std::nullopt;
    }

    if (!std::filesystem::exists(modulePath))
    {
        if (error)
        {
            *error = "WASM module file not found: " + util::PathToUtf8(modulePath);
        }

        return std::nullopt;
    }

    // Refused unread, as LoadResources does.
    if (std::error_code sizeError; std::filesystem::file_size(modulePath, sizeError) > kMaxModuleBytes && !sizeError)
    {
        if (error)
        {
            *error =
                "WASM module is larger than the " + Megabytes(static_cast<std::int64_t>(kMaxModuleBytes)) + " limit.";
        }

        return std::nullopt;
    }

    WasmEffect probe;
    probe.mIsProbe = true;
    probe.mModuleBytes = guitarfx::util::ReadFileBytes(modulePath);
    probe.mModulePath = modulePath;

    if (probe.mModuleBytes.empty())
    {
        if (error)
        {
            *error = "WASM module file is empty: " + util::PathToUtf8(modulePath);
        }

        return std::nullopt;
    }

    if (!probe.BuildRuntimeOnly())
    {
        if (error)
        {
            *error = probe.mLastError;
        }

        return std::nullopt;
    }

    if (!probe.LoadGuestDescriptor())
    {
        if (error)
        {
            *error = probe.mLastError;
        }

        probe.TeardownRuntime();
        return std::nullopt;
    }

    probe.TeardownRuntime();
    return probe.mGuestDescriptor;
}

std::optional<WasmModuleDescriptor> WasmEffect::ParseDescriptorConfig(const std::string& configJson, std::string* error)
{
    try
    {
        const auto parsed = nlohmann::json::parse(configJson);

        if (!parsed.is_array())
        {
            if (error)
            {
                *error = "WASM descriptor config must be a JSON array of { key, value } entries.";
            }

            return std::nullopt;
        }

        std::vector<WasmMetadataEntry> entries;

        for (const auto& item : parsed)
        {
            if (!item.is_object())
            {
                continue;
            }

            WasmMetadataEntry entry;
            entry.key = item.value("key", "");
            entry.value = item.value("value", "");

            if (!entry.key.empty())
            {
                entries.push_back(std::move(entry));
            }
        }

        return BuildDescriptorFromEntries(entries, error);
    }
    catch (const std::exception& ex)
    {
        if (error)
        {
            *error = std::string("Failed to parse WASM descriptor config: ") + ex.what();
        }

        return std::nullopt;
    }
}

std::string WasmEffect::SerializeDescriptorConfig(const std::vector<WasmMetadataEntry>& entries)
{
    nlohmann::json payload = nlohmann::json::array();

    for (const auto& entry : entries)
    {
        payload.push_back({
            {"key", entry.key},
            {"value", entry.value},
        });
    }

    return payload.dump();
}

std::vector<std::string> WasmEffect::ParseResourceIdsConfig(const std::string& configJson)
{
    std::vector<std::string> ids;

    try
    {
        const auto parsed = nlohmann::json::parse(configJson);

        if (!parsed.is_array())
        {
            return ids;
        }

        for (const auto& item : parsed)
        {
            ids.push_back(item.is_string() && IsValidGuestId(item.get<std::string>()) ? item.get<std::string>() : "");
        }
    }
    catch (...)
    {
        ids.clear();
    }

    return ids;
}

std::string WasmEffect::SerializeResourceIdsConfig(const std::vector<std::string>& ids)
{
    return nlohmann::json(ids).dump();
}

std::vector<std::string> WasmEffect::RekeyNodeResources(GraphNode& node, const WasmModuleDescriptor& descriptor,
                                                        const WasmModuleDescriptor& placedBy)
{
    if (node.resources.empty())
    {
        return {};
    }

    std::vector<std::string> savedIds;

    if (const auto savedIt = node.config.find(kResourceIdsConfigKey); savedIt != node.config.end())
    {
        savedIds = ParseResourceIdsConfig(savedIt->second);
    }

    std::map<std::string, ResourceRef> filesById;
    std::vector<std::string> dropped;

    for (std::size_t slot = kModuleSlot + 1; slot < node.resources.size(); ++slot)
    {
        if (!node.resources[slot].IsValid())
        {
            continue;
        }

        std::string id = slot < savedIds.size() ? savedIds[slot] : std::string{};

        if (id.empty() && slot - 1 < placedBy.exposedResources.size())
        {
            id = placedBy.exposedResources[slot - 1].resourceId;
        }

        if (id.empty() || !filesById.emplace(id, node.resources[slot]).second)
        {
            dropped.push_back(id.empty() ? "#" + std::to_string(slot) : id);
        }
    }

    std::vector<ResourceRef> resources{node.resources[kModuleSlot]};
    std::vector<std::string> ids{""};

    for (const auto& resource : descriptor.exposedResources)
    {
        const auto fileIt = filesById.find(resource.resourceId);
        resources.push_back(fileIt != filesById.end() ? fileIt->second : ResourceRef{});
        ids.push_back(resource.resourceId);

        if (fileIt != filesById.end())
        {
            filesById.erase(fileIt);
        }
    }

    while (resources.size() > 1 && !resources.back().IsValid())
    {
        resources.pop_back();
        ids.pop_back();
    }

    for (const auto& entry : filesById)
    {
        dropped.push_back(entry.first);
    }

    node.resources = std::move(resources);

    if (ids.size() > 1)
    {
        node.config[kResourceIdsConfigKey] = SerializeResourceIdsConfig(ids);
    }
    else
    {
        node.config.erase(kResourceIdsConfigKey);
    }

    return dropped;
}

// A letter, then up to 31 letters, digits or underscores: safe in a preset key, a MIDI mapping and
// a descriptor key, and never a number, so a numbered ABI 1 block can't pass for one.
bool WasmEffect::IsValidGuestId(std::string_view id)
{
    if (id.empty() || id.size() > kMaxGuestIdLength || !IsAsciiLetter(id.front()))
    {
        return false;
    }

    return std::all_of(id.begin(), id.end(),
                       [](char ch) { return IsAsciiLetter(ch) || IsAsciiDigit(ch) || ch == '_'; });
}

void WasmEffect::Prepare(double sampleRate, int maxBlockSize)
{
    if (!ValidatePrepare(sampleRate, maxBlockSize))
    {
        return;
    }

    mSampleRate = sampleRate;
    mMaxBlockSize = maxBlockSize;
    mLatencySamples = 0;
    // The guest's block, which is all the dry copy ever holds.
    const auto guestFrames = static_cast<std::size_t>(std::min(maxBlockSize, kMaxGuestBlockFrames));
    mDryLeft.assign(guestFrames, 0.0f);
    mDryRight.assign(guestFrames, 0.0f);

    // A module stopped while running stays stopped: a hostile one would otherwise get another go
    // at the audio thread every time the host prepares.
    if (!mModuleBytes.empty() && !mStopped)
    {
        RebuildRuntime();
    }
}

void WasmEffect::Reset()
{
    if (!mRuntimeReady || !mHasResetFunction || !mContext)
    {
        return;
    }

    // Reset can come from the audio thread, so it gets a block's budget, not setup's.
    ArmGuestDeadline(IsAnyOfflineRendering() ? kOfflineProcessMinBudgetSeconds : kProcessMinBudgetSeconds);
    wasmtime_val_raw_t unused{};

    if (!CallGuestOnAudioThread(mResetFunction, &unused, 0, "reset"))
    {
        StopGuest();
    }
}

void WasmEffect::StopGuest()
{
    mRuntimeReady = false;
    mStopped = true;
}

void WasmEffect::WatchGuestLoad(double guestSeconds, double blockSeconds)
{
    if (IsAnyOfflineRendering() || blockSeconds <= 0.0)
    {
        mGuestLoadAverage = 0.0;
        mGuestLoadBlocks = 0;
        return;
    }

    const double ratio = std::min(guestSeconds / std::max(blockSeconds, kWatchdogMinBlockSeconds), kWatchdogMaxRatio);
    mGuestLoadAverage += (ratio - mGuestLoadAverage) * kWatchdogWeight;
    mGuestLoadBlocks = std::min(mGuestLoadBlocks + 1, kWatchdogMinBlocks);

    if (mGuestLoadBlocks >= kWatchdogMinBlocks && mGuestLoadAverage > 1.0)
    {
        const int percent = static_cast<int>(std::lround(mGuestLoadAverage * 100.0));
        StopGuest();
        SetError("WASM module took longer to process each block than the block lasts (" + std::to_string(percent) +
                 "% of real time on average), so it was stopped and passes its input through. Load the "
                 "preset again to retry.");
    }
}

void WasmEffect::Process(float** inputs, float** outputs, int numSamples)
{
    if (!outputs || numSamples <= 0)
    {
        return;
    }

    const float* inputLeft = inputs ? inputs[0] : nullptr;
    const float* inputRight = inputs ? inputs[1] : nullptr;
    float* outputLeft = outputs[0];
    float* outputRight = outputs[1];

    if (!outputLeft && !outputRight)
    {
        return;
    }

    const float wetMix = static_cast<float>(std::clamp(mMix, 0.0, 1.0));
    const float dryMix = 1.0f - wetMix;
    const float inputGain = static_cast<float>(DbToLinear(mInputGainDb));
    const float outputGain = static_cast<float>(DbToLinear(mOutputGainDb));

    const bool guestRuns = mRuntimeReady;
    const double blockSeconds = mSampleRate > 0.0 ? static_cast<double>(numSamples) / mSampleRate : 0.0;
    std::chrono::steady_clock::time_point guestStart{};

    if (guestRuns)
    {
        // One deadline for the whole block: a guest that hangs traps, and the rest of the block
        // and every block after it pass dry (InvokeProcessBlock stops it).
        const double floor = IsAnyOfflineRendering() ? kOfflineProcessMinBudgetSeconds : kProcessMinBudgetSeconds;
        ArmGuestDeadline(std::max(floor, blockSeconds * kProcessBudgetBlockMultiple));
        guestStart = std::chrono::steady_clock::now();
    }

    // The guest takes at most the block size it was prepared for; a longer host block goes through
    // in pieces.
    const int chunkFrames = std::min(mGuestBlockFrames, static_cast<int>(mDryLeft.size()));

    for (int start = 0; start < numSamples;)
    {
        const int frames = chunkFrames > 0 ? std::min(chunkFrames, numSamples - start) : numSamples - start;
        float* wetLeft = nullptr;
        float* wetRight = nullptr;

        if (mRuntimeReady && chunkFrames > 0)
        {
            // Treat a single live input channel as dual-mono so stereo guest modules behave
            // sensibly on mono sources. Copied first: the output may be the input.
            for (int i = 0; i < frames; ++i)
            {
                const int sample = start + i;
                mDryLeft[i] = inputLeft ? inputLeft[sample] : (inputRight ? inputRight[sample] : 0.0f);
                mDryRight[i] = inputRight ? inputRight[sample] : mDryLeft[i];
            }

            if (!InvokeProcessBlock(mDryLeft.data(), mDryRight.data(), frames, inputGain, wetLeft, wetRight))
            {
                wetLeft = nullptr;
                wetRight = nullptr;
            }
        }

        for (int i = 0; i < frames; ++i)
        {
            const int sample = start + i;
            float dryLeft = 0.0f;
            float dryRight = 0.0f;

            if (wetLeft)
            {
                dryLeft = mDryLeft[i];
                dryRight = mDryRight[i];
            }
            else
            {
                dryLeft = inputLeft ? inputLeft[sample] : (inputRight ? inputRight[sample] : 0.0f);
                dryRight = inputRight ? inputRight[sample] : dryLeft;
            }

            // A sample the guest left non-finite is taken as the input it was given.
            const float guestLeft = wetLeft ? ClampGuestSample(wetLeft[i], dryLeft * inputGain) : dryLeft;
            const float guestRight = wetRight ? ClampGuestSample(wetRight[i], dryRight * inputGain) : dryRight;
            const float mixedLeft = (dryLeft * dryMix) + (guestLeft * wetMix);
            const float mixedRight = (dryRight * dryMix) + (guestRight * wetMix);

            if (outputLeft)
            {
                outputLeft[sample] = mixedLeft * outputGain;
            }

            if (outputRight)
            {
                outputRight[sample] = mixedRight * outputGain;
            }
        }

        start += frames;
    }

    if (guestRuns && mRuntimeReady)
    {
        WatchGuestLoad(std::chrono::duration<double>(std::chrono::steady_clock::now() - guestStart).count(),
                       blockSeconds);
    }
}

void WasmEffect::SetParam(const std::string& key, double value)
{
    if (key == "mix")
    {
        mMix = value;
        return;
    }

    if (key == "inputGainDb")
    {
        mInputGainDb = value;
        return;
    }

    if (key == "outputGainDb")
    {
        mOutputGainDb = value;
        return;
    }

    if (key == "bpm")
    {
        mBpm = value;
        return;
    }

    if (const auto indexIt = mGuestParamIndex.find(key); indexIt != mGuestParamIndex.end())
    {
        mGuestValues[indexIt->second] = value;
        return;
    }

    // Automation runs SetParam on the audio thread, and only reaches ids the module declared; an
    // unknown id is kept only until a descriptor has loaded to say which ids there are.
    if (!mHasGuestDescriptor)
    {
        mPendingGuestParamValues[key] = value;
    }
}

double WasmEffect::GetParam(const std::string& key) const
{
    if (key == "mix")
    {
        return mMix;
    }

    if (key == "inputGainDb")
    {
        return mInputGainDb;
    }

    if (key == "outputGainDb")
    {
        return mOutputGainDb;
    }

    if (key == "bpm")
    {
        return mBpm;
    }

    if (const auto indexIt = mGuestParamIndex.find(key); indexIt != mGuestParamIndex.end())
    {
        return mGuestValues[indexIt->second];
    }

    if (const auto pendingIt = mPendingGuestParamValues.find(key); pendingIt != mPendingGuestParamValues.end())
    {
        return pendingIt->second;
    }

    return 0.0;
}

// The executor sets the node's config before it loads the node's resources, so the ids are here
// when LoadResources binds the files to them.
void WasmEffect::SetConfig(const std::string& key, const std::string& value)
{
    if (key == kResourceIdsConfigKey)
    {
        mResourceIdsBySlot = ParseResourceIdsConfig(value);
    }
}

std::string WasmEffect::GetConfig(const std::string& key) const
{
    if (key == "lastError")
    {
        return mLastError;
    }

    return {};
}

bool WasmEffect::LoadResources(const std::vector<ResourceRef>& refs, const std::vector<std::filesystem::path>& paths)
{
    mModuleBytes.clear();
    mModuleHash.clear();
    mResourceBytesBySlot.clear();
    mModulePath.clear();
    mLatencySamples = 0;
    mRuntimeReady = false;
    // Loading again is how a stopped module gets another go.
    mStopped = false;
    mLastError.clear();
    ResetGuestDescriptor();
    TeardownRuntime();
    ReleaseGuestBytes();
    ReleaseInstanceSlot();

    const std::size_t resourceCount = std::min(refs.size(), paths.size());

    if (resourceCount == 0)
    {
        SetError("WASM effect requires a module resource in slot 0.");
        return false;
    }

    if (!IsHostingEnabled())
    {
        SetError("Custom Effects are turned off in Settings, so this module was not loaded.");
        return false;
    }

    if (std::string why; !WasmGeneratedCodeAllowed(&why))
    {
        SetError(why);
        return false;
    }

    for (std::size_t i = 0; i < resourceCount; ++i)
    {
        if (IsNetworkPath(paths[i]))
        {
            SetError("WASM effect resources are not loaded from network shares: " + util::PathToUtf8(paths[i]));
            return false;
        }
    }

    std::int64_t resourceBytes = 0;

    for (std::size_t i = 0; i < resourceCount; ++i)
    {
        const std::size_t slotIndex = ParseResourceSlotIndex(refs[i]).value_or(i);

        if (slotIndex > kMaxGuestResources)
        {
            continue;
        }

        // Files are checked against the limits before they are read, so an oversized one costs
        // nothing: the module, then all of this effect's resource files together.
        std::error_code sizeError;
        const auto fileSize = std::filesystem::file_size(paths[i], sizeError);

        if (!sizeError && slotIndex == kModuleSlot && fileSize > kMaxModuleBytes)
        {
            SetError("WASM module is larger than the " + Megabytes(static_cast<std::int64_t>(kMaxModuleBytes)) +
                     " limit.");
            return false;
        }

        if (!sizeError && slotIndex != kModuleSlot &&
            resourceBytes + static_cast<std::int64_t>(std::min<std::uintmax_t>(fileSize, kMaxGuestResourceBytes + 1)) >
                kMaxGuestResourceBytes)
        {
            SetError("WASM effect resources come to more than the " + Megabytes(kMaxGuestResourceBytes) +
                     " a Custom Effect may load: " + util::PathToUtf8(paths[i]));
            return false;
        }

        auto fileBytes = guitarfx::util::ReadFileBytes(paths[i]);

        if (mResourceBytesBySlot.size() <= slotIndex)
        {
            mResourceBytesBySlot.resize(slotIndex + 1);
        }

        // The module's bytes are kept once, in mModuleBytes; its slot here stays empty.
        if (slotIndex == kModuleSlot)
        {
            mModuleBytes = std::move(fileBytes);
            mModulePath = paths[i];
        }
        else
        {
            resourceBytes += static_cast<std::int64_t>(fileBytes.size());
            mResourceBytesBySlot[slotIndex] = std::move(fileBytes);
        }
    }

    if (mModuleBytes.empty())
    {
        SetError("WASM effect could not load a module from resource slot 0.");
        return false;
    }

    // Checked again on what was read: a file can grow between its size check and its read.
    if (mModuleBytes.size() > kMaxModuleBytes || resourceBytes > kMaxGuestResourceBytes)
    {
        SetError("WASM module or its resources grew past their limit while loading.");
        mModuleBytes.clear();
        mResourceBytesBySlot.clear();
        return false;
    }

    // An effect that fails to load holds no share of the process's limits.
    const auto failLoad = [this]() {
        TeardownRuntime();
        ReleaseGuestBytes();
        ReleaseInstanceSlot();
        return false;
    };

    if (!AcquireInstanceSlot() || !AccountGuestBytes(resourceBytes + static_cast<std::int64_t>(mModuleBytes.size()), 0))
    {
        return failLoad();
    }

    if (!BuildRuntimeOnly() || !LoadGuestDescriptor())
    {
        return failLoad();
    }

    TeardownRuntime();

    if (mSampleRate > 0.0 && mMaxBlockSize > 0)
    {
        return RebuildRuntime();
    }

    return true;
}

bool WasmEffect::IsHostParamId(std::string_view id)
{
    return std::find(kHostParamIds.begin(), kHostParamIds.end(), id) != kHostParamIds.end();
}

std::int32_t WasmEffect::GuestParamHandle(std::string_view id) const
{
    if (!mHasGuestDescriptor)
    {
        return -1;
    }

    for (std::size_t index = 0; index < mGuestParamCount; ++index)
    {
        if (mGuestDescriptor.parameters[index].definition.id == id)
        {
            return mGuestHandleBase + static_cast<std::int32_t>(index);
        }
    }

    return -1;
}

bool WasmEffect::ReadGuestParamHandle(std::int32_t handle, float& value) const
{
    const std::int64_t index = static_cast<std::int64_t>(handle) - mGuestHandleBase;

    if (!mHasGuestDescriptor || index < 0 || index >= static_cast<std::int64_t>(mGuestParamCount))
    {
        return false;
    }

    value = static_cast<float>(mGuestValues[static_cast<std::size_t>(index)]);
    return true;
}

float WasmEffect::GuestTempoBpm() const
{
    return static_cast<float>(mBpm);
}

std::int32_t WasmEffect::GuestResourceHandle(std::string_view id) const
{
    if (!mHasGuestDescriptor)
    {
        return -1;
    }

    for (std::size_t index = 0; index < mGuestResourceCount; ++index)
    {
        if (mGuestDescriptor.exposedResources[index].resourceId == id)
        {
            return mGuestResourceHandleBase + static_cast<std::int32_t>(index);
        }
    }

    return -1;
}

const std::vector<uint8_t>* WasmEffect::GuestResourceBytes(std::int32_t handle) const
{
    static const std::vector<uint8_t> kNoFile;
    const std::int64_t index = static_cast<std::int64_t>(handle) - mGuestResourceHandleBase;

    if (!mHasGuestDescriptor || index < 0 || index >= static_cast<std::int64_t>(mGuestResourceCount))
    {
        return nullptr;
    }

    const int slot = mGuestResourceSlots[static_cast<std::size_t>(index)];
    return slot > 0 ? &mResourceBytesBySlot[static_cast<std::size_t>(slot)] : &kNoFile;
}

// Each guest resource takes the node resource saved under its id. A slot with no saved id is taken
// as the resource declared at its place, which is where the controller puts each one.
void WasmEffect::BindGuestResources()
{
    mGuestResourceSlots.fill(-1);
    mGuestResourceCount = std::min(mGuestDescriptor.exposedResources.size(), kMaxGuestResources);

    for (std::size_t slot = kModuleSlot + 1; slot < mResourceBytesBySlot.size(); ++slot)
    {
        std::string_view id;

        // A gap between chosen files, which reads as no file anyway.
        if (mResourceBytesBySlot[slot].empty())
        {
            continue;
        }

        if (slot < mResourceIdsBySlot.size() && !mResourceIdsBySlot[slot].empty())
        {
            id = mResourceIdsBySlot[slot];
        }
        else if (slot - 1 < mGuestResourceCount)
        {
            id = mGuestDescriptor.exposedResources[slot - 1].resourceId;
        }

        for (std::size_t index = 0; !id.empty() && index < mGuestResourceCount; ++index)
        {
            if (mGuestResourceSlots[index] < 0 && mGuestDescriptor.exposedResources[index].resourceId == id)
            {
                mGuestResourceSlots[index] = static_cast<int>(slot);
                break;
            }
        }
    }
}

bool WasmEffect::RebuildRuntime()
{
    mRuntimeReady = false;
    mLatencySamples = 0;
    mGuestLoadAverage = 0.0;
    mGuestLoadBlocks = 0;

    if (!BuildRuntimeOnly())
    {
        return false;
    }

    if (!LoadGuestDescriptor() || !InvokePrepare())
    {
        TeardownRuntime();
        return false;
    }

    const auto latency = QueryLatencySamples();

    // Prepare is where a module takes its memory, and process may not grow it, so this is what
    // the module holds from now on.
    if (!latency || !AccountGuestBytes(mAccountedResourceBytes, static_cast<std::int64_t>(mPreparedMemoryBytes)))
    {
        TeardownRuntime();
        return false;
    }

    mLatencySamples = *latency;
    mRuntimeReady = true;
    mLastError.clear();
    return true;
}

bool WasmEffect::BuildRuntimeOnly()
{
    TeardownRuntime();

    if (mModuleBytes.empty())
    {
        SetError("WASM effect cannot build a runtime without module bytes.");
        return false;
    }

    if (!IsHostingEnabled())
    {
        SetError("Custom Effects are turned off in Settings, so this module was not loaded.");
        return false;
    }

    if (std::string why; !WasmGeneratedCodeAllowed(&why))
    {
        SetError(why);
        return false;
    }

    if (!mEngine)
    {
        SetError("Failed to create Wasmtime engine.");
        return false;
    }

    if (mModuleBytes.size() > kMaxModuleBytes)
    {
        SetError("WASM module is larger than the " + Megabytes(static_cast<std::int64_t>(kMaxModuleBytes)) + " limit.");
        return false;
    }

    if (mModuleHash.empty())
    {
        mModuleHash = util::Sha256Hex(mModuleBytes);
    }

    if (SetupTimedOut(mModuleHash))
    {
        SetError("WASM module ran past its time limit while loading earlier in this session, so it is not loaded "
                 "again until the app restarts.");
        return false;
    }

    // Every load's setup calls, from the start function on, share this budget.
    BeginSetupBudget();

    if (std::string compileError; !(mModule = mRuntime->CompiledModule(mModuleHash, mModuleBytes, compileError)))
    {
        SetError("Failed to compile WASM module: " + compileError);
        TeardownRuntime();
        return false;
    }

    if (!CheckModuleImports())
    {
        TeardownRuntime();
        return false;
    }

    mLinker = wasmtime_linker_new(mEngine);

    if (!mLinker)
    {
        SetError("Failed to create Wasmtime linker.");
        TeardownRuntime();
        return false;
    }

    mStore = wasmtime_store_new(mEngine, this, nullptr);

    if (!mStore)
    {
        SetError("Failed to create Wasmtime store.");
        TeardownRuntime();
        return false;
    }

    // One instance with bounded memory and tables. Growth past a limit fails inside the guest
    // (memory.grow returns -1); a module that declares more than the limit fails to instantiate.
    wasmtime_store_limiter(mStore, kMaxGuestMemoryBytes, kMaxGuestTableElements, 1, 4, 1);

    mContext = wasmtime_store_context(mStore);

    if (!mContext)
    {
        SetError("Failed to access Wasmtime store context.");
        TeardownRuntime();
        return false;
    }

    const auto defineHostImport = [&](const char* fieldName, FunctionTypePtr&& type,
                                      wasmtime_func_unchecked_callback_t callback) -> bool {
        if (!type)
        {
            SetError(std::string("Failed to allocate Wasmtime signature for host import '") + fieldName + "'.");
            return false;
        }

        if (wasmtime_error_t* error =
                wasmtime_linker_define_func_unchecked(mLinker, "host", std::strlen("host"), fieldName,
                                                      std::strlen(fieldName), type.get(), callback, this, nullptr))
        {
            SetError(std::string("Failed to link host import '") + fieldName + "': " + TakeErrorMessage(error));
            return false;
        }

        return true;
    };

    if (!defineHostImport("param_handle",
                          MakeFunctionType(wasm_functype_new_2_1(wasm_valtype_new_i32(), wasm_valtype_new_i32(),
                                                                 wasm_valtype_new_i32())),
                          HostParamHandleRaw) ||
        !defineHostImport("param_value",
                          MakeFunctionType(wasm_functype_new_1_1(wasm_valtype_new_i32(), wasm_valtype_new_f32())),
                          HostParamValueRaw) ||
        !defineHostImport("tempo_bpm", MakeFunctionType(wasm_functype_new_0_1(wasm_valtype_new_f32())),
                          HostTempoBpmRaw) ||
        !defineHostImport("resource_handle",
                          MakeFunctionType(wasm_functype_new_2_1(wasm_valtype_new_i32(), wasm_valtype_new_i32(),
                                                                 wasm_valtype_new_i32())),
                          HostResourceHandleRaw) ||
        !defineHostImport("resource_size",
                          MakeFunctionType(wasm_functype_new_1_1(wasm_valtype_new_i32(), wasm_valtype_new_i32())),
                          HostResourceSizeRaw) ||
        !defineHostImport("resource_read", MakeResourceReadType(), HostResourceReadRaw))
    {
        TeardownRuntime();
        return false;
    }

    wasm_trap_t* trap = nullptr;

    // Instantiation runs the module's start function, so it is the first call that needs a deadline.
    ArmSetupDeadline();

    if (wasmtime_error_t* error = wasmtime_linker_instantiate(mLinker, mContext, mModule, &mInstance, &trap))
    {
        SetError(std::string("Failed to instantiate WASM module: ") + TakeErrorMessage(error));
        TeardownRuntime();
        return false;
    }

    if (trap)
    {
        if (IsInterruptTrap(trap))
        {
            MarkSetupTimedOut(mModuleHash);
        }

        SetError(std::string("Failed to instantiate WASM module: ") + TakeTrapMessage(trap));
        TeardownRuntime();
        return false;
    }

    mHasInstance = true;

    bool hasBufferFunction = false;

    if (!CheckAbiVersion() ||
        !LoadFunctionExport("audiofx_prepare", mPrepareFunction, true, mHasPrepareFunction, {WASM_F32, WASM_I32},
                            {WASM_I32}) ||
        !LoadFunctionExport("audiofx_reset", mResetFunction, true, mHasResetFunction, {}, {}) ||
        !LoadFunctionExport("audiofx_process", mProcessFunction, true, mHasProcessFunction, {WASM_I32}, {}) ||
        !LoadFunctionExport("audiofx_buffer_ptr", mBufferFunction, true, hasBufferFunction, {}, {WASM_I32}) ||
        !LoadFunctionExport("audiofx_get_latency_samples", mLatencyFunction, false, mHasLatencyFunction, {},
                            {WASM_I32}))
    {
        TeardownRuntime();
        return false;
    }

    wasmtime_extern_t memoryItem{};

    if (wasmtime_instance_export_get(mContext, &mInstance, "memory", std::strlen("memory"), &memoryItem))
    {
        if (memoryItem.kind == WASMTIME_EXTERN_MEMORY)
        {
            mGuestMemory = memoryItem.of.memory;
            mHasGuestMemory = true;
        }

        wasmtime_extern_delete(&memoryItem);
    }

    if (!mHasGuestMemory)
    {
        SetError("WASM module does not export its memory as 'memory'; a Custom Effect's audio and descriptor "
                 "are passed through it.");
        TeardownRuntime();
        return false;
    }

    return true;
}

// Before linking, so a module written for another interface is refused by name instead of by
// Wasmtime's "unknown import".
bool WasmEffect::CheckModuleImports()
{
    static constexpr std::array<std::string_view, 6> kHostImports{"param_handle",    "param_value",   "tempo_bpm",
                                                                  "resource_handle", "resource_size", "resource_read"};
    static constexpr std::array<std::string_view, 3> kAbi1Imports{"read_param", "read_resource_size",
                                                                  "read_resource_byte"};

    wasm_importtype_vec_t imports;
    wasmtime_module_imports(mModule, &imports);
    std::string problem;

    for (std::size_t i = 0; i < imports.size && problem.empty(); ++i)
    {
        const std::string moduleName = CopyWasmMessage(*wasm_importtype_module(imports.data[i]));
        const std::string fieldName = CopyWasmMessage(*wasm_importtype_name(imports.data[i]));

        if (moduleName == "host" &&
            std::find(kAbi1Imports.begin(), kAbi1Imports.end(), fieldName) != kAbi1Imports.end())
        {
            problem = "WASM module was written for Custom Effect ABI 1 (it imports host." + fieldName + ")." +
                      kAbiMigrationHint;
        }
        else if (moduleName != "host" ||
                 std::find(kHostImports.begin(), kHostImports.end(), fieldName) == kHostImports.end())
        {
            problem = "WASM module imports '" + moduleName + "." + fieldName +
                      "', which a Custom Effect is not given. The host provides host.param_handle, "
                      "host.param_value, host.tempo_bpm, host.resource_handle, host.resource_size and "
                      "host.resource_read.";
        }
    }

    wasm_importtype_vec_delete(&imports);

    if (!problem.empty())
    {
        SetError(problem);
        return false;
    }

    return true;
}

bool WasmEffect::CheckAbiVersion()
{
    wasmtime_func_t abiFunction{};
    bool hasAbiFunction = false;

    if (!LoadFunctionExport("audiofx_abi_version", abiFunction, false, hasAbiFunction, {}, {WASM_I32}))
    {
        return false;
    }

    if (!hasAbiFunction)
    {
        SetError(std::string("WASM module does not export audiofx_abi_version, so it was written for Custom Effect "
                             "ABI 1.") +
                 kAbiMigrationHint);
        return false;
    }

    const auto version = CallGuestI32(abiFunction, "audiofx_abi_version");

    if (!version)
    {
        return false;
    }

    if (*version != kAbiVersion)
    {
        SetError("WASM module declares Custom Effect ABI " + std::to_string(*version) + "; this host runs ABI " +
                 std::to_string(kAbiVersion) + ".");
        return false;
    }

    return true;
}

bool WasmEffect::CallGuest(wasmtime_func_t& function, wasmtime_val_raw_t* argsAndResults, std::size_t count,
                           const char* what)
{
    wasm_trap_t* trap = nullptr;

    if (wasmtime_error_t* error = wasmtime_func_call_unchecked(mContext, &function, argsAndResults, count, &trap))
    {
        SetError(std::string("WASM ") + what + " failed: " + TakeErrorMessage(error));
        return false;
    }

    if (trap)
    {
        // Out of time in a setup call: remembered, so the next load doesn't spend the budget again.
        if (!mInAudioThreadCall && IsInterruptTrap(trap) && !mModuleHash.empty())
        {
            MarkSetupTimedOut(mModuleHash);
        }

        SetError(std::string("WASM ") + what + " trapped: " + TakeTrapMessage(trap));
        return false;
    }

    return true;
}

bool WasmEffect::CallGuestOnAudioThread(wasmtime_func_t& function, wasmtime_val_raw_t* argsAndResults,
                                        std::size_t count, const char* what)
{
    mInAudioThreadCall = true;
    const bool called = CallGuest(function, argsAndResults, count, what);
    mInAudioThreadCall = false;

    if (!called)
    {
        return false;
    }

    // Growing memory on the audio thread is a system call, and memory past what prepare took
    // would go uncounted.
    if (wasmtime_memory_data_size(mContext, &mGuestMemory) != mPreparedMemoryBytes)
    {
        SetError(std::string("WASM ") + what +
                 " grew the module's memory, which is not allowed on the audio thread; take all the memory the "
                 "module needs in audiofx_prepare.");
        return false;
    }

    return true;
}

// Only for a function LoadFunctionExport checked as () -> i32.
std::optional<std::int32_t> WasmEffect::CallGuestI32(wasmtime_func_t& function, const char* functionName)
{
    ArmSetupDeadline();
    wasmtime_val_raw_t result{};

    if (!CallGuest(function, &result, 1, (std::string("call to '") + functionName + "'").c_str()))
    {
        return std::nullopt;
    }

    return result.i32;
}

bool WasmEffect::LoadFunctionExport(const char* exportName, wasmtime_func_t& outFunction, bool required, bool& found,
                                    std::initializer_list<wasm_valkind_t> params,
                                    std::initializer_list<wasm_valkind_t> results)
{
    outFunction = {};
    found = false;

    if (!mContext || !mHasInstance)
    {
        SetError("WASM runtime is not ready for export lookup.");
        return false;
    }

    wasmtime_extern_t item{};

    if (!wasmtime_instance_export_get(mContext, &mInstance, exportName, std::strlen(exportName), &item))
    {
        if (required)
        {
            SetError(std::string("WASM module is missing required export '") + exportName + "'.");
            return false;
        }

        return true;
    }

    if (item.kind != WASMTIME_EXTERN_FUNC)
    {
        wasmtime_extern_delete(&item);
        SetError(std::string("WASM export '") + exportName + "' is not a function.");
        return false;
    }

    // Every call into the guest is unchecked, so this check is what keeps a call's arguments and
    // results the shape the guest expects.
    wasm_functype_t* type = wasmtime_func_type(mContext, &item.of.func);
    const bool matches = type && SameValueKinds(*wasm_functype_params(type), params) &&
                         SameValueKinds(*wasm_functype_results(type), results);

    if (!matches)
    {
        std::string message = std::string("WASM export '") + exportName + "' must take " + ValueKindList(params) +
                              " and return " + ValueKindList(results);

        if (type)
        {
            message += ", but takes " + ValueKindList(*wasm_functype_params(type)) + " and returns " +
                       ValueKindList(*wasm_functype_results(type));
        }

        message += ".";

        // ABI 2 as first committed processed one sample per call.
        if (std::strcmp(exportName, "audiofx_process") == 0)
        {
            message += " audiofx_process runs a block of samples in the buffer audiofx_buffer_ptr returns.";
        }

        if (type)
        {
            wasm_functype_delete(type);
        }

        wasmtime_extern_delete(&item);
        SetError(message);
        return false;
    }

    wasm_functype_delete(type);
    outFunction = item.of.func;
    found = true;
    wasmtime_extern_delete(&item);
    return true;
}

bool WasmEffect::InvokePrepare()
{
    if (!mHasPrepareFunction || !mContext)
    {
        return false;
    }

    std::array<wasmtime_val_raw_t, 2> values{};
    values[0].f32 = static_cast<float>(mSampleRate);
    // The guest's block, never the host's own when that is longer: Process splits a long block.
    values[1].i32 = static_cast<int32_t>(std::min(mMaxBlockSize, kMaxGuestBlockFrames));
    ArmSetupDeadline();

    if (!CallGuest(mPrepareFunction, values.data(), values.size(), "prepare"))
    {
        return false;
    }

    const int32_t status = values[0].i32;

    if (status != 0)
    {
        std::ostringstream error;
        error << "WASM prepare returned non-zero status " << status << '.';
        SetError(error.str());
        return false;
    }

    return BindGuestBuffer();
}

// After prepare, which is where a module sizes its buffer for the block size it was given.
bool WasmEffect::BindGuestBuffer()
{
    mGuestBlockFrames = 0;
    const auto pointer = CallGuestI32(mBufferFunction, "audiofx_buffer_ptr");

    if (!pointer)
    {
        return false;
    }

    const std::size_t memorySize = mHasGuestMemory ? wasmtime_memory_data_size(mContext, &mGuestMemory) : 0;
    const auto frames = static_cast<std::size_t>(std::clamp(mMaxBlockSize, 0, kMaxGuestBlockFrames));
    const std::size_t bytes = 2u * frames * sizeof(float);

    if (*pointer < 0 || (*pointer % static_cast<int32_t>(alignof(float))) != 0 ||
        static_cast<std::size_t>(*pointer) > memorySize || bytes > memorySize - static_cast<std::size_t>(*pointer))
    {
        SetError("WASM audiofx_buffer_ptr returned " + std::to_string(*pointer) + ", which is not a 4-byte aligned " +
                 "address with room for 2 x " + std::to_string(frames) + " f32 samples in the module's " +
                 std::to_string(memorySize) + "-byte memory.");
        return false;
    }

    mGuestBufferOffset = static_cast<std::size_t>(*pointer);
    mGuestBlockFrames = static_cast<int>(frames);
    mPreparedMemoryBytes = memorySize;
    return true;
}

bool WasmEffect::InvokeProcessBlock(const float* left, const float* right, int frames, float inputGain, float*& wetLeft,
                                    float*& wetRight)
{
    if (!mHasProcessFunction || !mContext || frames <= 0 || frames > mGuestBlockFrames)
    {
        return false;
    }

    // Looked up per block: memory.grow can move the guest's memory, never shrink it.
    auto* buffer = reinterpret_cast<float*>(wasmtime_memory_data(mContext, &mGuestMemory) + mGuestBufferOffset);
    float* guestLeft = buffer;
    float* guestRight = buffer + mGuestBlockFrames;

    for (int i = 0; i < frames; ++i)
    {
        guestLeft[i] = left[i] * inputGain;
        guestRight[i] = right[i] * inputGain;
    }

    wasmtime_val_raw_t value{};
    value.i32 = frames;

    if (!CallGuestOnAudioThread(mProcessFunction, &value, 1, "process"))
    {
        StopGuest();
        return false;
    }

    buffer = reinterpret_cast<float*>(wasmtime_memory_data(mContext, &mGuestMemory) + mGuestBufferOffset);
    wetLeft = buffer;
    wetRight = buffer + mGuestBlockFrames;
    return true;
}

std::optional<int> WasmEffect::QueryLatencySamples()
{
    if (!mHasLatencyFunction || !mContext)
    {
        return 0;
    }

    const auto latencySamples = CallGuestI32(mLatencyFunction, "audiofx_get_latency_samples");

    if (!latencySamples)
    {
        return 0;
    }

    // The figure reaches the DAW's delay compensation and the chain's latency sums, so a huge one
    // would hold every track back or overflow them.
    if (*latencySamples > kMaxGuestLatencySamples)
    {
        SetError("WASM module reports " + std::to_string(*latencySamples) + " samples of latency; the limit is " +
                 std::to_string(kMaxGuestLatencySamples) + ".");
        return std::nullopt;
    }

    return std::max(*latencySamples, 0);
}

bool WasmEffect::LoadGuestDescriptor()
{
    ResetGuestDescriptor();

    // Every module describes itself: the descriptor is the only place its param ids come from.
    wasmtime_func_t descriptorPtrFunction{};
    wasmtime_func_t descriptorLenFunction{};
    bool hasDescriptorPtr = false;
    bool hasDescriptorLen = false;

    if (!LoadFunctionExport("audiofx_descriptor_ptr", descriptorPtrFunction, true, hasDescriptorPtr, {}, {WASM_I32}) ||
        !LoadFunctionExport("audiofx_descriptor_len", descriptorLenFunction, true, hasDescriptorLen, {}, {WASM_I32}))
    {
        return false;
    }

    const auto descriptorPtr = CallGuestI32(descriptorPtrFunction, "audiofx_descriptor_ptr");
    const auto descriptorLen = CallGuestI32(descriptorLenFunction, "audiofx_descriptor_len");

    if (!descriptorPtr || !descriptorLen)
    {
        return false;
    }

    if (*descriptorPtr < 0 || *descriptorLen < 0)
    {
        SetError("WASM descriptor pointer and length must be non-negative.");
        return false;
    }

    if (*descriptorLen == 0)
    {
        ApplyGuestDescriptor({});
        return true;
    }

    wasmtime_extern_t memoryItem{};

    if (!wasmtime_instance_export_get(mContext, &mInstance, "memory", std::strlen("memory"), &memoryItem))
    {
        SetError("WASM descriptor exports require an exported linear memory named 'memory'.");
        return false;
    }

    if (memoryItem.kind != WASMTIME_EXTERN_MEMORY)
    {
        wasmtime_extern_delete(&memoryItem);
        SetError("WASM export 'memory' is not a memory object.");
        return false;
    }

    const size_t memorySize = wasmtime_memory_data_size(mContext, &memoryItem.of.memory);
    std::uint8_t* memoryData = wasmtime_memory_data(mContext, &memoryItem.of.memory);
    const std::size_t descriptorOffset = static_cast<std::size_t>(*descriptorPtr);
    const std::size_t descriptorSize = static_cast<std::size_t>(*descriptorLen);

    if (!memoryData || descriptorOffset + descriptorSize > memorySize)
    {
        wasmtime_extern_delete(&memoryItem);
        SetError("WASM descriptor range falls outside exported guest memory.");
        return false;
    }

    if (descriptorSize > kMaxDescriptorBytes)
    {
        wasmtime_extern_delete(&memoryItem);
        SetError("WASM descriptor is larger than the 2 MB limit.");
        return false;
    }

    const std::string descriptorBlob(reinterpret_cast<const char*>(memoryData + descriptorOffset), descriptorSize);
    wasmtime_extern_delete(&memoryItem);

    std::string parseError;
    const auto descriptor = ParseDescriptorBlob(descriptorBlob, &parseError);

    if (!descriptor)
    {
        SetError(parseError.empty() ? "Failed to parse WASM descriptor." : parseError);
        return false;
    }

    ApplyGuestDescriptor(*descriptor);
    return true;
}

// Runs only off the audio thread (construction, LoadResources, rebuilding the runtime). The
// values set so far are kept by id, so a rebuild, or a new version of the module that keeps an
// id, picks them up again in ApplyGuestDescriptor.
void WasmEffect::ResetGuestDescriptor()
{
    for (std::size_t index = 0; mHasGuestDescriptor && index < mGuestParamCount; ++index)
    {
        mPendingGuestParamValues[mGuestDescriptor.parameters[index].definition.id] = mGuestValues[index];
    }

    mGuestDescriptor = {};
    mGuestParamIndex.clear();
    mGuestParamCount = 0;
    mGuestResourceCount = 0;
    mGuestResourceSlots.fill(-1);
    mHasGuestDescriptor = false;
    mGuestValues.fill(0.0);
}

void WasmEffect::ApplyGuestDescriptor(const WasmModuleDescriptor& descriptor)
{
    ResetGuestDescriptor();
    mGuestDescriptor = descriptor;
    mGuestParamCount = std::min(descriptor.parameters.size(), kMaxGuestParams);

    for (std::size_t index = 0; index < mGuestParamCount; ++index)
    {
        const auto& definition = descriptor.parameters[index].definition;
        const auto pendingIt = mPendingGuestParamValues.find(definition.id);
        mGuestValues[index] = pendingIt != mPendingGuestParamValues.end() ? pendingIt->second : definition.defaultValue;
        mGuestParamIndex[definition.id] = index;
    }

    mPendingGuestParamValues.clear();
    BindGuestResources();

    // Fresh bases for every instance; ids are what stay the same.
    std::random_device device;
    std::uniform_int_distribution<std::int32_t> base(1 << 16, 1 << 30);
    mGuestHandleBase = base(device);

    do
    {
        mGuestResourceHandleBase = base(device);
    } while (std::abs(static_cast<std::int64_t>(mGuestResourceHandleBase) - mGuestHandleBase) <
             static_cast<std::int64_t>(kMaxGuestParams + kMaxGuestResources));

    mHasGuestDescriptor = true;
}

void WasmEffect::TeardownRuntime()
{
    mPrepareFunction = {};
    mResetFunction = {};
    mProcessFunction = {};
    mLatencyFunction = {};
    mBufferFunction = {};
    mGuestMemory = {};
    mGuestBufferOffset = 0;
    mGuestBlockFrames = 0;
    mPreparedMemoryBytes = 0;
    mInAudioThreadCall = false;
    // The guest's memory goes with its store; its files stay counted until they are let go.
    AccountGuestBytes(mAccountedResourceBytes, 0);
    mHasInstance = false;
    mHasGuestMemory = false;
    mHasPrepareFunction = false;
    mHasResetFunction = false;
    mHasProcessFunction = false;
    mHasLatencyFunction = false;
    mRuntimeReady = false;
    mContext = nullptr;

    if (mLinker)
    {
        wasmtime_linker_delete(mLinker);
        mLinker = nullptr;
    }

    if (mStore)
    {
        wasmtime_store_delete(mStore);
        mStore = nullptr;
    }

    if (mModule)
    {
        wasmtime_module_delete(mModule);
        mModule = nullptr;
    }
}

void WasmEffect::SetError(const std::string& message)
{
    mLastError = message;
}

void RegisterWasmEffect()
{
    const auto makeParam = [](std::string id, std::string displayName, double minValue, double maxValue,
                              double defaultValue, std::string unit, double step, std::string group = {},
                              bool advanced = false) {
        ParameterDef param;
        param.id = id;
        param.displayName = displayName;
        param.defaultValue = defaultValue;
        param.minValue = minValue;
        param.maxValue = maxValue;
        param.unit = unit;
        param.step = step;
        param.group = std::move(group);
        param.advanced = advanced;
        return param;
    };

    EffectTypeInfo info;
    info.type = EffectGuids::kWasmHost;
    info.displayName = "Custom Effect";
    info.description = "Runs a stereo WASM effect that describes its own parameters and optional resources.";
    info.category = "utility";
    info.requiresResource = true;
    info.requiresTempo = true;
    info.resourceType = "wasm";
    info.aliases = {"wasm_host"};
    info.parameters = {
        makeParam("mix", "Mix", 0.0, 1.0, 1.0, "", 0.01, "Host"),
        makeParam("inputGainDb", "Input Gain", -24.0, 24.0, 0.0, "dB", 0.1, "Host", true),
        makeParam("outputGainDb", "Output Gain", -24.0, 24.0, 0.0, "dB", 0.1, "Host", true),
    };
    info.exposedResources = {
        {"module", "Module", "", "wasm", 0, true, {}, std::nullopt},
    };

    EffectRegistry::Instance().Register(info.type, info, []() { return std::make_unique<WasmEffect>(); });
}
} // namespace guitarfx