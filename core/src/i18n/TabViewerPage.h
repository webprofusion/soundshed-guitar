#pragma once

/**
 * TabViewerPage.h - The page Nano Q and Rune show their tablature in, for the web views that host it.
 *
 * The page is core/ui/ts/practiceTool/tab/nativeViewer.ts, built to tabViewer.js beside alphaTab
 * (core/ui/dist/vendor/alphatab). It makes its own content: this is the shell that loads it, and
 * the strings it shows. The commands it takes and the messages it sends are described there.
 */

#include "i18n/Strings.h"

#include <filesystem>
#include <string>

#include <nlohmann/json.hpp>

namespace guitarfx
{
/// Whether `folder` holds everything the page loads.
inline bool IsTabViewerFolder(const std::filesystem::path& folder)
{
    std::error_code ec;
    return std::filesystem::is_regular_file(folder / "alphaTab.min.js", ec) &&
           std::filesystem::is_regular_file(folder / "tabViewer.js", ec);
}

/// The page, with its scripts loaded from `assetBase` (an address ending in "/").
inline std::string TabViewerHtml(const std::string& assetBase)
{
    return "<!doctype html><html><head><meta charset=\"utf-8\"></head><body><script src=\"" + assetBase +
           "alphaTab.min.js\"></script><script src=\"" + assetBase + "tabViewer.js\"></script></body></html>";
}

/// The call that gives the page a command.
inline std::string TabViewerCall(const nlohmann::json& command)
{
    return "window.soundshedTab(" + command.dump(-1, ' ', true, nlohmann::json::error_handler_t::replace) + ");";
}

/// The strings the page shows, by key, for its "load" command.
inline nlohmann::json TabViewerTexts()
{
    nlohmann::json texts = nlohmann::json::object();

    for (const char* key : {"common.remove",
                            "jam.10Ms",
                            "jam.10Ms2",
                            "jam.clearAll",
                            "jam.editSync",
                            "jam.markWhereBarsStartIn",
                            "jam.moveEverySyncPoint10",
                            "jam.moveEverySyncPoint10Ms",
                            "jam.removeTheSyncPointOn",
                            "jam.shiftAll",
                            "jam.shortcutT",
                            "practice.at",
                            "practice.audio",
                            "practice.audioBack",
                            "practice.audioOn",
                            "practice.bar",
                            "practice.clickTheBarToSync",
                            "practice.loadABackingTrackToPlay",
                            "practice.moveTheAudioBack",
                            "practice.moveTheAudioOn",
                            "practice.nextNote",
                            "practice.notSyncedYetTheCursor",
                            "practice.noteOfBar",
                            "practice.playAndPressTOr",
                            "practice.previousNote",
                            "practice.syncHere",
                            "practice.syncPointsSet",
                            "practice.syncTargetHere",
                            "practice.theBackingTrack",
                            "practice.theCursorFollowsClickA",
                            "practice.theFileCouldNotBe",
                            "practice.time",
                            "practice.track"})
    {
        texts[key] = Tr(key);
    }

    return texts;
}
} // namespace guitarfx
