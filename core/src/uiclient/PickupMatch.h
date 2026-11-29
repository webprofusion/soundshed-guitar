#pragma once

/**
 * PickupMatch.h - the global chain's Pickup Match, as the web UI's pickupMatchGlobal.ts reads it:
 * the "global_pickup" node straight after the input, bypassed until switched on, its tab in the
 * input levelling flyout and the control bar's indicator while it is on.
 *
 * It is behind the Pickup Match feature flag. With the flag off neither the tab nor the indicator
 * shows, and a Pickup Match left on is switched off, so nothing the player cannot see changes
 * their sound.
 *
 * My Guitars are Pickup Match's user effect presets (customEffectPresets by effect type). Which one
 * was chosen is not stored: the one shown is the guitar whose every saved setting the node holds.
 */

#include "uiclient/ClientState.h"

#include <map>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx::uiclient::pickup_match
{
inline constexpr const char* kGlobalNodeId = "global_pickup";

/// The global chain's Pickup Match: "global_pickup", else the pre-chain's first Pickup Match.
[[nodiscard]] const GraphNode* GlobalNode(const ClientState& state);
/// Pickup Match's parameter definitions from the catalog; empty before it arrives.
[[nodiscard]] const std::vector<EffectParamInfo>& Params(const ClientState& state);
/// What the node holds for `info`: its stored value where finite, else the default.
[[nodiscard]] double ParamValue(const GraphNode* node, const EffectParamInfo& info);

/// The node is there and not bypassed.
[[nodiscard]] bool IsOn(const ClientState& state);
/// The tab and the indicator show only with the feature flag on; the indicator only while it is on.
[[nodiscard]] bool TabShown(const ClientState& state);
[[nodiscard]] bool IndicatorShown(const ClientState& state);
/// Once the app settings have arrived (until then the flag reads as its default), a Pickup Match
/// left on while the flag is off is to be switched off.
[[nodiscard]] bool ShouldSwitchOff(const ClientState& state);

/// The saved guitars, in name order (natural, ignoring case).
[[nodiscard]] std::vector<const EffectPresetInfo*> SavedGuitars(const ClientState& state);
/// True when the node holds every setting the entry saved, to within 1e-6. Parameters the entry
/// predates are not compared, as loading it leaves them alone; at least one must be.
[[nodiscard]] bool GuitarMatches(const ClientState& state, const EffectPresetInfo& entry);
/// The saved guitar the node is set to now, if any.
[[nodiscard]] const EffectPresetInfo* CurrentGuitar(const ClientState& state);
/// What choosing `entry` sends: the saved settings that differ from the node's, in parameter order.
[[nodiscard]] std::vector<std::pair<std::string, double>> GuitarChanges(const ClientState& state,
                                                                        const EffectPresetInfo& entry);
/// What saving sends: every parameter at the node's value.
[[nodiscard]] std::map<std::string, double> SaveParameters(const ClientState& state);
/// Whether `name` (trimmed) is already a saved guitar's, which saving would replace.
[[nodiscard]] bool GuitarNameTaken(const ClientState& state, const std::string& name);

/// A conversion's "Single Coil (Bridge) → Humbucker (Bridge)" and the target pickup's picture.
struct Conversion
{
    std::string text; // empty unless both sides have a choice
    std::string icon; // the target's picker icon name, or empty
};

/// The node's conversion now.
[[nodiscard]] Conversion CurrentConversion(const ClientState& state);
/// A saved guitar's: its saved source and target, or the defaults where it has none.
[[nodiscard]] Conversion SavedConversion(const ClientState& state, const EffectPresetInfo& entry);

/// The indicator's tooltip: "Pickup Match on: My Strat (A → B)", or the guitar or the conversion
/// alone, or "Pickup Match on".
[[nodiscard]] std::string IndicatorTitle(const std::string& guitar, const std::string& conversion);
/// The indicator's tooltip for the state now; its accessible name adds ". Open its settings".
[[nodiscard]] std::string IndicatorTitle(const ClientState& state);
[[nodiscard]] std::string IndicatorAccessName(const ClientState& state);
/// The delete button's name: "Delete My Strat", or how to get one to delete.
[[nodiscard]] std::string DeleteGuitarLabel(const EffectPresetInfo* current);

/// What the tab's layout depends on: on/off, the two pickups, their design types and how many
/// parameters there are. Anything else only moves values.
[[nodiscard]] std::string LayoutKey(const ClientState& state);
} // namespace guitarfx::uiclient::pickup_match
