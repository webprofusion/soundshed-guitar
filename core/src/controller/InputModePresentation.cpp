#include "controller/InputModePresentation.h"

#include "i18n/Strings.h"

#include <nlohmann/json.hpp>

namespace guitarfx::input_mode
{
Mode FromSettings(bool monoMode, int inputChannel, bool dualMono)
{
    if (monoMode)
    {
        return inputChannel == 1 ? Mode::Mono2 : inputChannel == 2 ? Mode::MonoSum : Mode::Mono1;
    }

    return dualMono ? Mode::DualMono : Mode::Stereo;
}

Settings ToSettings(Mode mode)
{
    switch (mode)
    {
    case Mode::Mono2:
        return {true, 1, false};
    case Mode::MonoSum:
        return {true, 2, false};
    case Mode::Stereo:
        return {false, 0, false};
    case Mode::DualMono:
        return {false, 0, true};
    case Mode::Mono1:
        break;
    }

    return {true, 0, false};
}

const char* IdOf(Mode mode)
{
    switch (mode)
    {
    case Mode::Mono2:
        return "mono2";
    case Mode::MonoSum:
        return "monoSum";
    case Mode::Stereo:
        return "stereo";
    case Mode::DualMono:
        return "dualMono";
    case Mode::Mono1:
        break;
    }

    return "mono1";
}

Mode FromId(const std::string& id)
{
    for (const auto mode : {Mode::Mono2, Mode::MonoSum, Mode::Stereo, Mode::DualMono})
    {
        if (id == IdOf(mode))
        {
            return mode;
        }
    }

    return Mode::Mono1;
}

std::vector<Mode> Listed(const Capabilities& caps)
{
    if (caps.hostControlled)
    {
        return {Mode::Stereo, Mode::DualMono};
    }

    return {Mode::Mono1, Mode::Mono2, Mode::MonoSum, Mode::Stereo, Mode::DualMono};
}

std::optional<std::string> UnavailableReason(Mode mode, const Capabilities& caps)
{
    const bool twoInputs = caps.inputChannels >= 2;
    const bool twoOutputs = caps.outputChannels >= 2;

    if (caps.hostControlled)
    {
        if (mode == Mode::DualMono && !(twoInputs && twoOutputs))
        {
            return twoInputs ? Tr("audio.needsAStereoOutput") : Tr("audio.needsAStereoTrack");
        }

        return std::nullopt;
    }

    if (mode == Mode::Mono1)
    {
        return std::nullopt;
    }

    if (mode == Mode::DualMono && !(twoInputs && twoOutputs))
    {
        return twoInputs ? Tr("audio.needsTwoOutputs") : Tr("audio.needsTwoInputsAndTwo");
    }

    return twoInputs ? std::nullopt : std::optional<std::string>(Tr("audio.needsASecondInput"));
}

Mode Displayed(Mode current, const Capabilities& caps)
{
    return caps.hostControlled && current != Mode::DualMono ? Mode::Stereo : current;
}

Presentation Present(Mode mode, const Capabilities& caps)
{
    switch (mode)
    {
    case Mode::Mono1:
        return {"mono1", Tr("audio.monoIn1"), Tr("audio.input1OnBothSides")};
    case Mode::Mono2:
        return {"mono2", Tr("audio.monoIn2"), Tr("audio.input2OnBothSides")};
    case Mode::MonoSum:
        return {"monoSum", Tr("audio.mono12"), Tr("audio.inputs1And2Summed")};
    case Mode::DualMono:
        return {"dualMono", Tr("common.dualMono"), Tr("audio.aSeparateRigPerInput")};
    case Mode::Stereo:
        break;
    }

    if (caps.hostControlled)
    {
        return caps.inputChannels >= 2 ? Presentation{"stereo", Tr("common.track"), Tr("audio.stereoAsTheTrackIs")}
                                       : Presentation{"mono", Tr("common.track"), Tr("audio.monoAsTheTrackIs")};
    }

    return {"stereo", Tr("common.stereo"), Tr("audio.input1LeftInput2")};
}

namespace
{
/// What `mode` runs as when nothing gets in its way.
std::string IntendedEffective(Mode mode, const Capabilities& caps)
{
    if (mode == Mode::DualMono)
    {
        return "dualMono";
    }

    if (mode == Mode::Stereo)
    {
        return caps.hostControlled && caps.inputChannels < 2 ? "mono" : "stereo";
    }

    return "mono";
}
} // namespace

int SharedPluginCount(const Capabilities& caps)
{
    return caps.effectiveMode == "dualMono" ? caps.dualMonoShared : 0;
}

bool FallsBack(Mode mode, const Capabilities& caps)
{
    return caps.known && IntendedEffective(mode, caps) != caps.effectiveMode;
}

std::string EffectiveName(const Capabilities& caps)
{
    return caps.effectiveMode == "stereo"     ? Tr("common.stereo")
           : caps.effectiveMode == "dualMono" ? Tr("common.dualMono")
                                              : Tr("common.mono");
}

namespace
{
/// EffectiveName within a sentence: "Running in dual mono".
std::string RunningName(const Capabilities& caps)
{
    auto name = EffectiveName(caps);

    for (auto& c : name)
    {
        c = static_cast<char>(c >= 'A' && c <= 'Z' ? c - 'A' + 'a' : c);
    }

    return name;
}
} // namespace

std::string HeardName(Mode current, const Capabilities& caps)
{
    if (caps.hostControlled)
    {
        return Tr("audio.theTrack");
    }

    if (current == Mode::Mono2)
    {
        return Tr("common.input2");
    }

    // Stereo and dual mono on a device with one input run as mono, from that input.
    return current == Mode::Mono1 || (current != Mode::MonoSum && caps.effectiveMode == "mono")
               ? Tr("common.input1")
               : Tr("audio.inputs1And2");
}

std::string StatusNote(Mode current, const Capabilities& caps)
{
    if (!caps.known)
    {
        return {};
    }

    if (const int shared = SharedPluginCount(caps); shared > 0)
    {
        return Tr("audio.hostedPluginsHearBothInputs", {{"count", shared}});
    }

    if (caps.hostControlled)
    {
        return Tr("audio.yourDawTrackDecidesMono");
    }

    if (caps.inputChannels < 2)
    {
        return Tr("audio.theAudioDeviceHasOne");
    }

    if (current == Mode::DualMono && caps.outputChannels < 2)
    {
        return Tr("audio.dualMonoNeedsTwoOutputs");
    }

    return {};
}

std::string Tooltip(Mode current, const Capabilities& caps)
{
    const auto shown = Displayed(current, caps);
    const auto presentation = Present(shown, caps);
    std::string text = Tr("audio.input2", {{"name", presentation.name}, {"description", presentation.description}});

    if (FallsBack(shown, caps))
    {
        text += Tr("audio.runningIn", {{"effectiveMode", RunningName(caps)}});
    }

    if (const auto note = StatusNote(current, caps); !note.empty())
    {
        text += " " + note;
    }

    return text;
}

nlohmann::json Describe(Mode current, const Capabilities& caps)
{
    const auto shown = Displayed(current, caps);
    auto options = nlohmann::json::array();

    for (const auto mode : Listed(caps))
    {
        const auto presentation = Present(mode, caps);
        nlohmann::json option = {{"mode", IdOf(mode)},
                                 {"icon", presentation.icon},
                                 {"name", presentation.name},
                                 {"description", presentation.description}};

        if (const auto reason = UnavailableReason(mode, caps))
        {
            option["unavailable"] = *reason;
        }

        options.push_back(std::move(option));
    }

    return {{"options", std::move(options)},
            {"shownMode", IdOf(shown)},
            {"fallback", FallsBack(shown, caps) ? RunningName(caps) : std::string{}},
            {"note", StatusNote(current, caps)},
            {"tooltip", Tooltip(current, caps)}};
}
} // namespace guitarfx::input_mode
