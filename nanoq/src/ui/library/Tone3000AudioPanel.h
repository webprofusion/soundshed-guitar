#pragma once

// Shared Nano Q Tone3000 "Search by Audio" (Tone2Vec) & "Find Similar Model" state and panel,
// mirroring core/ui/ts/tone3000AudioSearchPanel.ts. Used by both the Resource Browser modal
// (Tone 3000 tab) and the Tones page (Tone 3000 tab).

#include "ui/shell/Shell.h"

#include "uiclient/Tone3000.h"
#include "uiclient/Tone3000Audio.h"
#include "uiclient/TonesBrowse.h"

#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace nanoq::ui
{
struct Tone3000AudioSearchState
{
    std::optional<guitarfx::uiclient::tone3000::DecodedSnippetSource> source;
    std::optional<std::pair<guitarfx::uiclient::tone3000::Tone, guitarfx::uiclient::tone3000::Model>> similarTarget;

    // Cached 128-dim Tone2Vec embedding for (sourcePath, startTenth, endTenth) so filter changes
    // re-query POST /models/similar without re-uploading.
    std::string cachedPath;
    int cachedStartTenth = -1;
    int cachedEndTenth = -1;
    std::vector<double> cachedEmbedding;

    std::string gearFilter = "all";
    bool verifiedOnly = false;
    bool busy = false;
    std::string status;
    bool statusError = false;
    int requestSeq = 0;

    std::vector<guitarfx::uiclient::tone3000::SimilarModel> results;
    std::map<std::string, guitarfx::uiclient::tone3000::SimilarModel> matchByToneId;

    [[nodiscard]] bool HasCachedEmbeddingForCurrentSnippet() const;
    void SetDefaultGear(const std::string& gearId);
    void ClearModelTarget();
};

struct Tone3000AudioPanelHost
{
    const Theme& theme;
    Icons& icons;
    UiSession& session;
    std::weak_ptr<bool> alive;
    float width = 560.0f;
    std::function<void(std::function<void(const std::filesystem::path&)>)> pickAudioFile;
    std::function<void(el::rect anchor, std::vector<MenuItem> items, float width)> openDropdown;
    std::function<void()> onStateChanged;
};

/// Whether the app can browse to a recording: not on Android or iOS.
[[nodiscard]] bool OpensAudioFiles();

/// Whether By Audio has a button. Without files it only shows while Find similar, which needs none,
/// has it `open`.
[[nodiscard]] bool OffersTone3000AudioMode(bool open);

/// The tab's modes that are offered while `shown` is up, with their names.
[[nodiscard]] std::vector<std::pair<guitarfx::uiclient::Tone3000Mode, std::string>> OfferedTone3000Modes(
    guitarfx::uiclient::Tone3000Mode shown);

/// The line for a list without matches: `chooseFile`, where there is a file to choose.
[[nodiscard]] std::string Tone3000AudioEmptyText(const Tone3000AudioSearchState& state, std::string chooseFile);

/// Launches a Tone2Vec `POST /models/similar` search seeded by an existing A2 model.
void StartTone3000SimilarModelSearch(const std::shared_ptr<Tone3000AudioSearchState>& state,
                                     const Tone3000AudioPanelHost& host, const guitarfx::uiclient::tone3000::Tone& tone,
                                     const guitarfx::uiclient::tone3000::Model& model);

/// Builds the shared Search by Audio / Similar-to-Model panel widget for either Tone3000 view.
[[nodiscard]] Ptr BuildTone3000AudioPanel(const std::shared_ptr<Tone3000AudioSearchState>& state,
                                          const Tone3000AudioPanelHost& host);

/// Height of the panel built by `BuildTone3000AudioPanel`, so hosts with fixed header slots
/// (Resource Browser modal) can size it cleanly.
[[nodiscard]] float Tone3000AudioPanelHeight(const Tone3000AudioSearchState& state);
} // namespace nanoq::ui
