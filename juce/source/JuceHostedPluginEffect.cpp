#include "JuceHostedPluginEffect.h"

#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "resources/PluginBinaryInfo.h"
#include "resources/PluginPathUtils.h"
#include "util/PathEncoding.h"
#include "util/SessionLog.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <iomanip>
#include <optional>
#include <sstream>
#include <system_error>
#include <utility>

namespace guitarfx
{
namespace
{
JuceHostedPluginEffect* sActiveHostedPluginEditorOwner = nullptr;

constexpr const char* kPluginStateBase64ConfigKey = "pluginStateBase64";
constexpr const char* kPluginStableIdConfigKey = "pluginStableId";
constexpr const char* kPluginIdentifierConfigKey = "pluginIdentifier";
constexpr const char* kPluginFormatConfigKey = "pluginFormat";
constexpr const char* kPluginNameConfigKey = "pluginName";
constexpr const char* kPluginManufacturerConfigKey = "pluginManufacturer";
constexpr const char* kPluginLastErrorCodeConfigKey = "lastErrorCode";
constexpr std::uint64_t kFNVOffsetBasis = 14695981039346656037ull;
constexpr std::uint64_t kFNVPrime = 1099511628211ull;

// Backward-compatible hosted plugin state envelope: raw JUCE state chunk plus
// current program and host-visible automatable parameter values.
constexpr char kHostedPluginStateEnvelopeMagic[] = {'G', 'F', 'X', 'H', 'P', 'S', 'T', '1'};
constexpr int kHostedPluginStateEnvelopeVersion = 1;

struct HostedParameterState
{
    int index = -1;
    std::string parameterId;
    float value = 0.0f;
};

struct HostedPluginStateSnapshot
{
    juce::MemoryBlock rawPluginState;
    int currentProgram = -1;
    std::vector<HostedParameterState> parameters;
};

enum class HostedPluginStateEnvelopeDecodeResult
{
    notEnvelope,
    success,
    invalid,
};

std::string SummarizePluginSnapshot(juce::AudioPluginInstance& plugin);

/**
 * Holds off auto-capture for the duration of a scope.
 *
 * Used around every region that holds mPluginProcessLock while calling into the
 * hosted plugin. Plugins notify the host from inside prepareToPlay, reset and editor
 * lifecycle, and a capture raised there is worthless: the state is mid-change, and
 * the operation that owns the region restores or re-reads it on the way out.
 */
class AutoCaptureSuppressionScope
{
  public:
    explicit AutoCaptureSuppressionScope(std::atomic<int>& depth) : mDepth(depth)
    {
        mDepth.fetch_add(1, std::memory_order_acq_rel);
    }

    ~AutoCaptureSuppressionScope()
    {
        mDepth.fetch_sub(1, std::memory_order_acq_rel);
    }

    AutoCaptureSuppressionScope(const AutoCaptureSuppressionScope&) = delete;
    AutoCaptureSuppressionScope& operator=(const AutoCaptureSuppressionScope&) = delete;

  private:
    std::atomic<int>& mDepth;
};

double Clamp(double value, double minimum, double maximum)
{
    return std::min(maximum, std::max(minimum, value));
}

float DbToLinear(double db)
{
    return static_cast<float>(std::pow(10.0, db / 20.0));
}

juce::String ToJucePath(const std::filesystem::path& path)
{
#if JUCE_WINDOWS
    const auto widePath = path.wstring();
    return juce::String(widePath.c_str());
#else
    return juce::String(path.string());
#endif
}

// UTF-8 with the platform's own separators. Not path::string(): on Windows that is
// the ANSI code page, which garbles a plugin under a folder like "Müzik" and throws
// for a name the code page cannot spell.
std::string ToDisplayPath(const std::filesystem::path& path)
{
    const auto utf8 = path.u8string();
    return std::string(utf8.begin(), utf8.end());
}

std::string FromJuceString(const juce::String& value)
{
    return value.toStdString();
}

std::string NormalizePluginIdentityToken(std::string_view value)
{
    std::string normalized;
    normalized.reserve(value.size());

    bool lastWasSeparator = false;

    for (const char raw : value)
    {
        const unsigned char ch = static_cast<unsigned char>(raw);

        if (std::isalnum(ch))
        {
            normalized.push_back(static_cast<char>(std::tolower(ch)));
            lastWasSeparator = false;
            continue;
        }

        if (!normalized.empty() && !lastWasSeparator)
        {
            normalized.push_back('-');
            lastWasSeparator = true;
        }
    }

    while (!normalized.empty() && normalized.back() == '-')
    {
        normalized.pop_back();
    }

    return normalized;
}

bool ContainsCaseInsensitive(std::string_view text, std::string_view token)
{
    if (token.empty() || text.size() < token.size())
    {
        return false;
    }

    auto toLowerAscii = [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); };

    for (std::size_t i = 0; i <= text.size() - token.size(); ++i)
    {
        bool matches = true;

        for (std::size_t j = 0; j < token.size(); ++j)
        {
            if (toLowerAscii(static_cast<unsigned char>(text[i + j])) !=
                toLowerAscii(static_cast<unsigned char>(token[j])))
            {
                matches = false;
                break;
            }
        }

        if (matches)
        {
            return true;
        }
    }

    return false;
}

bool IsBlockedSelfHostedPluginCandidate(const juce::PluginDescription& description,
                                        const std::filesystem::path& resolvedPath)
{
    const std::string pluginName = FromJuceString(description.name);
    const std::string pluginIdentifier = FromJuceString(description.createIdentifierString());
    const std::string pluginFileOrId = FromJuceString(description.fileOrIdentifier);
    const std::string pluginFormat = FromJuceString(description.pluginFormatName);
    const std::string pathText = ToDisplayPath(resolvedPath);

    return ContainsCaseInsensitive(pluginName, "soundshed");
}

std::string BuildPluginStableId(const juce::PluginDescription& description, const std::filesystem::path& pluginPath)
{
    const std::string normalizedManufacturer =
        NormalizePluginIdentityToken(FromJuceString(description.manufacturerName));
    std::string normalizedName = NormalizePluginIdentityToken(FromJuceString(description.name));

    if (normalizedName.empty())
    {
        normalizedName = NormalizePluginIdentityToken(ToDisplayPath(pluginPath.stem()));
    }

    if (!normalizedManufacturer.empty() && !normalizedName.empty())
    {
        return normalizedManufacturer + "." + normalizedName;
    }

    if (!normalizedName.empty())
    {
        return normalizedName;
    }

    return normalizedManufacturer;
}

std::string ToLowerAscii(std::string value)
{
    std::transform(value.begin(), value.end(), value.begin(),
                   [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });
    return value;
}

// Map stored format hints ("vst3", "au", "AudioUnit", ...) onto the names JUCE
// format objects report, so resource-metadata hints never block scanning.
juce::String NormalizePluginFormatHint(const std::string& hint)
{
    const std::string lower = ToLowerAscii(hint);

    if (lower.empty())
    {
        return {};
    }

    if (lower == "vst3")
    {
        return "VST3";
    }

    if (lower == "au" || lower == "audiounit" || lower == "audio unit" || lower == "component")
    {
        return "AudioUnit";
    }

    if (lower == "lv2")
    {
        return "LV2";
    }

    if (lower == "vst" || lower == "vst2")
    {
        return "VST";
    }

    return juce::String(hint);
}

std::string GetSupportedPluginFormatsDescription()
{
    using pluginpath::PluginFormat;
    using pluginpath::PluginFormatDisplayName;

    std::string description{PluginFormatDisplayName(PluginFormat::VST3)};
#if JUCE_MAC
    description += ", ";
    description += PluginFormatDisplayName(PluginFormat::AudioUnit);
#endif
    description += ", ";
    description += PluginFormatDisplayName(PluginFormat::LV2);
#if defined(GUITARFX_HOST_LEGACY_PLUGINS) && GUITARFX_HOST_LEGACY_PLUGINS
    description += " and ";
    description += PluginFormatDisplayName(PluginFormat::VST2);
#endif
    return description;
}

// The single owner of "why can't this load?" wording. The browse dialog
// deliberately does not second-guess a selection — it hands whatever the user
// picked to the loader, and every rejection is explained from here.
//
// Returns an empty string when the path looks like a supported plugin type.
std::string DescribeUnsupportedPluginFile(const std::filesystem::path& path)
{
    // A plugin is a file or a bundle directory. A plain folder is neither.
    std::error_code ec;

    if (std::filesystem::is_directory(path, ec) && !ec && !pluginpath::HasPluginBundleSuffix(path))
    {
        return "'" + ToDisplayPath(path) +
               "' is a folder, not a plugin. Select the plugin"
               " itself, or a file inside its bundle. Supported formats: " +
               GetSupportedPluginFormatsDescription() + ".";
    }

    switch (pluginpath::PluginFormatFromPath(path))
    {
    case pluginpath::PluginFormat::VST3:
    case pluginpath::PluginFormat::LV2:
        return {};

    case pluginpath::PluginFormat::AudioUnit:
#if JUCE_MAC
        return {};
#else
        return "Audio Unit plugins are only supported on macOS. Please select the VST3 version of this plugin instead.";
#endif

    case pluginpath::PluginFormat::VST2:
#if defined(GUITARFX_HOST_LEGACY_PLUGINS) && GUITARFX_HOST_LEGACY_PLUGINS
        return {};
#else
        return "Legacy (.dll/.vst/.so) plugin hosting is disabled in this build. Please select the VST3 version of this plugin instead.";
#endif

    case pluginpath::PluginFormat::CLAP:
        return "CLAP plugins are not supported. Please select the VST3 version of this plugin instead.";

    case pluginpath::PluginFormat::AAX:
        return "AAX (Pro Tools) plugins are not supported. Please select the VST3 version of this plugin instead.";

    case pluginpath::PluginFormat::Unknown:
        break;
    }

    const std::string extension = ToLowerAscii(ToDisplayPath(path.extension()));

#if JUCE_LINUX

    // A bare .so outside any bundle can still be an LV2 binary; let the scanner decide.
    if (extension == ".so")
    {
        return {};
    }

#endif

    return "Unrecognized plugin file type '" + (extension.empty() ? std::string{"(none)"} : extension) +
           "'. Supported plugin formats on this platform: " + GetSupportedPluginFormatsDescription() + ".";
}

std::string DescribeRegisteredFormats(const juce::AudioPluginFormatManager& manager)
{
    std::ostringstream stream;
    stream << "count=" << manager.getNumFormats() << " [";

    for (int i = 0; i < manager.getNumFormats(); ++i)
    {
        if (i > 0)
        {
            stream << ", ";
        }

        auto* format = manager.getFormat(i);
        stream << (format != nullptr ? FromJuceString(format->getName()) : std::string{"<null>"});
    }

    stream << "]";
    return stream.str();
}

std::string DescribePluginDescriptionForLog(const juce::PluginDescription& description)
{
    std::ostringstream stream;
    stream << "name='" << FromJuceString(description.name) << "', format='"
           << FromJuceString(description.pluginFormatName) << "', manufacturer='"
           << FromJuceString(description.manufacturerName) << "', category='" << FromJuceString(description.category)
           << "', fileOrIdentifier='" << FromJuceString(description.fileOrIdentifier) << "', identifier='"
           << FromJuceString(description.createIdentifierString()) << "'";
    return stream.str();
}

std::string DescribeBundlePayloadForLog(const std::filesystem::path& path)
{
#if JUCE_MAC
    std::error_code ec;

    if (!std::filesystem::is_directory(path, ec))
    {
        return "path is not a directory bundle";
    }

    const auto macOsDir = path / "Contents" / "MacOS";

    if (!std::filesystem::exists(macOsDir, ec))
    {
        return "missing Contents/MacOS";
    }

    if (!std::filesystem::is_directory(macOsDir, ec))
    {
        return "Contents/MacOS exists but is not a directory";
    }

    std::size_t executableCount = 0;
    std::vector<std::string> sampleNames;

    for (std::filesystem::directory_iterator
             it(macOsDir, std::filesystem::directory_options::skip_permission_denied, ec),
         end;
         it != end && !ec; it.increment(ec))
    {
        const auto candidate = it->path();

        if (std::filesystem::is_regular_file(candidate, ec))
        {
            ++executableCount;

            if (sampleNames.size() < 4)
            {
                sampleNames.push_back(candidate.filename().string());
            }
        }
    }

    std::ostringstream stream;
    stream << "Contents/MacOS regularFiles=" << executableCount;

    if (!sampleNames.empty())
    {
        stream << " [";

        for (std::size_t i = 0; i < sampleNames.size(); ++i)
        {
            if (i > 0)
            {
                stream << ", ";
            }

            stream << sampleNames[i];
        }

        stream << "]";
    }

    return stream.str();
#else
    juce::ignoreUnused(path);
    return {};
#endif
}

// The session log, timestamped like the controller's own lines, and never stdout or
// stderr (see util/SessionLog.h).
void AppendHostedPluginTrace(const std::string& message)
{
    util::AppendSessionLog("[HostedPluginEffect] " + message);
}

void HashBytes(std::uint64_t& hash, const void* data, std::size_t size)
{
    const auto* bytes = static_cast<const unsigned char*>(data);

    for (std::size_t index = 0; index < size; ++index)
    {
        hash ^= static_cast<std::uint64_t>(bytes[index]);
        hash *= kFNVPrime;
    }
}

std::string HashStringForLog(std::string_view value)
{
    std::uint64_t hash = kFNVOffsetBasis;
    HashBytes(hash, value.data(), value.size());

    std::ostringstream stream;
    stream << "0x" << std::hex << std::setw(16) << std::setfill('0') << hash;
    return stream.str();
}

std::string GetHostedParameterId(const juce::AudioProcessorParameter& parameter)
{
    if (const auto* hostedParameter = dynamic_cast<const juce::HostedAudioProcessorParameter*>(&parameter))
    {
        return FromJuceString(hostedParameter->getParameterID());
    }

    return {};
}

bool DecodeBase64State(const std::string& value, juce::MemoryBlock& state)
{
    juce::MemoryOutputStream standardDecoded;

    if (juce::Base64::convertFromBase64(standardDecoded, juce::String(value)))
    {
        state = standardDecoded.getMemoryBlock();
        return true;
    }

    return state.fromBase64Encoding(juce::String(value));
}

bool HasHostedPluginStateData(const HostedPluginStateSnapshot& snapshot)
{
    return !snapshot.rawPluginState.isEmpty() || snapshot.currentProgram >= 0 || !snapshot.parameters.empty();
}

HostedPluginStateSnapshot CaptureHostedPluginStateSnapshot(juce::AudioPluginInstance& plugin)
{
    HostedPluginStateSnapshot snapshot;

    try
    {
        plugin.getStateInformation(snapshot.rawPluginState);
    }
    catch (const std::exception& ex)
    {
        AppendHostedPluginTrace("CaptureHostedPluginStateSnapshot getStateInformation threw: " +
                                std::string(ex.what()));
    }
    catch (...)
    {
        AppendHostedPluginTrace("CaptureHostedPluginStateSnapshot getStateInformation threw an unknown exception");
    }

    if (plugin.getNumPrograms() > 1)
    {
        snapshot.currentProgram = plugin.getCurrentProgram();
    }

    const auto& parameters = plugin.getParameters();
    snapshot.parameters.reserve(parameters.size());

    for (auto* parameter : parameters)
    {
        if (parameter == nullptr || !parameter->isAutomatable())
        {
            continue;
        }

        snapshot.parameters.push_back(HostedParameterState{
            parameter->getParameterIndex(),
            GetHostedParameterId(*parameter),
            parameter->getValue(),
        });
    }

    return snapshot;
}

std::string EncodeHostedPluginStateBase64(const HostedPluginStateSnapshot& snapshot)
{
    if (!HasHostedPluginStateData(snapshot))
    {
        return {};
    }

    juce::MemoryOutputStream encoded;
    encoded.write(kHostedPluginStateEnvelopeMagic, sizeof(kHostedPluginStateEnvelopeMagic));
    encoded.writeInt(kHostedPluginStateEnvelopeVersion);
    encoded.writeInt(snapshot.currentProgram);
    encoded.writeInt(static_cast<int>(snapshot.parameters.size()));
    encoded.writeInt(static_cast<int>(snapshot.rawPluginState.getSize()));

    if (!snapshot.rawPluginState.isEmpty())
    {
        encoded.write(snapshot.rawPluginState.getData(), snapshot.rawPluginState.getSize());
    }

    for (const auto& parameter : snapshot.parameters)
    {
        encoded.writeInt(parameter.index);
        encoded.writeString(juce::String(parameter.parameterId));
        encoded.write(&parameter.value, sizeof(parameter.value));
    }

    return FromJuceString(juce::Base64::toBase64(encoded.getData(), encoded.getDataSize()));
}

HostedPluginStateEnvelopeDecodeResult DecodeHostedPluginStateEnvelope(const juce::MemoryBlock& state,
                                                                      HostedPluginStateSnapshot& snapshot)
{
    snapshot = {};

    if (state.getSize() < sizeof(kHostedPluginStateEnvelopeMagic))
    {
        return HostedPluginStateEnvelopeDecodeResult::notEnvelope;
    }

    if (std::memcmp(state.getData(), kHostedPluginStateEnvelopeMagic, sizeof(kHostedPluginStateEnvelopeMagic)) != 0)
    {
        return HostedPluginStateEnvelopeDecodeResult::notEnvelope;
    }

    juce::MemoryInputStream stream(state, false);
    char magic[sizeof(kHostedPluginStateEnvelopeMagic)]{};

    if (stream.read(magic, sizeof(magic)) != static_cast<int>(sizeof(magic)) ||
        std::memcmp(magic, kHostedPluginStateEnvelopeMagic, sizeof(magic)) != 0)
    {
        return HostedPluginStateEnvelopeDecodeResult::invalid;
    }

    if (stream.readInt() != kHostedPluginStateEnvelopeVersion)
    {
        return HostedPluginStateEnvelopeDecodeResult::invalid;
    }

    snapshot.currentProgram = stream.readInt();
    const int parameterCount = stream.readInt();
    const int rawStateSize = stream.readInt();

    if (parameterCount < 0 || parameterCount > 32768 || rawStateSize < 0)
    {
        return HostedPluginStateEnvelopeDecodeResult::invalid;
    }

    if (stream.getNumBytesRemaining() < rawStateSize)
    {
        return HostedPluginStateEnvelopeDecodeResult::invalid;
    }

    snapshot.rawPluginState.setSize(static_cast<size_t>(rawStateSize));

    if (rawStateSize > 0 && stream.read(snapshot.rawPluginState.getData(), rawStateSize) != rawStateSize)
    {
        return HostedPluginStateEnvelopeDecodeResult::invalid;
    }

    snapshot.parameters.reserve(static_cast<size_t>(parameterCount));

    for (int index = 0; index < parameterCount; ++index)
    {
        HostedParameterState parameter;
        parameter.index = stream.readInt();
        parameter.parameterId = FromJuceString(stream.readString());

        float value = 0.0f;

        if (stream.read(&value, sizeof(value)) != static_cast<int>(sizeof(value)))
        {
            return HostedPluginStateEnvelopeDecodeResult::invalid;
        }

        if (!std::isfinite(value))
        {
            return HostedPluginStateEnvelopeDecodeResult::invalid;
        }

        parameter.value = std::clamp(value, 0.0f, 1.0f);
        snapshot.parameters.push_back(std::move(parameter));
    }

    return HostedPluginStateEnvelopeDecodeResult::success;
}

bool DecodeHostedPluginStateBase64(const std::string& value, HostedPluginStateSnapshot& snapshot)
{
    juce::MemoryBlock decoded;

    if (!DecodeBase64State(value, decoded))
    {
        return false;
    }

    const auto result = DecodeHostedPluginStateEnvelope(decoded, snapshot);

    if (result == HostedPluginStateEnvelopeDecodeResult::invalid)
    {
        return false;
    }

    if (result == HostedPluginStateEnvelopeDecodeResult::notEnvelope)
    {
        snapshot = {};
        snapshot.rawPluginState = decoded;
    }

    return true;
}

juce::AudioProcessorParameter* FindHostedPluginParameter(juce::AudioPluginInstance& plugin,
                                                         const HostedParameterState& savedParameter)
{
    const auto& parameters = plugin.getParameters();

    if (!savedParameter.parameterId.empty())
    {
        for (auto* parameter : parameters)
        {
            if (parameter == nullptr || !parameter->isAutomatable())
            {
                continue;
            }

            if (GetHostedParameterId(*parameter) == savedParameter.parameterId)
            {
                return parameter;
            }
        }
    }

    if (savedParameter.index >= 0 && savedParameter.index < static_cast<int>(parameters.size()))
    {
        auto* parameter = parameters[static_cast<size_t>(savedParameter.index)];

        if (parameter != nullptr && parameter->isAutomatable())
        {
            return parameter;
        }
    }

    return nullptr;
}

std::string ApplyHostedPluginStateSnapshot(juce::AudioPluginInstance& plugin, const HostedPluginStateSnapshot& snapshot)
{
    if (!snapshot.rawPluginState.isEmpty())
    {
        try
        {
            plugin.setStateInformation(snapshot.rawPluginState.getData(),
                                       static_cast<int>(snapshot.rawPluginState.getSize()));
        }
        catch (const std::exception& ex)
        {
            AppendHostedPluginTrace("ApplyHostedPluginStateSnapshot setStateInformation threw: " +
                                    std::string(ex.what()));
        }
        catch (...)
        {
            AppendHostedPluginTrace("ApplyHostedPluginStateSnapshot setStateInformation threw an unknown exception");
        }
    }

    // Only switch program when the chunk restore did not already select it. Many legacy
    // plugins reload the factory preset inside setCurrentProgram, which would otherwise
    // overwrite the tweaked state just restored by setStateInformation.
    if (snapshot.currentProgram >= 0 && plugin.getNumPrograms() > 1)
    {
        const int programCount = plugin.getNumPrograms();

        if (snapshot.currentProgram < programCount && plugin.getCurrentProgram() != snapshot.currentProgram)
        {
            plugin.setCurrentProgram(snapshot.currentProgram);
        }
    }

    for (const auto& savedParameter : snapshot.parameters)
    {
        auto* parameter = FindHostedPluginParameter(plugin, savedParameter);

        if (parameter == nullptr)
        {
            continue;
        }

        if (std::abs(parameter->getValue() - savedParameter.value) <= 1.0e-6f)
        {
            continue;
        }

        parameter->setValueNotifyingHost(savedParameter.value);
    }

    return SummarizePluginSnapshot(plugin);
}

std::string SummarizePluginSnapshot(juce::AudioPluginInstance& plugin)
{
    std::uint64_t hash = kFNVOffsetBasis;
    std::size_t parameterCount = 0;
    std::ostringstream preview;
    preview << std::fixed << std::setprecision(6);

    const auto& parameters = plugin.getParameters();

    for (auto* parameter : parameters)
    {
        if (parameter == nullptr)
        {
            continue;
        }

        const float value = parameter->getValue();
        std::uint32_t bits = 0;
        static_assert(sizeof(bits) == sizeof(value));
        std::memcpy(&bits, &value, sizeof(bits));
        HashBytes(hash, &bits, sizeof(bits));

        if (parameterCount < 6)
        {
            if (parameterCount > 0)
            {
                preview << ',';
            }

            preview << value;
        }

        ++parameterCount;
    }

    int currentProgram = -1;

    if (plugin.getNumPrograms() > 1)
    {
        currentProgram = plugin.getCurrentProgram();
    }

    HashBytes(hash, &currentProgram, sizeof(currentProgram));

    std::ostringstream summary;
    summary << "program=";

    if (currentProgram >= 0)
    {
        summary << currentProgram;
    }
    else
    {
        summary << "<none>";
    }

    summary << ", paramCount=" << parameterCount << ", paramHash=0x" << std::hex << std::setw(16) << std::setfill('0')
            << hash << std::dec << ", preview=[" << preview.str() << ']';
    return summary.str();
}

class HostedPluginEditorWindow final : public juce::DocumentWindow
{
  public:
    HostedPluginEditorWindow(const juce::String& title, juce::AudioProcessorEditor* editor,
                             std::function<void()> onClose)
        : DocumentWindow(title,
                         juce::Desktop::getInstance().getDefaultLookAndFeel().findColour(
                             juce::ResizableWindow::backgroundColourId),
                         juce::DocumentWindow::closeButton),
          mOnClose(std::move(onClose))
    {
        setUsingNativeTitleBar(true);
        setContentOwned(editor, true);
        const int rawWidth = getWidth() > 0 ? getWidth() : 360;
        const int rawHeight = getHeight() > 0 ? getHeight() : 220;
        const auto displayArea =
            juce::Desktop::getInstance().getDisplays().getPrimaryDisplay()
                ? juce::Desktop::getInstance().getDisplays().getPrimaryDisplay()->userBounds.toNearestInt()
                : juce::Rectangle<int>{0, 0, 1920, 1080};
        const int clampedWidth = std::min(rawWidth, std::max(360, displayArea.getWidth() - 40));
        const int clampedHeight = std::min(rawHeight, std::max(220, displayArea.getHeight() - 40));
        centreWithSize(clampedWidth, clampedHeight);
        setResizable(editor != nullptr && editor->isResizable(), true);
        setVisible(true);
        toFront(true);
    }

    void closeButtonPressed() override
    {
        setVisible(false);

        if (mOnClose)
        {
            mOnClose();
        }
    }

    // The window, and the editor in it, move to the node that takes its plugin over.
    void SetOnClose(std::function<void()> onClose)
    {
        mOnClose = std::move(onClose);
    }

  private:
    std::function<void()> mOnClose;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(HostedPluginEditorWindow)
};
} // namespace

JuceHostedPluginEffect::JuceHostedPluginEffect() = default;

JuceHostedPluginEffect::~JuceHostedPluginEffect()
{
    ClosePluginEditor();
    ReleaseHostedPlugin();
}

void JuceHostedPluginEffect::EnsureFormatsAdded()
{
    auto& formats = *mSharedFormats;
    const juce::ScopedLock lock(formats.lock);

    if (formats.added)
    {
        return;
    }

    juce::addDefaultFormatsToManager(formats.manager);
    formats.added = true;
    AppendHostedPluginTrace("EnsureFormatsAdded registeredFormats=" + DescribeRegisteredFormats(formats.manager));
}

void JuceHostedPluginEffect::Prepare(double sampleRate, int maxBlockSize)
{
    if (!ValidatePrepare(sampleRate, maxBlockSize))
    {
        return;
    }

    mSampleRate = sampleRate;
    mMaxBlockSize = maxBlockSize;
    mPrepared = true;
    // Room for a full block of notes, so filling it never allocates on the audio thread.
    mMidiBuffer.ensureSize(static_cast<size_t>(NotePlayer::kMaxMessages) * 16);
    UpdateWorkBufferForPlugin();
    AppendHostedPluginTrace("Prepare sampleRate=" + std::to_string(sampleRate) + ", blockSize=" +
                            std::to_string(maxBlockSize) + ", pluginLoaded=" + std::string{mPlugin ? "true" : "false"} +
                            ", pendingStateLength=" + std::to_string(mPluginStateBase64.size()));
    PrepareLoadedPlugin();
}

void JuceHostedPluginEffect::Reset()
{
    mMidiBuffer.clear();

    if (mPlugin)
    {
        const AutoCaptureSuppressionScope suppressCapture(mAutoCaptureSuppressionDepth);
        const juce::SpinLock::ScopedTryLockType lock(mPluginProcessLock);

        if (!lock.isLocked())
        {
            return;
        }

        AppendHostedPluginTrace("Reset plugin=" + FromJuceString(mPlugin->getName()));
        mPlugin->reset();
        // Not every instrument stops its voices on reset(), so turn off what was sent.
        mNotePlayer.ReleaseAllNext();
    }
}

void JuceHostedPluginEffect::Process(float** inputs, float** outputs, int numSamples)
{
    // This block's note sources, taken so that no path out of here leaves them behind for a
    // block they do not belong to.
    const auto noteSources = std::exchange(mNoteSources, {});

    if (!inputs || !outputs || numSamples <= 0)
    {
        return;
    }

    // Never block the audio thread: when the message thread is mutating the
    // hosted plugin (editor open/close, prepare, state restore, swap), pass
    // the signal through instead of racing the plugin's process call.
    // Taken before the first look at mPlugin or mWorkBuffer: config reaches
    // this effect without the DSP lock, and a swap frees the old plugin and
    // resizes the work buffer under this lock alone.
    const juce::SpinLock::ScopedTryLockType processLock(mPluginProcessLock);

    if (!processLock.isLocked())
    {
        Passthrough(inputs, outputs, numSamples);
        return;
    }

    if (!mPlugin || !mPrepared || numSamples > mWorkBuffer.getNumSamples())
    {
        Passthrough(inputs, outputs, numSamples);
        return;
    }

    // The work buffer must cover every channel of the plugin's bus layout.
    // Hosts (e.g. JUCE's LV2 wrapper) connect any port beyond the buffer's
    // channel count to nullptr, which multi-bus plugins will read/write.
    if (mWorkBuffer.getNumChannels() <
        std::max(mPlugin->getTotalNumInputChannels(), mPlugin->getTotalNumOutputChannels()))
    {
        Passthrough(inputs, outputs, numSamples);
        return;
    }

    CopyInputToWorkBuffer(inputs, numSamples);
    mMidiBuffer.clear();
    FillMidiFromNotes(noteSources, numSamples);

    // Expose only numSamples frames to the plugin. mWorkBuffer is sized to the
    // maximum block declared at prepareToPlay; when the host delivers a smaller
    // real-time block (e.g. an ASIO buffer below 256) the tail beyond numSamples
    // still holds the previous block's samples. Passing the whole buffer makes
    // the plugin process that stale tail, corrupting its internal state.
    juce::AudioBuffer<float> blockView(mWorkBuffer.getArrayOfWritePointers(), mWorkBuffer.getNumChannels(), numSamples);
    mPlugin->processBlock(blockView, mMidiBuffer);
    mNotePlayer.Commit();

    CopyWorkBufferToOutputs(inputs, outputs, numSamples);
}

void JuceHostedPluginEffect::FillMidiFromNotes(std::span<const NoteBlock* const> sources, int numSamples)
{
    // Built every block, sources or not: with none, anything still sounding is turned off.
    // Until something has been sent it comes to nothing, so a Plugin Host with no note source
    // upstream passes its plugin an empty buffer, as it always has.
    for (const auto& message : mNotePlayer.Build(sources, numSamples))
    {
        const juce::uint8 bytes[3]{message.status, message.data1, message.data2};
        mMidiBuffer.addEvent(bytes, 3, message.sampleOffset);
    }
}

void JuceHostedPluginEffect::SetParam(const std::string& key, double value)
{
    if (key == "mix")
    {
        mMix = Clamp(value, 0.0, 1.0);
    }
    else if (key == "inputGain")
    {
        mInputGainDb = Clamp(value, -24.0, 24.0);
    }
    else if (key == "outputGain")
    {
        mOutputGainDb = Clamp(value, -24.0, 24.0);
    }
}

double JuceHostedPluginEffect::GetParam(const std::string& key) const
{
    if (key == "mix")
    {
        return mMix;
    }

    if (key == "inputGain")
    {
        return mInputGainDb;
    }

    if (key == "outputGain")
    {
        return mOutputGainDb;
    }

    return 0.0;
}

void JuceHostedPluginEffect::SetConfig(const std::string& key, const std::string& value)
{
    if (key == "pluginPath")
    {
        AppendHostedPluginTrace("SetConfig pluginPath=" + value);

        if (!value.empty())
        {
            LoadPluginFromPath(guitarfx::util::PathFromUtf8(value));
        }

        return;
    }

    if (key == "pluginFormat")
    {
        mPluginFormat = value;
        return;
    }

    if (key == "pluginIdentifier")
    {
        mPluginIdentifier = value;
        return;
    }

    if (key == kPluginStateBase64ConfigKey)
    {
        mPluginStateBase64 = value;
        AppendHostedPluginTrace("SetConfig pluginStateBase64 length=" + std::to_string(value.size()) +
                                ", prepared=" + std::string{mPrepared ? "true" : "false"} +
                                ", pluginLoaded=" + std::string{mPlugin ? "true" : "false"});
        ApplyPendingPluginState();
        return;
    }

    if (key == "showPluginEditor" || key == "openPluginEditor")
    {
        if (value == "0" || value == "false")
        {
            ClosePluginEditor();
        }
        else
        {
            OpenPluginEditor();
        }

        return;
    }
}

void JuceHostedPluginEffect::SetRuntimeConfigChangedCallback(RuntimeConfigChangedCallback callback)
{
    mRuntimeConfigChangedCallback = std::move(callback);
}

std::string JuceHostedPluginEffect::GetConfig(const std::string& key) const
{
    if (key == "pluginPath")
    {
        return ToDisplayPath(mPluginPath);
    }

    if (key == "pluginFormat")
    {
        return mPluginFormat;
    }

    if (key == "pluginIdentifier")
    {
        return mPluginIdentifier;
    }

    if (key == "pluginName")
    {
        return FromJuceString(mPluginDescription.name);
    }

    if (key == kPluginStateBase64ConfigKey)
    {
        return CapturePluginStateBase64();
    }

    if (key == "lastError")
    {
        return mLastError;
    }

    if (key == kPluginLastErrorCodeConfigKey || key == "lastErrorCode")
    {
        return mLastErrorCode;
    }

    return {};
}

bool JuceHostedPluginEffect::LoadResource(const std::filesystem::path& path)
{
    AppendHostedPluginTrace("LoadResource path=" + ToDisplayPath(path));
    return LoadPluginFromPath(path);
}

bool JuceHostedPluginEffect::LoadResources(const std::vector<ResourceRef>& refs,
                                           const std::vector<std::filesystem::path>& paths)
{
    for (std::size_t i = 0; i < refs.size(); ++i)
    {
        const auto& ref = refs[i];

        if (ref.resourceType != "plugin" && ref.resourceType != "audio-plugin" && ref.resourceType != "midi-plugin")
        {
            continue;
        }

        if (i < paths.size())
        {
            return LoadPluginFromPath(paths[i]);
        }
    }

    if (!paths.empty())
    {
        return LoadPluginFromPath(paths.front());
    }

    SetError("No plugin file was provided. Use Browse to select a plugin. Supported formats: " +
                 GetSupportedPluginFormatsDescription() + ".",
             "resource-missing");
    return false;
}

int JuceHostedPluginEffect::GetLatencySamples() const
{
    if (mPlugin)
    {
        return mPlugin->getLatencySamples();
    }

    return mAwaitingHandOver ? mHandOverExpected.latencySamples : 0;
}

bool JuceHostedPluginEffect::ExpectHandOver(EffectProcessor& previous)
{
    mHandOverExpected = {};
    mAwaitingHandOver = false;

    auto* predecessor = dynamic_cast<JuceHostedPluginEffect*>(&previous);

    if (predecessor == nullptr || predecessor == this || !predecessor->mPlugin)
    {
        return false;
    }

    mHandOverExpected.active = true;
    mHandOverExpected.path = predecessor->mPluginPath;
    mHandOverExpected.format = predecessor->mPluginFormat;
    mHandOverExpected.identifier = predecessor->mPluginIdentifier;
    mHandOverExpected.description = predecessor->mPluginDescription;
    mHandOverExpected.latencySamples = predecessor->mPlugin->getLatencySamples();
    return true;
}

bool JuceHostedPluginEffect::DeferLoadToHandOver(const std::filesystem::path& resolvedPath)
{
    if (!mHandOverExpected.active)
    {
        return false;
    }

    // A stored identifier picks one plugin out of a shell file holding several; with none,
    // the file alone names it, as a load would take the first plugin in it.
    const bool samePlugin = resolvedPath == mHandOverExpected.path &&
                            (mPluginIdentifier.empty() || mPluginIdentifier == mHandOverExpected.identifier);

    if (!samePlugin)
    {
        // The node now names another plugin, so it loads that one, and its predecessor's
        // instance retires with the old chain.
        mHandOverExpected = {};
        mAwaitingHandOver = false;
        return false;
    }

    mPluginPath = mHandOverExpected.path;
    mPluginFormat = mHandOverExpected.format;
    mPluginIdentifier = mHandOverExpected.identifier;
    mPluginDescription = mHandOverExpected.description;
    mLastError.clear();
    mLastErrorCode.clear();
    mAwaitingHandOver = true;
    AppendHostedPluginTrace("LoadPluginFromPath awaiting hand-over path=" + ToDisplayPath(resolvedPath) +
                            ", identifier=" + mPluginIdentifier);
    return true;
}

void JuceHostedPluginEffect::CompleteHandOver(EffectProcessor* previous)
{
    const bool awaiting = std::exchange(mAwaitingHandOver, false);
    mHandOverExpected = {};

    if (!awaiting)
    {
        return;
    }

    auto* predecessor = dynamic_cast<JuceHostedPluginEffect*>(previous);
    const bool canTake = predecessor != nullptr && predecessor != this && predecessor->mPlugin &&
                         predecessor->mPluginPath == mPluginPath && predecessor->mPluginIdentifier == mPluginIdentifier;

    if (canTake)
    {
        TakeInstanceFrom(*predecessor);
        return;
    }

    // Gone, or no longer holding that plugin: load it as the node would have.
    AppendHostedPluginTrace("CompleteHandOver predecessor unavailable, loading path=" + ToDisplayPath(mPluginPath));
    LoadPluginFromPath(mPluginPath);
}

void JuceHostedPluginEffect::TakeInstanceFrom(JuceHostedPluginEffect& previous)
{
    // The predecessor lets go of the instance first: listeners off it, any capture it had
    // queued cancelled (this node runs one instead), and the instance taken under its process
    // lock, so its Process() is passing through by the time the instance is anywhere else.
    const bool captureWasPending = previous.isUpdatePending() || previous.isTimerRunning() ||
                                   previous.mThrottledCapturePending.exchange(false, std::memory_order_acq_rel);
    previous.cancelPendingUpdate();
    previous.stopTimer();
    previous.DetachHostedPluginParameterListeners();

    if (previous.mHostedPluginListenerAttached && previous.mPlugin)
    {
        previous.mPlugin->removeListener(&previous);
    }

    previous.mHostedPluginListenerAttached = false;
    previous.mActiveGestureDepth.store(0, std::memory_order_release);

    std::unique_ptr<juce::AudioPluginInstance> plugin;
    NotePlayer notes;
    {
        const juce::SpinLock::ScopedLockType lock(previous.mPluginProcessLock);
        plugin = std::move(previous.mPlugin);
        notes = previous.mNotePlayer;
    }

    auto window = std::move(previous.mEditorWindow);

    if (window != nullptr)
    {
        static_cast<HostedPluginEditorWindow&>(*window).SetOnClose(MakeEditorClosedCallback());
    }

    if (sActiveHostedPluginEditorOwner == &previous)
    {
        sActiveHostedPluginEditorOwner = window != nullptr ? this : nullptr;
    }

    // What the instance holds right now, as far as anything here knows. This node was
    // configured with the state captured from it just before the rebuild, so that is
    // usually what it brings, and restoring it again would be a setStateInformation per
    // plugin per edit for nothing. A state that is none of these (an effect preset applied,
    // a scene of its own) is restored.
    const bool stateIsLive = mPluginStateBase64.empty() ||
                             mPluginStateBase64 == previous.mLastCapturedPluginStateBase64 ||
                             mPluginStateBase64 == previous.mAppliedPluginStateBase64;

    if (mPluginStateBase64.empty())
    {
        mPluginStateBase64 = previous.mPluginStateBase64;
    }

    mLastCapturedPluginStateBase64 = previous.mLastCapturedPluginStateBase64;
    const bool samePreparation =
        previous.mPrepared && previous.mSampleRate == mSampleRate && previous.mMaxBlockSize == mMaxBlockSize;
    previous.mAppliedPluginStateBase64.clear();

    {
        const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);
        mPlugin = std::move(plugin);
        mNotePlayer = notes;
        // Sized for the instance's channels before Process() can reach it.
        UpdateWorkBufferForPlugin();
    }
    mEditorWindow = std::move(window);
    AttachHostedPluginListeners();
    mLastError.clear();
    mLastErrorCode.clear();

    AppendHostedPluginTrace("TakeInstanceFrom plugin=" + FromJuceString(mPlugin->getName()) +
                            ", stateIsLive=" + std::string{stateIsLive ? "true" : "false"} +
                            ", samePreparation=" + std::string{samePreparation ? "true" : "false"} +
                            ", editorOpen=" + std::string{mEditorWindow ? "true" : "false"});

    if (stateIsLive)
    {
        mAppliedPluginStateBase64 = mPluginStateBase64;
    }

    if (!samePreparation)
    {
        PrepareLoadedPlugin(); // restores the state too, when it is not the live one
    }
    else if (!stateIsLive)
    {
        ApplyPendingPluginState();
    }

    if (captureWasPending)
    {
        mImmediateCapturePending.store(true, std::memory_order_release);
        triggerAsyncUpdate();
    }
}

std::function<void()> JuceHostedPluginEffect::MakeEditorClosedCallback()
{
    return [this]() {
        if (sActiveHostedPluginEditorOwner == this)
        {
            sActiveHostedPluginEditorOwner = nullptr;
        }

        ScheduleAutoCapture(false);
    };
}

bool JuceHostedPluginEffect::LoadPluginFromPath(const std::filesystem::path& path)
{
    // JUCE plugin scanning and instantiation must run on the message thread
    // (AU and VST3 enforce this on macOS). Hop across when a message loop exists.
    if (auto* messageManager = juce::MessageManager::getInstanceWithoutCreating();
        messageManager != nullptr && !messageManager->isThisTheMessageThread())
    {
        if (const auto loaded = juce::MessageManager::callSync([this, &path] { return LoadPluginFromPath(path); }))
        {
            return *loaded;
        }

        SetError("Plugin loading could not be scheduled on the UI thread. Please try again.", "thread-scheduling");
        return false;
    }

    EnsureFormatsAdded();

    // Heal stored paths that point inside a plugin bundle (e.g. the inner .so
    // of a Linux VST3, or the .dll / manifest.ttl of an LV2 bundle picked
    // through the Windows files-only dialog). Applied on every load, not just
    // on fresh picks, so paths arriving from presets, synced libraries or a
    // hand-edited entry are normalized identically.
    const std::filesystem::path resolvedPath = pluginpath::ResolvePluginBundlePath(path);

    if (DeferLoadToHandOver(resolvedPath))
    {
        return true;
    }

    AppendHostedPluginTrace("LoadPluginFromPath begin path=" + ToDisplayPath(resolvedPath) + ", pendingStateLength=" +
                            std::to_string(mPluginStateBase64.size()) + ", sampleRate=" + std::to_string(mSampleRate) +
                            ", blockSize=" + std::to_string(mMaxBlockSize));

    const juce::File pluginFile(ToJucePath(resolvedPath));

    if (!pluginFile.exists())
    {
        SetError("Plugin file was not found: " + ToDisplayPath(resolvedPath) +
                     ". The plugin may have been moved or uninstalled.",
                 "file-not-found");
        ReleaseHostedPlugin();
        ClearLoadedPluginMetadata();
        return false;
    }

    // A plain folder cannot be scanned at all, so reject it up front rather than
    // letting the scanner fail with a much vaguer message. Every other kind of
    // bad selection reaches the scanner first and is reported below.
    if (pluginFile.isDirectory() && !pluginpath::HasPluginBundleSuffix(resolvedPath))
    {
        SetError(DescribeUnsupportedPluginFile(resolvedPath), "not-a-plugin-target");
        ReleaseHostedPlugin();
        ClearLoadedPluginMetadata();
        return false;
    }

    // Check binary architecture up front so 32-bit plugins on a 64-bit host (or
    // wrong-CPU slices) fail fast with a clear message instead of calling LoadLibrary/dlopen.
    const auto binaryInspection = pluginpath::InspectPluginBinary(resolvedPath);

    if (binaryInspection.compatibility == pluginpath::BinaryCompatibility::WrongBitness32On64 ||
        binaryInspection.compatibility == pluginpath::BinaryCompatibility::WrongBitness64On32 ||
        binaryInspection.compatibility == pluginpath::BinaryCompatibility::WrongArchitecture)
    {
        SetError(pluginpath::DescribeBinaryMismatch(binaryInspection, resolvedPath), "binary-arch-mismatch");
        ReleaseHostedPlugin();
        ClearLoadedPluginMetadata();
        return false;
    }

    // Held from the scan until the plugin is instantiated: the formats are shared by every
    // Plugin Host, and the LV2 one changes as it loads bundles. See SharedPluginFormats.
    std::optional<juce::ScopedLock> formatsLock;
    formatsLock.emplace(mSharedFormats->lock);
    auto& formatManager = mSharedFormats->manager;

    juce::OwnedArray<juce::PluginDescription> descriptions;
    const auto fileOrIdentifier = pluginFile.getFullPathName();
    // With no stored format, the file's own type names it. Scanning with every format instead
    // had JUCE's LV2 host try each .vst3 as an LV2 bundle (it takes "C:" for a URI scheme):
    // time on every load, and lilv printing its errors to stderr.
    const juce::String formatHint = NormalizePluginFormatHint(
        mPluginFormat.empty() ? std::string{pluginpath::PluginFormatId(pluginpath::PluginFormatFromPath(resolvedPath))}
                              : mPluginFormat);
    std::ostringstream scanLog;

    const auto scanWithFormats = [&formatManager, &descriptions, &fileOrIdentifier,
                                  &scanLog](const juce::String& restrictToFormat) {
        scanLog << "scan pass restrictTo='" << FromJuceString(restrictToFormat) << "'\n";

        for (int i = 0; i < formatManager.getNumFormats(); ++i)
        {
            auto* format = formatManager.getFormat(i);

            if (!format)
            {
                scanLog << "  format[" << i << "] <null>\n";
                continue;
            }

            const std::string formatName = FromJuceString(format->getName());

            if (restrictToFormat.isNotEmpty() && !format->getName().equalsIgnoreCase(restrictToFormat))
            {
                scanLog << "  format='" << formatName << "' skippedByRestrict=true\n";
                continue;
            }

            const bool fileMightContain = format->fileMightContainThisPluginType(fileOrIdentifier);
            const bool attempted = fileMightContain || restrictToFormat.isNotEmpty();
            const int before = descriptions.size();

            if (attempted)
            {
                try
                {
                    format->findAllTypesForFile(descriptions, fileOrIdentifier);
                }
                catch (const std::exception& ex)
                {
                    scanLog << "  format='" << formatName << "' threw: " << ex.what() << "\n";
                }
                catch (...)
                {
                    scanLog << "  format='" << formatName << "' threw an unknown exception\n";
                }
            }

            const int added = descriptions.size() - before;
            scanLog << "  format='" << formatName << "', fileMightContain=" << (fileMightContain ? "true" : "false")
                    << ", attempted=" << (attempted ? "true" : "false") << ", addedDescriptions=" << added << "\n";
        }
    };

    // Where a load spends its time, for the trace at the end: the phases differ by orders of
    // magnitude between plugins, and a slow load is otherwise a single opaque number.
    const auto now = [] { return juce::Time::getMillisecondCounterHiRes(); };
    const double scanStart = now();

    // A VST3 or legacy plugin scanned before is not scanned again (HostedPluginDescriptionCache).
    // An Audio Unit is named by an identifier rather than a file, and an LV2 bundle's
    // descriptions come from its manifest, which is cheap to read anyway.
    const bool cacheable = formatHint.equalsIgnoreCase("VST3") || formatHint.equalsIgnoreCase("VST");

    if (cacheable)
    {
        for (const auto& cached : mSharedFormats->descriptions.Find(resolvedPath))
        {
            descriptions.add(new juce::PluginDescription(cached));
        }
    }

    const bool fromCache = !descriptions.isEmpty();

    if (!fromCache)
    {
        scanWithFormats(formatHint);

        // A stale or mismatched format hint must not block loading; rescan with every format.
        if (descriptions.isEmpty() && formatHint.isNotEmpty())
        {
            scanWithFormats({});
        }

        if (cacheable && !descriptions.isEmpty())
        {
            const auto& foundFormat = descriptions.getFirst()->pluginFormatName;

            if (foundFormat.equalsIgnoreCase("VST3") || foundFormat.equalsIgnoreCase("VST"))
            {
                mSharedFormats->descriptions.Store(resolvedPath, descriptions);
            }
        }
    }

    if (descriptions.isEmpty())
    {
        std::string message = DescribeUnsupportedPluginFile(resolvedPath);

        if (message.empty())
        {
            message = pluginpath::DescribeBinaryMismatch(binaryInspection, resolvedPath);
        }

        if (message.empty())
        {
            message = "No loadable plugin was found at: " + ToDisplayPath(resolvedPath) +
                      ". Check that it is built for this platform and CPU architecture. Supported formats: " +
                      GetSupportedPluginFormatsDescription() + ".";
#if JUCE_MAC
            // A Library Validation rejection surfaces here as an empty scan, not
            // as a load error, so name the possibility (issue #54).
            message += " macOS may also have blocked it because it is signed by a different developer"
                       " (Library Validation); the system log will show 'Library Validation failed' if so.";
#endif
        }

        AppendHostedPluginTrace("LoadPluginFromPath scan failed path=" + ToDisplayPath(resolvedPath) +
                                ", formatHint='" + FromJuceString(formatHint) +
                                "', registeredFormats=" + DescribeRegisteredFormats(formatManager) +
                                ", bundlePayload=" + DescribeBundlePayloadForLog(resolvedPath) + "\n" + scanLog.str());
        SetError(message, "scan-no-descriptions");
        ReleaseHostedPlugin();
        ClearLoadedPluginMetadata();
        return false;
    }

    for (int i = 0; i < descriptions.size(); ++i)
    {
        auto* description = descriptions[i];

        if (!description)
        {
            continue;
        }

        AppendHostedPluginTrace("LoadPluginFromPath candidate[" + std::to_string(i) + "] " +
                                DescribePluginDescriptionForLog(*description));
    }

    juce::PluginDescription* selected = descriptions.getFirst();

    if (!mPluginIdentifier.empty())
    {
        for (auto* description : descriptions)
        {
            if (description && (description->createIdentifierString() == juce::String(mPluginIdentifier) ||
                                description->fileOrIdentifier == juce::String(mPluginIdentifier)))
            {
                selected = description;
                break;
            }
        }
    }

    if (!selected)
    {
        SetError("Plugin scan returned no selectable plugin descriptions", "scan-no-selection");
        ReleaseHostedPlugin();
        ClearLoadedPluginMetadata();
        return false;
    }

    if (IsBlockedSelfHostedPluginCandidate(*selected, resolvedPath))
    {
        SetError("Soundshed Guitar cannot be loaded inside the hosted plugin slot."
                 " Please choose a different plugin.",
                 "plugin-blocked-self");
        ReleaseHostedPlugin();
        ClearLoadedPluginMetadata();
        return false;
    }

    juce::String error;
    // Loading is already on the JUCE message thread. Keep creation synchronous:
    // createPluginInstanceAsync requires a nested dispatch loop here, which caused
    // valid AU/VST3 initializations to hit an artificial timeout.
    const double instantiateStart = now();
    std::unique_ptr<juce::AudioPluginInstance> instance;

    try
    {
        instance = formatManager.createPluginInstance(*selected, mSampleRate, mMaxBlockSize, error);
    }
    catch (const std::exception& ex)
    {
        error = juce::String::fromUTF8(ex.what());
    }
    catch (...)
    {
        error = "Plugin constructor threw an unknown exception";
    }

    // A remembered description the plugin can no longer be made from (replaced by a build the
    // fingerprint missed, say) is dropped, and the load starts again with a scan.
    if (!instance && fromCache)
    {
        AppendHostedPluginTrace("LoadPluginFromPath cached description failed, rescanning path=" +
                                ToDisplayPath(resolvedPath) + ", juceError='" + FromJuceString(error) + "'");
        mSharedFormats->descriptions.Forget(resolvedPath);
        formatsLock.reset();
        return LoadPluginFromPath(path);
    }

    formatsLock.reset();
    const double instantiateEnd = now();

    if (!instance)
    {
        const std::string pluginName =
            FromJuceString(selected->name.isNotEmpty() ? selected->name : pluginFile.getFileNameWithoutExtension());
        std::string message = "Failed to open plugin '" + pluginName + "'";
        std::string errorCode = "instantiate-failed";

        if (error.isNotEmpty())
        {
            message += ": " + FromJuceString(error);
        }
        else
        {
            message += ". The plugin may be incompatible with this host or built for a different architecture.";
        }

        AppendHostedPluginTrace(
            "LoadPluginFromPath instantiate failed selected=" + DescribePluginDescriptionForLog(*selected) +
            ", sampleRate=" + std::to_string(mSampleRate) + ", blockSize=" + std::to_string(mMaxBlockSize) +
            ", juceError='" + FromJuceString(error) + "'");
        SetError(message, errorCode);
        ReleaseHostedPlugin();
        ClearLoadedPluginMetadata();
        return false;
    }

    if (!ConfigurePluginBuses(*instance))
    {
        AppendHostedPluginTrace("LoadPluginFromPath bus layout unsupported for plugin='" +
                                FromJuceString(instance->getName()) +
                                "' inputBusCount=" + std::to_string(instance->getBusCount(true)) +
                                ", outputBusCount=" + std::to_string(instance->getBusCount(false)));
        SetError("Plugin '" + FromJuceString(instance->getName()) +
                     "' does not support a mono or stereo layout, so it cannot be used in the signal chain.",
                 "bus-layout-unsupported");
        instance->releaseResources();
        ReleaseHostedPlugin();
        ClearLoadedPluginMetadata();
        return false;
    }

    mPluginDescription = *selected;
    mPluginPath = resolvedPath;
    mPluginFormat = FromJuceString(selected->pluginFormatName);
    mPluginIdentifier = FromJuceString(selected->createIdentifierString());
    ClosePluginEditor();
    ReleaseHostedPlugin();
    {
        const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);
        mPlugin = std::move(instance);
        // A new instance has nothing sounding; a note still held upstream starts on it.
        mNotePlayer.Forget();
    }
    AttachHostedPluginListeners();
    mLastError.clear();
    mLastErrorCode.clear();

    if (mRuntimeConfigChangedCallback)
    {
        const std::string pluginName = FromJuceString(mPluginDescription.name);
        const std::string pluginManufacturer = FromJuceString(mPluginDescription.manufacturerName);
        const std::string pluginStableId = BuildPluginStableId(mPluginDescription, mPluginPath);

        mRuntimeConfigChangedCallback(kPluginFormatConfigKey, mPluginFormat);
        mRuntimeConfigChangedCallback(kPluginIdentifierConfigKey, mPluginIdentifier);

        if (!pluginName.empty())
        {
            mRuntimeConfigChangedCallback(kPluginNameConfigKey, pluginName);
        }

        if (!pluginManufacturer.empty())
        {
            mRuntimeConfigChangedCallback(kPluginManufacturerConfigKey, pluginManufacturer);
        }

        if (!pluginStableId.empty())
        {
            mRuntimeConfigChangedCallback(kPluginStableIdConfigKey, pluginStableId);
        }
    }

    AppendHostedPluginTrace("LoadPluginFromPath instantiated name=" + FromJuceString(mPluginDescription.name) +
                            ", format=" + mPluginFormat + ", identifier=" + mPluginIdentifier);

    if (!mPluginStateBase64.empty())
    {
        AppendHostedPluginTrace("LoadPluginFromPath applying pending state length=" +
                                std::to_string(mPluginStateBase64.size()));
        ApplyPluginStateBase64(mPluginStateBase64);
    }

    const double stateEnd = now();
    PrepareLoadedPlugin();
    const double prepareEnd = now();

    const auto ms = [](double from, double to) {
        return std::to_string(static_cast<long long>(std::lround(to - from)));
    };
    AppendHostedPluginTrace("LoadPluginFromPath timings ms plugin=" + FromJuceString(mPluginDescription.name) +
                            ", scan=" + ms(scanStart, instantiateStart) + (fromCache ? " (cached)" : "") +
                            ", instantiate=" + ms(instantiateStart, instantiateEnd) +
                            ", busesAndState=" + ms(instantiateEnd, stateEnd) +
                            ", prepare=" + ms(stateEnd, prepareEnd) + ", total=" + ms(scanStart, prepareEnd));
    return true;
}

bool JuceHostedPluginEffect::ConfigurePluginBuses(juce::AudioPluginInstance& plugin) const
{
    const juce::AudioChannelSet stereo = juce::AudioChannelSet::stereo();
    const juce::AudioChannelSet mono = juce::AudioChannelSet::mono();

    const bool hasMainInput = plugin.getBusCount(true) > 0;
    const bool hasMainOutput = plugin.getBusCount(false) > 0;

    if (!hasMainOutput)
    {
        return false;
    }

    const juce::AudioProcessor::BusesLayout stereoLayout{hasMainInput ? juce::Array<juce::AudioChannelSet>{stereo}
                                                                      : juce::Array<juce::AudioChannelSet>{},
                                                         juce::Array<juce::AudioChannelSet>{stereo}};

    if (plugin.checkBusesLayoutSupported(stereoLayout) && plugin.setBusesLayout(stereoLayout))
    {
        return true;
    }

    const juce::AudioProcessor::BusesLayout monoLayout{hasMainInput ? juce::Array<juce::AudioChannelSet>{mono}
                                                                    : juce::Array<juce::AudioChannelSet>{},
                                                       juce::Array<juce::AudioChannelSet>{mono}};

    if (plugin.checkBusesLayoutSupported(monoLayout) && plugin.setBusesLayout(monoLayout))
    {
        return true;
    }

    // Multi-bus plugins: enable ALL buses at their declared default channel
    // sets. Leaving optional buses disabled is unsafe for LV2 plugins whose
    // ports are merely "connectionOptional" but whose DSP does not actually
    // tolerate nullptr connections (e.g. KV Element FX with 17 stereo
    // groups): JUCE connects ports of disabled buses to nullptr.
    {
        juce::AudioProcessor::BusesLayout fullLayout;
        bool valid = true;

        for (int i = 0; i < plugin.getBusCount(true) && valid; ++i)
        {
            if (auto* bus = plugin.getBus(true, i))
            {
                fullLayout.inputBuses.add(bus->getDefaultLayout());
            }
            else
            {
                valid = false;
            }
        }

        for (int i = 0; i < plugin.getBusCount(false) && valid; ++i)
        {
            if (auto* bus = plugin.getBus(false, i))
            {
                fullLayout.outputBuses.add(bus->getDefaultLayout());
            }
            else
            {
                valid = false;
            }
        }

        if (valid && fullLayout.outputBuses.size() > 0)
        {
            // Prefer a stereo main bus alongside the fully enabled aux buses.
            auto mainStereo = fullLayout;

            if (mainStereo.inputBuses.size() > 0)
            {
                mainStereo.inputBuses.getReference(0) = stereo;
            }

            mainStereo.outputBuses.getReference(0) = stereo;

            if (plugin.checkBusesLayoutSupported(mainStereo) && plugin.setBusesLayout(mainStereo))
            {
                return true;
            }

            if (plugin.checkBusesLayoutSupported(fullLayout) && plugin.setBusesLayout(fullLayout))
            {
                return true;
            }
        }
    }

    // Fall back to the plugin's existing layout untouched, as long as it has
    // a usable main output. The work buffer is sized to the full channel
    // count, so extra buses are fed silence and ignored on output.
    const auto current = plugin.getBusesLayout();
    return current.outputBuses.size() > 0 && current.outputBuses.getReference(0).size() > 0;
}

void JuceHostedPluginEffect::PrepareLoadedPlugin()
{
    if (!mPlugin || !mPrepared)
    {
        return;
    }

    AppendHostedPluginTrace("PrepareLoadedPlugin plugin=" + FromJuceString(mPlugin->getName()) + ", sampleRate=" +
                            std::to_string(mSampleRate) + ", blockSize=" + std::to_string(mMaxBlockSize) +
                            ", pendingStateLength=" + std::to_string(mPluginStateBase64.size()));
    {
        // JUCE's LV2 host destroys and recreates the plugin view/instance
        // internals inside prepareToPlay; keep the audio thread out. Plugins also
        // notify the host from inside prepareToPlay, so capture has to stay out too —
        // see AutoCaptureSuppressionScope. The state they report there is the one they
        // already had, which is restored below if it has not reached this instance.
        const AutoCaptureSuppressionScope suppressCapture(mAutoCaptureSuppressionDepth);
        const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);
        mPlugin->setRateAndBufferSizeDetails(mSampleRate, mMaxBlockSize);
        mPlugin->prepareToPlay(mSampleRate, mMaxBlockSize);
        // A host must resume the plugins it prepares. Without this, a plugin
        // that gates its processing on isSuspended() loads without error but
        // silently passes audio through unprocessed.
        mPlugin->suspendProcessing(false);
        UpdateWorkBufferForPlugin();
        // prepareToPlay usually stops an instrument's voices, but it need not.
        mNotePlayer.ReleaseAllNext();
    }

    // A load restores the state before preparing, the order hosts use, and prepareToPlay
    // keeps it: JUCE's VST3 host only sets up processing, and its LV2 host saves and
    // restores the state around rebuilding the instance. Restoring it again here was a
    // second setStateInformation on every load, ~200 ms for some plugins. So only state
    // this instance has not been given yet is applied: the first prepare of a node whose
    // state arrived while it was unprepared, or one set since.
    if (!mPluginStateBase64.empty() && mPluginStateBase64 == mAppliedPluginStateBase64)
    {
        AppendHostedPluginTrace(
            "PrepareLoadedPlugin state already applied plugin=" + FromJuceString(mPlugin->getName()) +
            ", stateLength=" + std::to_string(mPluginStateBase64.size()));
        return;
    }

    ApplyPendingPluginState();
}

void JuceHostedPluginEffect::UpdateWorkBufferForPlugin()
{
    if (mMaxBlockSize <= 0)
    {
        return;
    }

    // Allocate one channel per plugin channel (like AudioProcessorGraph does
    // for its nodes). Multi-bus plugins (e.g. KV Element with 17 stereo
    // groups) crash if ports beyond the buffer channel count are left
    // connected to nullptr.
    const int pluginChannels =
        mPlugin ? std::max(mPlugin->getTotalNumInputChannels(), mPlugin->getTotalNumOutputChannels()) : 0;
    const int channels = std::max(2, pluginChannels);

    if (mWorkBuffer.getNumChannels() != channels || mWorkBuffer.getNumSamples() < mMaxBlockSize)
    {
        mWorkBuffer.setSize(channels, mMaxBlockSize, false, true, true);
    }
}

void JuceHostedPluginEffect::CopyInputToWorkBuffer(float** inputs, int numSamples)
{
    const float inputGain = DbToLinear(mInputGainDb);
    const int totalChannels = mWorkBuffer.getNumChannels();
    // An instrument has no audio input; what it finds in the buffer is its output, which a
    // plugin that mixes its voices in would otherwise add to the guitar.
    const int pluginInputs = mPlugin ? mPlugin->getTotalNumInputChannels() : 0;
    const bool takesAudio = pluginInputs > 0;

    // A plugin that only loaded with a mono layout hears channel 0 alone, so give it both
    // sides summed rather than drop the right one. Identical sides sum to exactly the left.
    if (pluginInputs == 1 && inputs[0] != nullptr && inputs[1] != nullptr)
    {
        auto* dest = mWorkBuffer.getWritePointer(0);
        const float halfGain = 0.5f * inputGain;

        for (int i = 0; i < numSamples; ++i)
        {
            dest[i] = (inputs[0][i] + inputs[1][i]) * halfGain;
        }

        for (int ch = 1; ch < totalChannels; ++ch)
        {
            mWorkBuffer.clear(ch, 0, numSamples);
        }

        return;
    }

    for (int ch = 0; ch < totalChannels; ++ch)
    {
        auto* dest = mWorkBuffer.getWritePointer(ch);
        const float* source = (takesAudio && ch < 2) ? inputs[ch] : nullptr;

        if (source)
        {
            for (int i = 0; i < numSamples; ++i)
            {
                dest[i] = source[i] * inputGain;
            }
        }
        else
        {
            std::fill(dest, dest + numSamples, 0.0f);
        }
    }
}

void JuceHostedPluginEffect::CopyWorkBufferToOutputs(float** inputs, float** outputs, int numSamples)
{
    const float outputGain = DbToLinear(mOutputGainDb);
    // A plugin with a mono output writes channel 0 only; whatever is left in channel 1 is
    // the input, not its output. Both sides take channel 0.
    const bool monoOutput = mPlugin != nullptr && mPlugin->getTotalNumOutputChannels() == 1;

    for (int ch = 0; ch < 2; ++ch)
    {
        if (!outputs[ch])
        {
            continue;
        }

        const float* dry = inputs[ch];
        const int wetChannel = monoOutput ? 0 : std::min(ch, mWorkBuffer.getNumChannels() - 1);
        const float* wet = mWorkBuffer.getReadPointer(wetChannel);

        for (int i = 0; i < numSamples; ++i)
        {
            const float drySample = dry ? dry[i] : 0.0f;
            float wetSample = wet[i];
            std::uint32_t bits = 0;
            std::memcpy(&bits, &wetSample, sizeof(bits));

            // Guard against NaN/Inf from misbehaving third-party plugins (bit-level so it
            // stays live under /fp:fast and -ffast-math).
            if ((bits & 0x7F800000u) == 0x7F800000u)
            {
                wetSample = 0.0f;
            }

            outputs[ch][i] = static_cast<float>((drySample * (1.0 - mMix)) + (wetSample * outputGain * mMix));
        }
    }
}

void JuceHostedPluginEffect::Passthrough(float** inputs, float** outputs, int numSamples) const
{
    for (int ch = 0; ch < 2; ++ch)
    {
        if (!outputs[ch])
        {
            continue;
        }

        const float* source = inputs[ch];

        if (source)
        {
            std::copy(source, source + numSamples, outputs[ch]);
        }
        else
        {
            std::fill(outputs[ch], outputs[ch] + numSamples, 0.0f);
        }
    }
}

void JuceHostedPluginEffect::ApplyPluginStateBase64(const std::string& value)
{
    if (!mPlugin || value.empty())
    {
        return;
    }

    AppendHostedPluginTrace("ApplyPluginStateBase64 begin plugin=" + FromJuceString(mPlugin->getName()) +
                            ", encodedLength=" + std::to_string(value.size()) + ", encodedHash=" +
                            HashStringForLog(value) + ", preApply=" + SummarizePluginSnapshot(*mPlugin));

    HostedPluginStateSnapshot snapshot;

    if (!DecodeHostedPluginStateBase64(value, snapshot))
    {
        SetError("Invalid hosted plugin state encoding");
        return;
    }

    AppendHostedPluginTrace("ApplyPluginStateBase64 decodedBytes=" + std::to_string(snapshot.rawPluginState.getSize()) +
                            ", currentProgram=" + std::to_string(snapshot.currentProgram) +
                            ", parameterCount=" + std::to_string(snapshot.parameters.size()));

    const auto applyState = [this, snapshot]() -> std::string {
        if (!mPlugin)
        {
            return "plugin missing";
        }

        ++mAutoCaptureSuppressionDepth;
        const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);
        return ApplyHostedPluginStateSnapshot(*mPlugin, snapshot);
    };

    std::string applySummary;

    if (juce::MessageManager::getInstance()->isThisTheMessageThread())
    {
        applySummary = applyState();
        --mAutoCaptureSuppressionDepth;
    }
    else if (auto result = juce::MessageManager::callSync(applyState))
    {
        applySummary = *result;
        --mAutoCaptureSuppressionDepth;
    }
    else
    {
        mAutoCaptureSuppressionDepth.store(0, std::memory_order_release);
        SetError("Failed to restore hosted plugin state on the message thread");
        return;
    }

    AppendHostedPluginTrace("ApplyPluginStateBase64 complete plugin=" + FromJuceString(mPlugin->getName()) +
                            ", postApply=" + applySummary);
    mLastError.clear();
    mAppliedPluginStateBase64 = value;
}

void JuceHostedPluginEffect::ApplyPendingPluginState()
{
    if (mPlugin && mPrepared && !mPluginStateBase64.empty())
    {
        AppendHostedPluginTrace("ApplyPendingPluginState applying plugin=" + FromJuceString(mPlugin->getName()) +
                                ", stateLength=" + std::to_string(mPluginStateBase64.size()));
        ApplyPluginStateBase64(mPluginStateBase64);
    }
    else
    {
        AppendHostedPluginTrace(
            "ApplyPendingPluginState skipped pluginLoaded=" + std::string{mPlugin ? "true" : "false"} + ", prepared=" +
            std::string{mPrepared ? "true" : "false"} + ", stateLength=" + std::to_string(mPluginStateBase64.size()));
    }
}

std::string JuceHostedPluginEffect::CapturePluginStateBase64() const
{
    if (!mPlugin)
    {
        return mPluginStateBase64;
    }

    const auto captureState = [this]() -> std::string {
        if (!mPlugin)
        {
            return mPluginStateBase64;
        }

        // Deliberately without mPluginProcessLock. Holding it here would pass the audio
        // through unprocessed (Process() only try-locks) for as long as the plugin takes
        // to serialise, on every capture: each parameter change, chain edit and host
        // save. Every host asks for state while processBlock() runs, and plugins are
        // written to cope with that. mPlugin itself is only swapped on this thread.
        const auto snapshot = CaptureHostedPluginStateSnapshot(*mPlugin);
        auto encoded = EncodeHostedPluginStateBase64(snapshot);
        mLastCapturedPluginStateBase64 = encoded;
        return encoded;
    };

    if (juce::MessageManager::getInstance()->isThisTheMessageThread())
    {
        return captureState();
    }

    if (auto captured = juce::MessageManager::callSync(captureState))
    {
        return *captured;
    }

    // The message thread could not run the capture (shutting down, or the caller is
    // holding something it needs). Returning "" here would let an empty value travel
    // out as if the plugin genuinely had no state; hand back the last known-good
    // value so the caller persists that instead.
    return mPluginStateBase64;
}

void JuceHostedPluginEffect::AttachHostedPluginListeners()
{
    if (!mPlugin || mHostedPluginListenerAttached)
    {
        return;
    }

    mPlugin->addListener(this);
    AttachHostedPluginParameterListeners();
    mHostedPluginListenerAttached = true;
}

void JuceHostedPluginEffect::AttachHostedPluginParameterListeners()
{
    DetachHostedPluginParameterListeners();

    if (!mPlugin)
    {
        return;
    }

    const auto& parameters = mPlugin->getParameters();
    mHostedParametersWithListeners.reserve(parameters.size());

    for (auto* parameter : parameters)
    {
        // Read-only parameters (meters, gain reduction, a tuner's note) are outputs: they move
        // every block while audio plays and never hold anything a state capture should keep. A
        // VST3 marks them by leaving out kCanAutomate. Listening to them made a capture, a
        // re-serialised preset and a host dirty notice for every block of playback. A change
        // the plugin's own editor makes to a non-automatable setting is still caught when the
        // editor closes and when the preset is saved.
        if (parameter == nullptr || !parameter->isAutomatable())
        {
            continue;
        }

        parameter->addListener(this);
        mHostedParametersWithListeners.push_back(parameter);
    }
}

bool JuceHostedPluginEffect::IsAutomatableHostedParameter(int parameterIndex) const
{
    if (!mPlugin)
    {
        return false;
    }

    const auto& parameters = mPlugin->getParameters();
    auto* parameter =
        juce::isPositiveAndBelow(parameterIndex, parameters.size()) ? parameters[parameterIndex] : nullptr;
    return parameter != nullptr && parameter->isAutomatable();
}

void JuceHostedPluginEffect::DetachHostedPluginParameterListeners()
{
    for (auto* parameter : mHostedParametersWithListeners)
    {
        if (parameter != nullptr)
        {
            parameter->removeListener(this);
        }
    }

    mHostedParametersWithListeners.clear();
}

void JuceHostedPluginEffect::ReleaseHostedPlugin()
{
    ClosePluginEditor();
    cancelPendingUpdate();
    stopTimer();
    mForceAutoCaptureNotification.store(false, std::memory_order_release);
    mImmediateCapturePending.store(false, std::memory_order_release);
    mThrottledCapturePending.store(false, std::memory_order_release);
    mAutoCaptureSuppressionDepth.store(0, std::memory_order_release);
    // A plugin torn down mid-drag never delivers its gesture-end notification.
    mActiveGestureDepth.store(0, std::memory_order_release);

    DetachHostedPluginParameterListeners();

    if (mHostedPluginListenerAttached && mPlugin)
    {
        mPlugin->removeListener(this);
    }

    mHostedPluginListenerAttached = false;

    if (mPlugin)
    {
        const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);
        mPlugin->releaseResources();
        mPlugin.reset();
    }

    // Whatever the next instance holds, it has not been given this state yet.
    mAppliedPluginStateBase64.clear();
    mLastCapturedPluginStateBase64.clear();
}

#if defined(GUITARFX_ENABLE_PLUGIN_HOST_TEST_API)
void JuceHostedPluginEffect::InstallHostedPluginForTesting(std::unique_ptr<juce::AudioPluginInstance> plugin,
                                                           const std::filesystem::path& path)
{
    ClosePluginEditor();
    ReleaseHostedPlugin();
    mPluginPath = path;
    {
        const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);
        mPlugin = std::move(plugin);
        mNotePlayer.Forget();
    }
    AttachHostedPluginListeners();
}
#endif

void JuceHostedPluginEffect::ClearLoadedPluginMetadata()
{
    mPluginDescription = {};
    mPluginPath.clear();
    mPluginFormat.clear();
    mPluginIdentifier.clear();
}

void JuceHostedPluginEffect::ScheduleAutoCapture(bool forceNotify)
{
    if (!mPlugin)
    {
        return;
    }

    if (forceNotify)
    {
        mForceAutoCaptureNotification.store(true, std::memory_order_release);
    }

    if (juce::MessageManager::getInstance()->isThisTheMessageThread())
    {
        CaptureAndPublishPluginState(mForceAutoCaptureNotification.exchange(false, std::memory_order_acq_rel));
        return;
    }

    mImmediateCapturePending.store(true, std::memory_order_release);
    triggerAsyncUpdate();
}

void JuceHostedPluginEffect::ScheduleThrottledAutoCapture()
{
    // Any thread, the audio thread included: two atomic stores and an AsyncUpdater post, which
    // is a flag plus a message the first time only.
    if (!mPlugin)
    {
        return;
    }

    // On the message thread with no capture for a while (a single change from the plugin's own
    // editor or a preset browser), there is nothing to coalesce: capture now.
    if (juce::MessageManager::getInstance()->isThisTheMessageThread() && !isTimerRunning() &&
        juce::Time::getMillisecondCounterHiRes() - mLastCaptureMs >= kThrottledCaptureIntervalMs)
    {
        CaptureAndPublishPluginState(mForceAutoCaptureNotification.exchange(false, std::memory_order_acq_rel));
        return;
    }

    mThrottledCapturePending.store(true, std::memory_order_release);
    triggerAsyncUpdate();
}

void JuceHostedPluginEffect::CaptureAndPublishPluginState(bool forceNotify)
{
    if (!mPlugin)
    {
        return;
    }

    // Whatever this one covers, a throttled capture waiting behind it has nothing left to do.
    stopTimer();
    mThrottledCapturePending.store(false, std::memory_order_release);
    mLastCaptureMs = juce::Time::getMillisecondCounterHiRes();
    PublishCapturedPluginState(CapturePluginStateBase64(), forceNotify);
}

void JuceHostedPluginEffect::PublishCapturedPluginState(const std::string& capturedState, bool forceNotify)
{
    // An empty capture is never authoritative. It means the encode found nothing worth
    // storing (empty chunk, single program, no automatable parameters) or the capture
    // could not run at all — not that the user cleared the plugin. Publishing it would
    // propagate an empty value that the controller turns into an erase of
    // node.config["pluginStateBase64"], destroying state that is still perfectly valid.
    if (capturedState.empty() && !mPluginStateBase64.empty())
    {
        AppendHostedPluginTrace("PublishCapturedPluginState ignoring empty capture, retaining length=" +
                                std::to_string(mPluginStateBase64.size()));
        return;
    }

    const bool changed = capturedState != mPluginStateBase64;

    if (!changed && !forceNotify)
    {
        return;
    }

    mPluginStateBase64 = capturedState;

    if (mRuntimeConfigChangedCallback)
    {
        mRuntimeConfigChangedCallback(kPluginStateBase64ConfigKey, mPluginStateBase64);
    }
}

void JuceHostedPluginEffect::EnsurePluginStateBaseline()
{
    if (!mPlugin || !mPluginStateBase64.empty())
    {
        return;
    }

    mPluginStateBase64 = CapturePluginStateBase64();
}

void JuceHostedPluginEffect::OpenPluginEditor()
{
    if (!mPlugin)
    {
        SetError("Cannot open hosted plugin UI before a plugin is loaded");
        return;
    }

    auto open = [this]() {
        try
        {
            if (!mPlugin)
            {
                return;
            }

            if (sActiveHostedPluginEditorOwner != nullptr && sActiveHostedPluginEditorOwner != this)
            {
                sActiveHostedPluginEditorOwner->ClosePluginEditor();
            }

            if (mEditorWindow)
            {
                EnsurePluginStateBaseline();
                mEditorWindow->setVisible(true);
                mEditorWindow->toFront(true);
                sActiveHostedPluginEditorOwner = this;
                return;
            }

            // Taken before the process lock, so the plugin is not asked for its state
            // while its editor is being built.
            EnsurePluginStateBaseline();

            // Plugin editor/view creation can touch state shared with the audio
            // thread (LV2 view creation in particular); suspend processing
            // (passthrough) for the duration. Auto-capture is suppressed alongside it:
            // a plugin that notifies while its editor is being built would otherwise
            // re-enter the capture path, which takes this same non-recursive lock.
            const AutoCaptureSuppressionScope suppressCapture(mAutoCaptureSuppressionDepth);
            const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);

#if JUCE_WINDOWS && defined(GUITARFX_HOST_LEGACY_PLUGINS) && GUITARFX_HOST_LEGACY_PLUGINS
            // Legacy (.dll) plugins that do not implement supportsViewDpiScaling render at
            // 1:1 physical pixels inside a Per-Monitor-DPI-Aware window (half size on 200%
            // displays). Creating their editor and top-level HWND under
            // ScopedDPIAwarenessDisabler lets Windows DWM scale the window cleanly.
            std::unique_ptr<juce::ScopedDPIAwarenessDisabler> dpiDisabler;

            if (mPlugin->hasEditor())
            {
                if (auto* vstClient = mPlugin->getVSTClient())
                {
                    constexpr juce::int32 kEffCanDo = 51;
                    char query[] = "supportsViewDpiScaling";
                    const bool supportsDpiScaling = vstClient->dispatcher(kEffCanDo, 0, 0, query, 0.0f) > 0;

                    if (!supportsDpiScaling)
                    {
                        dpiDisabler = std::make_unique<juce::ScopedDPIAwarenessDisabler>();
                    }
                }
            }

#endif

            auto* editor =
                mPlugin->hasEditor()
                    ? mPlugin->createEditorAndMakeActive()
                    : static_cast<juce::AudioProcessorEditor*>(new juce::GenericAudioProcessorEditor(*mPlugin));

            if (!editor)
            {
                SetError("Hosted plugin did not provide an editor");
                return;
            }

            const auto title = mPluginDescription.name.isNotEmpty() ? mPluginDescription.name : mPlugin->getName();
            mEditorWindow = std::make_unique<HostedPluginEditorWindow>(title, editor, MakeEditorClosedCallback());
            sActiveHostedPluginEditorOwner = this;
        }
        catch (const std::exception& ex)
        {
            SetError("Hosted plugin editor creation threw: " + std::string(ex.what()));
            mEditorWindow.reset();
        }
        catch (...)
        {
            SetError("Hosted plugin editor creation threw an unknown exception");
            mEditorWindow.reset();
        }
    };

    if (juce::MessageManager::getInstance()->isThisTheMessageThread())
    {
        open();
    }
    else
    {
        if (!juce::MessageManager::callAsync(std::move(open)))
        {
            SetError("Failed to schedule hosted plugin editor open on the message thread");
        }
    }
}

bool JuceHostedPluginEffect::ClosePluginEditor()
{
    if (!mEditorWindow)
    {
        if (sActiveHostedPluginEditorOwner == this)
        {
            sActiveHostedPluginEditorOwner = nullptr;
        }

        return true;
    }

    // Editor teardown routinely makes plugins notify the host; capture must stay out
    // while the process lock is held — see AutoCaptureSuppressionScope. The editor's
    // own close callback captures once the window is gone, which is the point at which
    // the state is settled anyway.
    if (juce::MessageManager::getInstance()->isThisTheMessageThread())
    {
        const AutoCaptureSuppressionScope suppressCapture(mAutoCaptureSuppressionDepth);
        const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);
        mEditorWindow.reset();

        if (sActiveHostedPluginEditorOwner == this)
        {
            sActiveHostedPluginEditorOwner = nullptr;
        }

        return true;
    }

    if (auto closed = juce::MessageManager::callSync([this]() {
            const AutoCaptureSuppressionScope suppressCapture(mAutoCaptureSuppressionDepth);
            const juce::SpinLock::ScopedLockType lock(mPluginProcessLock);
            mEditorWindow.reset();

            if (sActiveHostedPluginEditorOwner == this)
            {
                sActiveHostedPluginEditorOwner = nullptr;
            }

            return true;
        }))
    {
        return *closed;
    }

    SetError("Failed to close hosted plugin editor on the message thread");
    return false;
}

void JuceHostedPluginEffect::SetError(const std::string& message, const std::string& code)
{
    mLastError = message;
    mLastErrorCode = code;
    AppendHostedPluginTrace("SetError code=" + code + ": " + message);
}

void JuceHostedPluginEffect::parameterValueChanged(int, float)
{
    if (!mPlugin || mAutoCaptureSuppressionDepth.load(std::memory_order_acquire) > 0)
    {
        return;
    }

    if (mActiveGestureDepth.load(std::memory_order_acquire) > 0)
    {
        return;
    }

    // Often the audio thread, once a block, while something modulates the parameter.
    ScheduleThrottledAutoCapture();
}

void JuceHostedPluginEffect::parameterGestureChanged(int, bool gestureIsStarting)
{
    if (gestureIsStarting)
    {
        mActiveGestureDepth.fetch_add(1, std::memory_order_acq_rel);
        return;
    }

    // Never let the depth go negative: a plugin that ends a gesture it never began
    // would otherwise suppress every subsequent capture for the life of the instance.
    int depth = mActiveGestureDepth.load(std::memory_order_acquire);

    while (depth > 0 && !mActiveGestureDepth.compare_exchange_weak(depth, depth - 1, std::memory_order_acq_rel,
                                                                   std::memory_order_acquire))
    {
    }

    if (!mPlugin || mAutoCaptureSuppressionDepth.load(std::memory_order_acquire) > 0)
    {
        return;
    }

    ScheduleAutoCapture(false);
}

void JuceHostedPluginEffect::audioProcessorParameterChanged(juce::AudioProcessor* processor, int parameterIndex, float)
{
    if (processor != mPlugin.get() || mAutoCaptureSuppressionDepth.load(std::memory_order_acquire) > 0)
    {
        return;
    }

    // Read-only outputs come through here too (see AttachHostedPluginParameterListeners).
    if (mActiveGestureDepth.load(std::memory_order_acquire) > 0 || !IsAutomatableHostedParameter(parameterIndex))
    {
        return;
    }

    ScheduleThrottledAutoCapture();
}

void JuceHostedPluginEffect::audioProcessorChanged(juce::AudioProcessor* processor,
                                                   const juce::AudioProcessorListener::ChangeDetails& details)
{
    if (processor != mPlugin.get() || mAutoCaptureSuppressionDepth.load(std::memory_order_acquire) > 0)
    {
        return;
    }

    if (details.parameterInfoChanged)
    {
        AttachHostedPluginParameterListeners();
    }

    if (details.programChanged || details.parameterInfoChanged)
    {
        ScheduleAutoCapture(details.parameterInfoChanged);
    }
    else if (details.nonParameterStateChanged)
    {
        // Some plugins report this from their audio thread as playback moves them along.
        ScheduleThrottledAutoCapture();
    }
}

void JuceHostedPluginEffect::handleAsyncUpdate()
{
    const bool forceNotify = mForceAutoCaptureNotification.exchange(false, std::memory_order_acq_rel);

    if (mImmediateCapturePending.exchange(false, std::memory_order_acq_rel) || forceNotify)
    {
        CaptureAndPublishPluginState(forceNotify);
        return;
    }

    // A throttled request: run it now if the last capture was long enough ago, or else once the
    // interval is up. Requests arriving meanwhile only keep the flag set.
    if (!mThrottledCapturePending.load(std::memory_order_acquire) || isTimerRunning())
    {
        return;
    }

    const double sinceLastMs = juce::Time::getMillisecondCounterHiRes() - mLastCaptureMs;

    if (sinceLastMs >= kThrottledCaptureIntervalMs)
    {
        CaptureAndPublishPluginState(false);
        return;
    }

    startTimer(juce::jmax(1, kThrottledCaptureIntervalMs - static_cast<int>(sinceLastMs)));
}

void JuceHostedPluginEffect::timerCallback()
{
    stopTimer();

    if (mThrottledCapturePending.load(std::memory_order_acquire))
    {
        CaptureAndPublishPluginState(false);
    }
}

void RegisterJuceHostedPluginEffect()
{
    EffectTypeInfo info;
    info.type = EffectGuids::kPluginHost;
    info.aliases = {"plugin_host", "juce_plugin_host"};
    info.displayName = "Plugin Host";
    info.category = "utility";
    info.description = "Host an external JUCE-supported audio plugin inside the signal chain";
    info.requiresResource = true;
    info.resourceType = "plugin";
    info.parameters = {{"mix", "Mix", 1.0, 0.0, 1.0, "", "", false, 0.01},
                       {"inputGain", "Input", 0.0, -24.0, 24.0, "dB"},
                       {"outputGain", "Output", 0.0, -24.0, 24.0, "dB"}};
    info.exposedResources = {{"plugin", "Plugin", "", "plugin", 0, true}};

    EffectRegistry::Instance().Register(info.type, info, []() { return std::make_unique<JuceHostedPluginEffect>(); });
}
} // namespace guitarfx
