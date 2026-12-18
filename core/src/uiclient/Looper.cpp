/**
 * Looper.cpp - The words and the waveform mix for the looper strip.
 */

#include "uiclient/Looper.h"

#include "i18n/Strings.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <map>

namespace guitarfx::uiclient
{
namespace
{
std::string Clock(double seconds)
{
    const auto totalTenths = static_cast<long long>(std::llround(std::max(0.0, seconds) * 10.0));
    const long long minutes = totalTenths / 600;
    const double rem = static_cast<double>(totalTenths % 600) / 10.0;
    char text[24];
    std::snprintf(text, sizeof(text), "%lld:%04.1f", minutes, rem);
    return text;
}
} // namespace

std::string LooperMainButtonLabel(const std::string& state)
{
    if (state == "countIn" || state == "armed")
    {
        return Tr("looper.recNow");
    }

    if (state == "recording" || state == "stopped" || state == "overdubbing")
    {
        return Tr("common.play");
    }

    if (state == "playing")
    {
        return Tr("looper.dub");
    }

    if (state == "overdubArmed")
    {
        return Tr("looper.dubNow");
    }

    return Tr("common.rec");
}

std::string LooperStatusLabel(const std::string& state)
{
    static const std::map<std::string, std::string> kLabels{{"empty", Tr("common.ready")},
                                                            {"countIn", Tr("common.countIn")},
                                                            {"armed", Tr("looper.playToStart")},
                                                            {"recording", Tr("looper.recording")},
                                                            {"playing", Tr("common.playing2")},
                                                            {"overdubArmed", Tr("looper.playToOverdub")},
                                                            {"overdubbing", Tr("looper.overdubbing")},
                                                            {"stopped", Tr("common.stopped")}};
    const auto it = kLabels.find(state);
    return it != kLabels.end() ? it->second : std::string(Tr("common.ready"));
}

std::string LooperStatusText(const LooperState& looper)
{
    if (looper.addingRiffs > 0 && !LooperTaking(looper.state))
    {
        return Tr("looper.addingRiff",
                  {{"progress", static_cast<int>(std::lround(looper.addingRiffProgress * 100.0))}});
    }

    return LooperStatusLabel(looper.state);
}

std::string LooperTimeText(const LooperState& looper, double positionSec)
{
    // The first take has no loop to sit in yet: how long it has run is all there is to show.
    if (looper.lengthSec <= 0.0)
    {
        return looper.state == "recording" ? Clock(looper.recordedSec) : Clock(0.0);
    }

    return Clock(positionSec) + " / " + Clock(looper.lengthSec);
}

std::string LooperBarText(const LooperState& looper)
{
    const std::string layers = Tr("looper.layers2", {{"count", looper.layerCount}});

    if (looper.bars > 0 && looper.barIndex > 0)
    {
        return Tr("looper.barOf2", {{"barIndex", looper.barIndex}, {"bars", looper.bars}, {"layers", layers}});
    }

    return layers;
}

std::string LooperNoticeText(const std::string& notice)
{
    const auto& notices = shared::kLooperNotices;
    const auto it =
        std::find_if(notices.begin(), notices.end(), [&notice](const auto& known) { return notice == known.code; });
    return it != notices.end() ? TrText(it->text) : "";
}

bool LooperTaking(const std::string& state)
{
    return state == "countIn" || state == "armed" || state == "recording" || state == "overdubArmed" ||
           state == "overdubbing";
}

std::vector<float> LooperMixPeaks(const LooperState& looper)
{
    constexpr std::size_t kBuckets = 256;
    const bool anySolo =
        std::any_of(looper.layers.begin(), looper.layers.end(), [](const LooperLayer& l) { return l.solo; });
    bool anyAudiblePeaks = false;

    for (const auto& layer : looper.layers)
    {
        if (!layer.recording && !layer.muted && (!anySolo || layer.solo) &&
            (!layer.peaksL.empty() || !layer.peaksR.empty()))
        {
            anyAudiblePeaks = true;
            break;
        }
    }

    if (!anyAudiblePeaks)
    {
        return {};
    }

    std::vector<float> sum(kBuckets, 0.0f);

    for (const auto& layer : looper.layers)
    {
        if (layer.recording || layer.muted || (anySolo && !layer.solo))
        {
            continue;
        }

        for (std::size_t b = 0; b < kBuckets; ++b)
        {
            const float left = b < layer.peaksL.size() ? layer.peaksL[b] : 0.0f;
            const float right = b < layer.peaksR.size() ? layer.peaksR[b] : 0.0f;
            sum[b] += std::max(left, right) * static_cast<float>(layer.level);
        }
    }

    // Scaled to the loudest moment, so a stack of layers does not fill the strip solid.
    const float loudest = std::max(1.0f, *std::max_element(sum.begin(), sum.end()));

    for (auto& v : sum)
    {
        v /= loudest;
    }

    return sum;
}

double LooperPositionNow(const LooperState& looper, double nowSeconds)
{
    if (!looper.playing || looper.lengthSec <= 0.0)
    {
        return looper.positionSec;
    }

    const double moved = looper.positionSec + std::max(0.0, nowSeconds - looper.positionAt);
    return std::fmod(moved, looper.lengthSec);
}

float LooperLayerHue(const LooperLayer& layer)
{
    return static_cast<float>((layer.order * 67) % 360);
}
} // namespace guitarfx::uiclient
