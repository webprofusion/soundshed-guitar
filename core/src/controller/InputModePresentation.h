#pragma once

/**
 * InputModePresentation.h - The input mode control: which modes to list, what each is called and
 * what stands in its way, for all three UIs. Nano Q calls it; the web UI and Rune draw what
 * inputModeChanged carries (Describe).
 *
 * In the standalone app the player picks the mode. In a DAW the track decides between mono and
 * stereo, and only dual mono is left to pick. A mode the input and output cannot deliver stays
 * listed, greyed, with what it needs (docs/signal-chain.md, "Channel Layout").
 */

#include <nlohmann/json_fwd.hpp>

#include <optional>
#include <string>
#include <vector>

namespace guitarfx::input_mode
{
/// What the engine's input and output can carry, and what it runs.
struct Capabilities
{
    bool known = false;          // heard from the engine
    bool hostControlled = false; // a DAW's track decides mono or stereo
    int inputChannels = 2;
    int outputChannels = 2;
    std::string effectiveMode = "mono"; // what runs: "mono", "stereo" or "dualMono"
    int dualMonoShared = 0;             // in dual mono, hosted plugins that still hear both sides
};

enum class Mode
{
    Mono1,
    Mono2,
    MonoSum,
    Stereo,
    DualMono
};

/// What a mode is stored as (InputModeSettings.h's keys, UiCommands::SetInputMode).
struct Settings
{
    bool monoMode = true;
    int inputChannel = 0;
    bool dualMono = false;
};

/// How a mode is shown: its routing icon (ShellIcons' "input-<icon>"), its name and what it does.
struct Presentation
{
    std::string icon;
    std::string name;
    std::string description;
};

[[nodiscard]] Mode FromSettings(bool monoMode, int inputChannel, bool dualMono);
[[nodiscard]] Settings ToSettings(Mode mode);

/// A mode as the messages name it: "mono1", "mono2", "monoSum", "stereo" or "dualMono".
[[nodiscard]] const char* IdOf(Mode mode);
[[nodiscard]] Mode FromId(const std::string& id);

/// The modes worth listing: in a DAW the track stands in for the three mono modes and stereo.
[[nodiscard]] std::vector<Mode> Listed(const Capabilities& caps);
/// Why `mode` cannot be had with the input and output the engine reports, or none if it can.
[[nodiscard]] std::optional<std::string> UnavailableReason(Mode mode, const Capabilities& caps);
/// The mode the trigger shows: in a DAW anything but dual mono is "as the track is".
[[nodiscard]] Mode Displayed(Mode current, const Capabilities& caps);
[[nodiscard]] Presentation Present(Mode mode, const Capabilities& caps);
/// Whether what runs ("mono", "stereo" or "dualMono") is not what `mode` would run: Stereo on a
/// one-input device, dual mono with one output.
[[nodiscard]] bool FallsBack(Mode mode, const Capabilities& caps);
/// In dual mono, the hosted plugins that still hear both inputs (the trigger's warning dot); 0
/// in any other mode.
[[nodiscard]] int SharedPluginCount(const Capabilities& caps);
/// "Mono", "Stereo" or "Dual mono", for what runs.
[[nodiscard]] std::string EffectiveName(const Capabilities& caps);
/// What a recording hears, by name: "Input 1", "Input 2", "Inputs 1 and 2" or, in a DAW, "the
/// track" (logic-cases.json's recorderInput; ts/inputMode.ts inputHeardBy).
[[nodiscard]] std::string HeardName(Mode current, const Capabilities& caps);
/// The one thing worth saying about the input as it stands, or "" when the mode speaks for itself.
[[nodiscard]] std::string StatusNote(Mode current, const Capabilities& caps);
/// The trigger's tooltip: "Input: <name>. <description>.", what runs when it falls back, and the note.
[[nodiscard]] std::string Tooltip(Mode current, const Capabilities& caps);

/// What inputModeChanged carries for a UI to draw: the listed modes ("options"), the one ticked
/// ("shownMode"), what runs when that is not what it would run ("fallback"), the note and the
/// tooltip. core/ui/data/logic-cases.json has examples, which all three UIs are tested with.
[[nodiscard]] nlohmann::json Describe(Mode current, const Capabilities& caps);
} // namespace guitarfx::input_mode
