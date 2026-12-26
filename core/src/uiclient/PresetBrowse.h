#pragma once

/**
 * PresetBrowse.h - Which presets a preset browser shows, in what order.
 *
 * The rules of core/ui/ts/presets/filter.ts: a folder (the virtual All, Favourites and
 * Recents, or a real folder with its subfolders), then the tags a preset must all carry, then
 * a text match, then by name (case-insensitive, numbers compared as numbers) or by rating. By
 * name, Recents keep most-recent-first.
 */

#include "config/AppConfig.generated.h"
#include "uiclient/ClientState.h"

#include <map>
#include <optional>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

namespace guitarfx::uiclient
{
inline constexpr const char* kPresetFolderAll = "__all__";
inline constexpr const char* kPresetFolderFavorites = "__favorites__";
inline constexpr const char* kPresetFolderRecents = "__recents__";

/// Which presets a browser shows by origin (shared between the control bar chooser, Your Presets
/// and both UIs via `kPresetSourceFilterSetting`).
enum class PresetSourceFilter
{
    All,
    User,
    Factory,
};

/// Persisted app setting key for the User/Factory preset filter.
inline constexpr const char* kPresetSourceFilterSetting = settings::kPresetsSourceFilter;

[[nodiscard]] PresetSourceFilter ParsePresetSourceFilter(const std::string& value);
[[nodiscard]] const char* PresetSourceFilterValue(PresetSourceFilter filter);
[[nodiscard]] PresetSourceFilter ActivePresetSourceFilter(const ClientState& state);

/// The order of the preset lists, in the setting presets.sort.
enum class PresetSort
{
    Name,
    Rating // the highest first, the unrated last, by name within a rating
};

[[nodiscard]] PresetSort ParsePresetSort(const std::string& value);
[[nodiscard]] const char* PresetSortValue(PresetSort sort);
[[nodiscard]] PresetSort ActivePresetSort(const ClientState& state);

struct PresetQuery
{
    std::string folderId = kPresetFolderAll;
    std::string text;
    /// Tags a preset must all carry (the browser's tag chips).
    std::vector<std::string> tags;
    PresetSourceFilter source = PresetSourceFilter::All;
    PresetSort sort = PresetSort::Name;
};

/// The words of a search. Each must be found, in any order.
[[nodiscard]] std::vector<std::string> PresetSearchWords(const std::string& text);
/// Whether every word is somewhere in the preset (its name, description, tags, folder path, or the
/// names of its effects, models and IRs), not all of them in one place. The rule all three UIs
/// follow (logic-cases.json, presetSearch).
[[nodiscard]] bool PresetMatchesSearch(const PresetSummary& preset, const std::string& folder,
                                       const std::vector<std::string>& words);

[[nodiscard]] std::vector<PresetSummary> FilterPresets(const ClientState& state, const PresetQuery& query);

/// Natural, case-insensitive ordering of preset names ("Tone 2" before "Tone 10"); ties
/// broken by id, as comparePresetNames does.
[[nodiscard]] int ComparePresetNames(const PresetSummary& left, const PresetSummary& right);
/// The same ordering for any two names: case-insensitive, runs of digits by value.
[[nodiscard]] int CompareNamesNaturally(const std::string& left, const std::string& right);

[[nodiscard]] bool IsPresetFavorite(const ClientState& state, const std::string& presetId);

/// A user preset's id, as presets/toolbar.ts isUserPreset reads one: a number (a timestamp), one
/// starting "user-", or a UUID. Factory and pack presets have other ids.
[[nodiscard]] bool IsUserPresetId(const std::string& presetId);

/// The folders the save dialog offers, and the one it starts on. Every UI gives the same answer
/// (logic-cases.json's saveFolders; ts/presets/saveFolders.ts).
struct SaveFolderChoices
{
    /// Top to bottom, with how far each steps in under another that is listed.
    std::vector<std::pair<const PresetFolder*, int>> folders;
    std::string selected; // "" for no folder
};

/// The player's folders, never a factory pack's, unless the preset being changed is already in one:
/// an update rebuilds the pack. It starts on that preset's folder. A new copy (no `presetId`), or a
/// preset in no folder, starts on the folder last saved to while that is still there, else on none.
[[nodiscard]] SaveFolderChoices ChooseSaveFolder(const std::vector<PresetFolder>& folders, const std::string& presetId,
                                                 const std::string& lastFolderId);
/// The name Save As starts with: the preset's own, or with the next free number after it when a preset
/// has that name ("Crunch", then "Crunch 2"). `suggestedNames` in logic-cases.json.
[[nodiscard]] std::string SuggestPresetCopyName(const std::string& name, const std::vector<std::string>& taken);
/// A factory pack's own folder.
[[nodiscard]] bool IsFactoryPresetFolder(const std::string& folderId);

/// The folder tree in display order, each folder with its depth: by name at every level, ignoring
/// case, as the web UI's sortPresetFoldersAlphabetically.
[[nodiscard]] std::vector<std::pair<const PresetFolder*, int>> FlattenPresetFolders(
    const std::vector<PresetFolder>& folders);

/// The folders a preset is filed in, outermost first, as the web UI's preset card shows them
/// ("Preset Pack Vol. 1 > High Gain Rhythm"); empty when it is in none.
[[nodiscard]] std::string PresetFolderPath(const std::vector<PresetFolder>& folders, const std::string& presetId);
/// The same for every filed preset, by its id, for a list of them.
[[nodiscard]] std::unordered_map<std::string, std::string> PresetFolderPaths(const std::vector<PresetFolder>& folders);

/// The setting that holds how many performance pads show (performancePads.ts).
inline constexpr const char* kPerformancePadCountSetting = settings::kPerformancePadsPadCount;

/// The setlist the pads and the setlist panel show: the active one, else the first, as the web
/// UI's getActiveSetlist; null when there are none.
[[nodiscard]] const Setlist* ActiveSetlist(const ClientState& state);

/// The bank a new setlist takes: one past the highest in use, or 1 (getNextSuggestedBank).
[[nodiscard]] int NextSetlistBank(const std::vector<Setlist>& setlists);

/// The pads' setlist heading: "Setlist 2", "Setlist without a number", or "No
/// setlist" for none.
[[nodiscard]] std::string SetlistBankLabel(const Setlist* setlist);

/// How many of a setlist's slots there are up to the last with a preset.
[[nodiscard]] int FilledSetlistSlots(const std::vector<std::string>& presetIds);

/// How many pads a setlist shows: the count chosen, else the fewest of 4, 6 and 8 that show all its
/// presets (setlistPads/model.ts setlistPadCount).
[[nodiscard]] int SetlistPadCount(std::optional<int> chosen, const std::vector<std::string>& presetIds);

/// How many performance pads show, by the setting and the active setlist.
[[nodiscard]] int PerformancePadCount(const ClientState& state);

/// A pad that switches every effect of one type in the chain (setlistPads/liveRows.ts).
struct StompPad
{
    std::string id; // the effect type: "delay"
    std::string name;
    bool on = false; // whether any of its effects plays
    std::vector<std::string> nodeIds;
};

struct StompNode
{
    std::string id;
    std::string category;
    bool enabled = true;
};

/// The ids of `graph`'s nodes as the signal reaches them: a split's branches one after the other,
/// then what follows where they join. A node nothing feeds comes last.
[[nodiscard]] std::vector<std::string> ChainOrder(const SignalGraph& graph);
/// A stomp for each effect type among `nodes`, where the type first comes.
[[nodiscard]] std::vector<StompPad> StompPads(const std::vector<StompNode>& nodes);
/// The stomps of the chain playing.
[[nodiscard]] std::vector<StompPad> ActiveStomps(const ClientState& state);

// ── The pads' Effects mode (performancePads.ts; PerformancePads.cpp): each pad toggles one node of
// the preset playing ──

/// The setting that holds the pads' mode: "setlist" or "effects".
inline constexpr const char* kPerformancePadModeSetting = settings::kPerformancePadsMode;
/// The setting that holds the effect pads, by preset id, shared with the web UI.
inline constexpr const char* kPerformancePadAssignmentsSetting = settings::kPerformancePadsAssignments;

/// One effect pad: the node of a preset whose bypass it toggles, with that node's effect type and
/// name as they were when it was assigned (shown when the node has gone).
struct PerformancePadAssignment
{
    int padIndex = 0;
    std::string nodeId;
    std::string effectType;
    std::string label;

    bool operator==(const PerformancePadAssignment&) const = default;
};

/// A preset's effect pads, by its id, each preset's in pad order.
using PerformancePadAssignments = std::map<std::string, std::vector<PerformancePadAssignment>>;

/// Whether the pads are in Effects mode: the setting says so and the Effects Performance Pads
/// feature is on. Without the feature they are always the setlist's.
[[nodiscard]] bool EffectsPadModeActive(const ClientState& state);

/// The preset a press puts on an empty pad: the one playing, when it is one a pad can load again.
/// Null for a preset never saved, a preview and a pack's preset, which are not in the library
/// (setlistPads/actions.ts presetForEmptyPad).
[[nodiscard]] const PresetSummary* PresetForEmptyPad(const ClientState& state);

/// The assignments a stored setting holds, as normalizeAssignments reads them: an entry without a
/// whole pad index of 0 or more, or without a node, is dropped, and so is a preset left with none.
[[nodiscard]] PerformancePadAssignments NormalisePadAssignments(const nlohmann::json& value);
[[nodiscard]] PerformancePadAssignments PadAssignments(const ClientState& state);
/// The setting's value for `assignments`, as the web UI writes it.
[[nodiscard]] nlohmann::json PadAssignmentsJson(const PerformancePadAssignments& assignments);

/// Pad `padIndex`'s assignment for a preset; null when the pad has none.
[[nodiscard]] const PerformancePadAssignment* FindPadAssignment(const PerformancePadAssignments& assignments,
                                                                const std::string& presetId, int padIndex);

/// `assignments` with pad `padIndex` of a preset given `assignment`, or emptied when there is
/// none, and the preset's pads in order (setPresetAssignments). An emptied preset keeps its
/// empty list, as the web UI's does.
[[nodiscard]] PerformancePadAssignments WithPadAssignment(PerformancePadAssignments assignments,
                                                          const std::string& presetId, int padIndex,
                                                          const std::optional<PerformancePadAssignment>& assignment);

/// The effect type a pad records for a node: the effect a retired type runs as, else the node's
/// own (EffectTypeRegistry.resolve; the engine has already resolved legacy names).
[[nodiscard]] std::string PadEffectType(const std::string& type);
/// The effect's name in the catalog, else the node's label, else its type (getNodeTypeLabel).
[[nodiscard]] std::string PadNodeTypeLabel(const ClientState& state, const GraphNode& node);
/// "Lead Boost · Overdrive" for a node with a name of its own, else the effect's name (getNodeLabel).
[[nodiscard]] std::string PadNodeLabel(const ClientState& state, const GraphNode& node);
/// The active preset's nodes a pad can toggle: all but its splitters and mixers (bypass.ts
/// isToggleableSignalPathNode), and the input and output, which cannot be bypassed here.
[[nodiscard]] std::vector<const GraphNode*> PadAssignableNodes(const ClientState& state);
/// The effect types among them, once each in chain order, with their names (the Effect type picker).
[[nodiscard]] std::vector<std::pair<std::string, std::string>> PadEffectTypeOptions(const ClientState& state);

/// The assignment panel's choice: the pad being assigned and the effect type and node picked.
struct EffectPadDraft
{
    int padIndex = 0;
    std::string effectType;
    std::string nodeId;
};

/// Keeps the draft on an effect type and node the chain has (ensureDraftSelection): the first type
/// when its own is gone, the type's first node when its node is gone; both empty with no nodes.
void SettleEffectPadDraft(const ClientState& state, EffectPadDraft& draft);
/// What Assign records for the draft (assignDraftPad): the node picked, else the first of the type
/// picked, else the first node; none when the chain has nothing a pad can toggle.
[[nodiscard]] std::optional<PerformancePadAssignment> DraftPadAssignment(const ClientState& state,
                                                                         const EffectPadDraft& draft);

/// One effect pad as drawn (renderEffectsMode).
struct EffectPadLook
{
    std::string label; // the node's name now, else the one recorded, else "Unassigned"
    std::string sub;   // "Missing", "On", "Off" or "Tap to assign"
    bool assigned = false;
    bool on = false;
    bool missing = false; // assigned to a node the preset no longer has
};

[[nodiscard]] EffectPadLook DescribeEffectPad(const ClientState& state, const PerformancePadAssignments& assignments,
                                              int padIndex);

/// What a tap on an effect pad does (toggleEffectPad).
enum class EffectPadTap
{
    NoPreset,   // "No active preset"
    Unassigned, // the pad becomes the one being assigned
    Missing,    // "Assigned effect missing"
    Toggle,     // the node's bypass flips
};

/// `node`, when given, is set to the node a Toggle flips.
[[nodiscard]] EffectPadTap TapEffectPad(const ClientState& state, const PerformancePadAssignments& assignments,
                                        int padIndex, const GraphNode** node = nullptr);

/// A preset's rating, 0 (not rated) to 5.
[[nodiscard]] int PresetRating(const ClientState& state, const std::string& presetId);

/// Whether the preset playing may be overwritten, renamed or deleted (canModifyPreset): a user
/// preset the library holds, or any preset while the Factory Preset Archives tools are on. The
/// toolbar's Edit and Save are off otherwise, and Save As makes the copy.
[[nodiscard]] bool CanModifyActivePreset(const ClientState& state);

/// Whether Save has anything to keep: the preset playing has changes, or the library does not hold
/// it yet. A factory preset's Save is the copy's (SavesAsCopy), so it is not off for one.
[[nodiscard]] bool CanSaveActivePreset(const ClientState& state);

/// Save opens the save dialog, for a copy with a name of its own: the preset playing is a factory
/// one, an archive session's, or new. Otherwise it saves over the preset.
[[nodiscard]] bool SavesActivePresetAsCopy(const ClientState& state);

/// The next preset playing whose changes would be lost, or "" when nothing would. With `rigId` only
/// that rig is going; without it every preset playing is, as when another takes their place. The
/// one being edited comes first.
[[nodiscard]] std::string NextUnsavedPreset(const ClientState& state, const std::string& rigId = {});

/// A real folder by id, searched through the whole tree; null for the virtual ones.
[[nodiscard]] const PresetFolder* FindPresetFolder(const std::vector<PresetFolder>& folders, const std::string& id);

/// The names of a Multi-Rig's presets in its order (resolveCompositeSlotNames); an id the
/// library does not have is given as it is.
[[nodiscard]] std::vector<std::string> CompositeSlotNames(const ClientState& state, const CompositePreset& rig);
/// The Multi-Rigs the library search leaves (filterCompositePresets): the text in the name, the
/// description, a tag or one of its presets' names, ignoring case; all of them for no text.
[[nodiscard]] std::vector<const CompositePreset*> FilterCompositePresets(const ClientState& state,
                                                                         const std::string& text);
/// Every tag the Multi-Rigs use, trimmed and in lower case, once each, sorted
/// (collectCompositePresetTags).
[[nodiscard]] std::vector<std::string> CompositePresetTags(const std::vector<CompositePreset>& rigs);
} // namespace guitarfx::uiclient
