/**
 * PluginControllerPresetEdits.cpp - Preset edits the engine owns, whichever UI asks.
 *
 * Soundshed Guitar's web UI used to make these edits to its own copy of the preset (or of a
 * metadata document) and send the result back whole; Soundshed Nano Q asks for them by
 * name. Doing them here means the two UIs cannot write a preset, a scene list or a favourites
 * document differently (docs/plans/native-ui.md, rule C3):
 *
 *  - scenes, in PluginControllerScenes.cpp;
 *  - a new, unsaved preset from the default template;
 *  - one preset's favourite or rating, without rewriting the whole document;
 *  - the recently played list (kept in the UI settings, where the web UI always kept it);
 *  - choosing the active setlist;
 *  - one resource's favourite;
 *  - the output mute, which the mixer applies after the output gain, so a chain rebuild
 *    re-deriving that gain can no longer undo it;
 *  - the unsaved-changes flag: the working copy compared with a baseline taken when the
 *    preset was loaded or saved, with what automation moves folded into both, since a pedal
 *    or a DAW lane is not an edit.
 */

#include "PluginController.h"

#include "config/AppConfig.generated.h"
#include "controller/HostStateRelay.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/HostedPluginSupport.h"
#include "dsp/EffectRegistry.h"
#include "presets/PresetStorage.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <chrono>
#include <utility>
#include <vector>

using namespace guitarfx::controller_detail;

namespace guitarfx
{
namespace
{
/// The web UI keeps four (core/ui/ts/presets/favorites.ts, MAX_RECENT_PRESETS).
constexpr std::size_t kMaxRecentPresets = 4;

/// How often the unsaved-changes flag is re-checked: a comparison serialises the preset.
constexpr double kDirtyCheckIntervalSeconds = 0.4;

double NowSeconds()
{
    using namespace std::chrono;
    return duration<double>(steady_clock::now().time_since_epoch()).count();
}

/// Whether two nodes hold the same value for a parameter; a key neither holds counts as the same.
bool SameParam(const GraphNode& a, const GraphNode& b, const std::string& key)
{
    const auto inA = a.params.find(key);
    const auto inB = b.params.find(key);

    if (inA == a.params.end() || inB == b.params.end())
    {
        return inA == a.params.end() && inB == b.params.end();
    }

    return inA->second == inB->second;
}

GraphNode MakeNode(const std::string& id, const std::string& type, const std::string& label,
                   const std::string& category, bool enabled, std::map<std::string, double> params)
{
    GraphNode node;
    node.id = id;
    node.type = type;
    node.label = label;
    node.category = category;
    node.enabled = enabled;
    node.params = std::move(params);
    return node;
}

/// The basic template matches createEmptyPresetV2; the empty configuration keeps only its boundaries.
Preset BuildNewPreset(bool empty)
{
    Preset preset;
    preset.id = GenerateUserPresetId();
    preset.name = "New Preset";
    preset.category = "User";
    preset.version = 2;
    preset.createdAt = BuildUtcIsoTimestamp();
    preset.modifiedAt = preset.createdAt;

    auto& graph = preset.graph;
    graph.nodes.push_back(MakeNode("__input__", kNodeTypeInput, "Input", "utility", true, {}));

    if (!empty)
    {
        graph.nodes.push_back(MakeNode("gate_0", EffectGuids::kDynamicsGate, "Noise Gate", "dynamics", false,
                                       {{"threshold", -40.0}, {"attack", 0.5}, {"hold", 50.0}, {"release", 100.0}}));
        graph.nodes.push_back(MakeNode("fx_0", EffectGuids::kFxNam, "Neural FX", "amp", false,
                                       {{"inputGain", 0.0}, {"outputGain", 0.0}, {"useCalibration", 1.0}}));
        graph.nodes.push_back(MakeNode("amp_0", EffectGuids::kAmpNamOptimized, "Neural Amp", "amp", true,
                                       {{"inputGain", 0.0}, {"outputGain", 0.0}, {"useCalibration", 1.0}}));
        graph.nodes.push_back(MakeNode("cab_0", EffectGuids::kCabIr, "IR Cab", "cab", false,
                                       {{"mix", 1.0}, {"outputGain", 0.0}, {"quality", 1.0}}));
    }

    graph.nodes.push_back(MakeNode("__output__", kNodeTypeOutput, "Output", "utility", true, {}));

    for (std::size_t i = 0; i + 1 < graph.nodes.size(); ++i)
    {
        GraphEdge edge;
        edge.from = graph.nodes[i].id;
        edge.to = graph.nodes[i + 1].id;
        graph.edges.push_back(edge);
    }

    return preset;
}

void StripHostedPluginState(SignalGraph& graph)
{
    for (auto& node : graph.nodes)
    {
        node.config.erase(kHostedPluginStateConfigKey);
        node.config.erase(kHostedPluginStateLengthConfigKey);
    }
}

/// A reference's source records where its model or IR came from (ResourceSources.h). Saving a
/// DAW project stamps it, a library preset may not have it yet, and it changes nothing heard.
void StripResourceSources(SignalGraph& graph)
{
    for (auto& node : graph.nodes)
    {
        for (auto& resource : node.resources)
        {
            resource.source.clear();
        }
    }
}
} // namespace

// ── New preset ──────────────────────────────────────────────────────────────

void PluginController::HandleNewPresetRequest(const nlohmann::json& payload)
{
    if (payload.contains("configuration") && !payload["configuration"].is_string())
    {
        ReportErrorToUI(Tr("engine.invalidPresetConfiguration"), Tr("engine.expectedEmptyOrBasic"));
        return;
    }

    const auto configuration = payload.value("configuration", std::string{"basic"});

    if (configuration != "empty" && configuration != "basic")
    {
        ReportErrorToUI(Tr("engine.unknownPresetConfiguration"), configuration);
        return;
    }

    CaptureLiveHostedPluginStateIntoActivePreset();
    ActivateNewPreset(configuration == "empty");

    // Unsaved until the user saves it: its baseline is itself, so it opens clean.
    ResetActivePresetBaseline();
    SendActivePresetLoaded(true);
}

void PluginController::ActivateNewPreset(bool empty)
{
    Preset preset = BuildNewPreset(empty);
    NormalizePresetScenes(preset);
    (void)SetPresetActiveScene(preset, std::string{}, &mActiveSceneId);
    mActivePresetId = preset.id;
    ApplyPreset(preset);
    mPendingPresetStateBroadcast = true;
}

void PluginController::SendActivePresetLoaded(bool created)
{
    if (!mActivePreset)
    {
        return;
    }

    nlohmann::json loaded;
    loaded["type"] = "presetLoaded";
    loaded["preset"] = SerializePresetForUi(*mActivePreset);
    loaded["activePresetIds"] = SnapshotActivePresetIds();
    loaded["sceneId"] = GetResolvedActiveSceneId();
    loaded["activePresetDirty"] = mActivePresetDirty;

    if (created)
    {
        loaded["created"] = true;
    }

    SendMessageToUI(loaded.dump());
}

// ── Per-preset marks ────────────────────────────────────────────────────────

void PluginController::HandleSetPresetFavoriteRequest(const nlohmann::json& payload)
{
    const auto presetId = payload.value("presetId", std::string{});

    if (presetId.empty())
    {
        return;
    }

    const bool favorite = payload.value("favorite", true);
    auto document = LoadUiStorageJson("preset-favorites.json", nlohmann::json::object());
    auto favorites = document.value("favorites", nlohmann::json::array());

    if (!favorites.is_array())
    {
        favorites = nlohmann::json::array();
    }

    const auto it = std::find(favorites.begin(), favorites.end(), nlohmann::json(presetId));

    if (favorite && it == favorites.end())
    {
        favorites.push_back(presetId);
    }
    else if (!favorite && it != favorites.end())
    {
        favorites.erase(it);
    }
    else
    {
        return;
    }

    document["favorites"] = favorites;
    SaveUiStorageJson("preset-favorites.json", document);
    HandleGetPresetFavoritesRequest();
}

void PluginController::HandleSetPresetRatingRequest(const nlohmann::json& payload)
{
    const auto presetId = payload.value("presetId", std::string{});

    if (presetId.empty())
    {
        return;
    }

    const int rating = std::clamp(payload.value("rating", 0), 0, 5);
    auto document = LoadUiStorageJson("preset-ratings.json", nlohmann::json::object());
    auto ratings = document.value("ratings", nlohmann::json::object());

    if (!ratings.is_object())
    {
        ratings = nlohmann::json::object();
    }

    if (rating == 0)
    {
        ratings.erase(presetId);
    }
    else
    {
        ratings[presetId] = rating;
    }

    document["ratings"] = ratings;
    SaveUiStorageJson("preset-ratings.json", document);
    HandleGetPresetRatingsRequest();
}

void PluginController::HandleGetPresetRecentsRequest()
{
    nlohmann::json ids = nlohmann::json::array();

    if (mUiSettings.is_object() && mUiSettings.contains("presetRecents") && mUiSettings["presetRecents"].is_array())
    {
        ids = mUiSettings["presetRecents"];
    }

    nlohmann::json msg;
    msg["type"] = "presetRecents";
    msg["presetIds"] = ids;
    SendMessageToUI(msg.dump());
}

void PluginController::RecordPresetRecent(const std::string& presetId)
{
    // A tone-sharing preview ("preview-<item>", never saved) and an archive session's scoped
    // ids resolve to nothing once they are over, and the four-entry list is too short to
    // carry them: as RememberActivePresetAsLast, they are not recently played presets.
    if (presetId.empty() || IsPresetArchiveSessionActive() || presetId.rfind("preview-", 0) == 0)
    {
        return;
    }

    if (!mUiSettings.is_object())
    {
        mUiSettings = nlohmann::json::object();
    }

    // The web UI's trackRecentPreset: a preset already in the list keeps its place; a new one
    // goes to the front, and the list keeps four.
    std::vector<std::string> ids;

    if (mUiSettings.contains("presetRecents") && mUiSettings["presetRecents"].is_array())
    {
        for (const auto& entry : mUiSettings["presetRecents"])
        {
            if (entry.is_string() && !entry.get<std::string>().empty() &&
                std::find(ids.begin(), ids.end(), entry.get<std::string>()) == ids.end())
            {
                ids.push_back(entry.get<std::string>());
            }
        }
    }

    if (std::find(ids.begin(), ids.end(), presetId) != ids.end())
    {
        return;
    }

    ids.insert(ids.begin(), presetId);
    ids.resize(std::min(ids.size(), kMaxRecentPresets));

    mUiSettings["presetRecents"] = ids;
    mAppSettings["uiSettings"] = mUiSettings;
    SaveAppSettings();
    NotifyHostStateChanged();
    HandleGetPresetRecentsRequest();
}

// ── Setlists ────────────────────────────────────────────────────────────────

void PluginController::HandleSelectSetlistRequest(const nlohmann::json& payload)
{
    const auto setlistId = payload.value("setlistId", std::string{});
    auto document = LoadUiStorageJson("setlists.json", nlohmann::json::object());
    const auto setlists = document.value("setlists", nlohmann::json::array());
    const bool exists = std::any_of(setlists.begin(), setlists.end(), [&setlistId](const nlohmann::json& s) {
        return s.is_object() && s.value("id", std::string{}) == setlistId;
    });

    if (!exists || document.value("activeSetlistId", std::string{}) == setlistId)
    {
        return;
    }

    // As a bank select does: the new setlist, its cursor at the first slot, nothing loaded.
    mSetlistCursorIndex = 0;
    document["activeSetlistId"] = setlistId;
    document["cursorIndex"] = 0;
    SaveUiStorageJson("setlists.json", document);

    nlohmann::json msg;
    msg["type"] = "setlistCursorChanged";
    msg["activeSetlistId"] = setlistId;
    msg["cursorIndex"] = 0;
    SendMessageToUI(msg.dump());

    // The bank alone: no slot was picked, and nothing loaded.
    SendSetlistPickToMidi(std::nullopt);
}

// ── Resources ───────────────────────────────────────────────────────────────

void PluginController::HandleSetResourceFavoriteRequest(const nlohmann::json& payload)
{
    const auto resourceId = payload.value("resourceId", std::string{});

    if (resourceId.empty())
    {
        return;
    }

    const bool favorite = payload.value("favorite", true);
    auto favorites = mAppSettings.value(settings::kResourcesFavorites, nlohmann::json::array());

    if (!favorites.is_array())
    {
        favorites = nlohmann::json::array();
    }

    const auto it = std::find(favorites.begin(), favorites.end(), nlohmann::json(resourceId));

    if (favorite == (it != favorites.end()))
    {
        return;
    }

    if (favorite)
    {
        favorites.push_back(resourceId);
    }
    else
    {
        favorites.erase(it);
    }

    mAppSettings[settings::kResourcesFavorites] = favorites;
    SaveAppSettings();

    nlohmann::json msg;
    msg["type"] = "appSettingChanged";
    msg["key"] = settings::kResourcesFavorites;
    msg["value"] = favorites;
    SendMessageToUI(msg.dump());
}

// ── Output ──────────────────────────────────────────────────────────────────

void PluginController::HandleSetOutputMutedRequest(const nlohmann::json& payload)
{
    mOutputMuted = payload.value("muted", false);
    mPresetMixer.SetOutputMuted(mOutputMuted);

    nlohmann::json msg;
    msg["type"] = "outputMutedChanged";
    msg["muted"] = mOutputMuted;
    SendMessageToUI(msg.dump());
}

// ── Unsaved changes ─────────────────────────────────────────────────────────

std::string PluginController::PresetComparisonForm(const Preset& preset)
{
    // What makes two presets the same to the person editing them: the scenes (the active
    // graph is only a copy of one, so switching scenes is not a change), not the live state
    // of a hosted plugin, which moves whenever the plugin does, and not where a model came from.
    Preset copy = preset;

    if (!copy.scenes.empty())
    {
        copy.graph = {};
    }

    StripHostedPluginState(copy.graph);
    StripResourceSources(copy.graph);

    for (auto& scene : copy.scenes)
    {
        StripHostedPluginState(scene.graph);
        StripResourceSources(scene.graph);
    }

    copy.modifiedAt.clear();
    return PresetStorage::SerializeToJson(copy);
}

void PluginController::ResetActivePresetBaseline()
{
    // A preset that was not playing before is also what the recently played list records.
    const bool presetChanged = mActivePresetId != mActivePresetBaselineId;
    CaptureActivePresetBaseline();
    mNextDirtyCheckSeconds = 0.0;

    if (mActivePresetDirty)
    {
        mActivePresetDirty = false;
        SendMessageToUI(nlohmann::json{{"type", "presetDirtyChanged"}, {"dirty", false}}.dump());
    }

    if (presetChanged)
    {
        RecordPresetRecent(mActivePresetId);
    }
}

void PluginController::CaptureActivePresetBaseline()
{
    mActivePresetBaselinePreset = mActivePreset;
    mActivePresetBaseline = mActivePreset ? PresetComparisonForm(*mActivePreset) : std::string{};
    mActivePresetBaselineStale = false;
    mActivePresetBaselineId = mActivePresetId;
}

void PluginController::UpdateActivePresetDirty()
{
    if (!mActivePreset)
    {
        return;
    }

    // A different preset is playing (a setlist step, a program change, a load from any UI):
    // its baseline is what it loaded as.
    if (mActivePresetId != mActivePresetBaselineId)
    {
        ResetActivePresetBaseline();
        return;
    }

    const double now = NowSeconds();

    if (now < mNextDirtyCheckSeconds)
    {
        return;
    }

    mNextDirtyCheckSeconds = now + kDirtyCheckIntervalSeconds;

    // Automation has moved the baseline since it was last serialised (FoldAutomationNodeChanges).
    if (mActivePresetBaselineStale && mActivePresetBaselinePreset)
    {
        mActivePresetBaseline = PresetComparisonForm(*mActivePresetBaselinePreset);
        mActivePresetBaselineStale = false;
    }

    const bool dirty = PresetComparisonForm(*mActivePreset) != mActivePresetBaseline;

    if (dirty != mActivePresetDirty)
    {
        mActivePresetDirty = dirty;
        SendMessageToUI(nlohmann::json{{"type", "presetDirtyChanged"}, {"dirty", dirty}}.dump());
    }
}

void PluginController::StoreFocusedRigBaseline()
{
    // The check is throttled, and this is the last one the outgoing rig gets.
    mNextDirtyCheckSeconds = 0.0;
    UpdateActivePresetDirty();

    // The working copy can outlive its slot (MirrorActivePresetJson); a rig that has left the mix
    // has nothing to come back to.
    if (!mActivePreset || !mMixerPresetJsonCache.contains(mActivePresetId))
    {
        return;
    }

    mUnfocusedRigBaselines[mActivePresetId] = {std::move(mActivePresetBaselinePreset), std::move(mActivePresetBaseline),
                                               mActivePresetBaselineStale, mActivePresetDirty};
    mActivePresetBaselinePreset.reset();
    mActivePresetBaseline.clear();
    mActivePresetBaselineStale = false;
}

void PluginController::RestoreFocusedRigBaseline()
{
    mNextDirtyCheckSeconds = 0.0;
    auto stored = mUnfocusedRigBaselines.extract(mActivePresetId);

    if (stored.empty())
    {
        // First time this rig is focused: the next check takes its baseline.
        return;
    }

    mActivePresetBaselinePreset = std::move(stored.mapped().preset);
    mActivePresetBaseline = std::move(stored.mapped().comparisonForm);
    mActivePresetBaselineStale = stored.mapped().stale;
    mActivePresetBaselineId = mActivePresetId;
    RecordPresetRecent(mActivePresetId);
}

bool PluginController::IsRigDirty(const std::string& presetId) const
{
    if (presetId == mActivePresetId)
    {
        return mActivePresetDirty;
    }

    const auto it = mUnfocusedRigBaselines.find(presetId);
    return it != mUnfocusedRigBaselines.end() && it->second.dirty;
}

bool PluginController::HasUnsavedRigs()
{
    mNextDirtyCheckSeconds = 0.0; // an edit made just now counts
    UpdateActivePresetDirty();
    return mActivePresetDirty || std::any_of(mUnfocusedRigBaselines.begin(), mUnfocusedRigBaselines.end(),
                                             [](const auto& rig) { return rig.second.dirty; });
}

void PluginController::FoldAutomationNodeChanges()
{
    // The latest for each node parameter and each bypassed type, however long since the last call
    // (see NodeChangeQueue).
    std::vector<NodeChangeQueue::Change> changes;
    mAutomationSlots.TakeNodeChanges(
        [&changes](NodeChangeQueue::Change&& change) { changes.push_back(std::move(change)); });

    if (const auto dropped = mAutomationSlots.TakeDroppedNodeChangeCount(); dropped > 0)
    {
        AppendSessionLog("[Automation] " + std::to_string(dropped) +
                         " node changes arrived with no room to report them; the editor may show old values");
    }

    if (changes.empty())
    {
        return;
    }

    if (mActivePreset)
    {
        // Into the active scene's graph as well as the preset's: BroadcastState copies the scene's
        // over the preset's (SyncActivePresetSceneGraph), which would put the old values back.
        //
        // And into the unsaved-changes baseline, so what a pedal or a DAW lane moves does not read
        // as an edit (UpdateActivePresetDirty): only where the baseline still agrees with the
        // working copy, since a parameter the user has changed by hand is an edit until it is
        // saved or put back, whatever automation does to it afterwards.
        const auto sceneId = GetResolvedActiveSceneId();
        Preset* baseline = mActivePresetBaselinePreset && mActivePresetBaselineId == mActivePresetId
                               ? &*mActivePresetBaselinePreset
                               : nullptr;
        auto* scene = FindPresetScene(*mActivePreset, sceneId);
        auto* baselineScene = baseline ? FindPresetScene(*baseline, sceneId) : nullptr;
        const auto forEachGraph = [&](const auto& apply) {
            if (scene)
            {
                apply(scene->graph, baselineScene ? &baselineScene->graph : nullptr);
            }

            apply(mActivePreset->graph, baseline ? &baseline->graph : nullptr);
        };
        bool bypassChanged = false;

        for (const auto& change : changes)
        {
            if (change.nodeId && change.binding->isBypass)
            {
                // One node, as a per-preset mapping names it.
                const bool enabled = change.value != 0.0;
                forEachGraph([&](SignalGraph& graph, SignalGraph* baselineGraph) {
                    auto* node = graph.FindNode(*change.nodeId);

                    // A lane or pedal that holds its value still reports it. Only a flip is a
                    // change: each one re-serialises the preset and redraws the chain.
                    if (!node || node->enabled == enabled)
                    {
                        return;
                    }

                    if (auto* base = baselineGraph ? baselineGraph->FindNode(*change.nodeId) : nullptr;
                        base && base->enabled == node->enabled)
                    {
                        base->enabled = enabled;
                    }

                    node->enabled = enabled;
                    bypassChanged = true;
                });
                continue;
            }

            if (change.nodeId)
            {
                const auto& key = change.binding->paramId;
                forEachGraph([&](SignalGraph& graph, SignalGraph* baselineGraph) {
                    auto* node = graph.FindNode(*change.nodeId);

                    if (!node)
                    {
                        return;
                    }

                    if (auto* base = baselineGraph ? baselineGraph->FindNode(*change.nodeId) : nullptr;
                        base && SameParam(*base, *node, key))
                    {
                        base->params[key] = change.value;
                    }

                    node->params[key] = change.value;
                });
                continue;
            }

            const bool enabled = change.value != 0.0;
            forEachGraph([&](SignalGraph& graph, SignalGraph* baselineGraph) {
                for (auto& node : graph.nodes)
                {
                    if (node.enabled == enabled ||
                        EffectRegistry::Instance().Resolve(node.type) != change.binding->effectType)
                    {
                        continue;
                    }

                    if (auto* base = baselineGraph ? baselineGraph->FindNode(node.id) : nullptr;
                        base && base->enabled == node.enabled)
                    {
                        base->enabled = enabled;
                    }

                    node.enabled = enabled;
                    bypassChanged = true;
                }
            });
        }

        if (baseline)
        {
            mActivePresetBaselineStale = true;
        }

        // A parameter alone is not mirrored: under automation that would re-serialise the preset
        // up to 30 times a second. FocusMixerPreset mirrors the working copy as its rig loses
        // focus, which is where the slot's copy is next read.
        if (bypassChanged)
        {
            MirrorActivePresetJson();
            mPendingPresetStateBroadcast = true;
        }
    }

    // A host's save is built from the working copy. What it is answered with when it asks from
    // another thread while this one is busy (see HostStateRelay) catches up at most once a second.
    mHostStateRelay->MarkStale();

    if (mHostStateRelay->TakeRefreshDue(std::chrono::steady_clock::now()))
    {
        RememberHostStateFromWorkingCopy();
    }

    for (const auto& change : changes)
    {
        // A bypass reaches the UI with the preset state broadcast (mPendingPresetStateBroadcast).
        if (!change.nodeId || change.binding->isBypass)
        {
            continue;
        }

        nlohmann::json msg;
        msg["type"] = "signalPathNodeParamUpdated";
        msg["nodeId"] = *change.nodeId;
        msg["key"] = change.binding->paramId;
        msg["value"] = change.value;
        SendMessageToUI(msg.dump());
    }
}
} // namespace guitarfx
