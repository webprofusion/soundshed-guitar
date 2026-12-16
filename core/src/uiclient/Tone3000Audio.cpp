#include "uiclient/Tone3000Audio.h"

#include "dsp/FiniteCheck.h"
#include "i18n/Strings.h"
#include "uiclient/Tone3000.h"
#include "util/AudioDecoder.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cmath>
#include <cstdint>

namespace guitarfx::uiclient::tone3000
{
const std::vector<Tone2VecGearFilter>& Tone2VecGearFilters()
{
    static const std::vector<Tone2VecGearFilter> kFilters = {
        {"all", Tr("tone3000.allNamGear"), ""},
        {"amp", Tr("common.amps"), "amp"},
        {"amp-cab", Tr("tone3000.fullRigsAmpCab"), "amp-cab"},
        {"pedal", Tr("common.pedalsFx"), "pedal"},
        {"outboard", Tr("tone3000.preampsOutboard"), "outboard"},
    };
    return kFilters;
}

const Tone2VecGearFilter& Tone2VecGearFilterById(const std::string& id)
{
    const std::string normalized = id == "full-rig" ? "amp-cab" : (id == "preamp" ? "outboard" : id);

    for (const auto& entry : Tone2VecGearFilters())
    {
        if (normalized == entry.id)
        {
            return entry;
        }
    }

    return Tone2VecGearFilters().front();
}

std::vector<std::string> MapTone2VecGearFilterToApi(const std::string& filterId)
{
    const auto& entry = Tone2VecGearFilterById(filterId);

    if (entry.apiGear[0] == '\0')
    {
        return {};
    }

    return {entry.apiGear};
}

std::vector<float> ComputePeakTrace(const std::vector<float>& samples, std::size_t bins)
{
    if (samples.empty() || bins == 0)
    {
        return {};
    }

    const std::size_t count = std::min(bins, samples.size());
    std::vector<float> peaks(count, 0.0f);
    const double step = static_cast<double>(samples.size()) / static_cast<double>(count);
    float globalMax = 0.0f;

    for (std::size_t i = 0; i < count; ++i)
    {
        const auto start = static_cast<std::size_t>(std::floor(static_cast<double>(i) * step));
        const auto end =
            std::max(start + 1,
                     std::min(samples.size(), static_cast<std::size_t>(std::floor(static_cast<double>(i + 1) * step))));
        float maxAbs = 0.0f;

        for (std::size_t j = start; j < end; ++j)
        {
            const float absVal = std::fabs(samples[j]);

            if (absVal > maxAbs)
            {
                maxAbs = absVal;
            }
        }

        peaks[i] = maxAbs;

        if (maxAbs > globalMax)
        {
            globalMax = maxAbs;
        }
    }

    if (globalMax > 0.0f)
    {
        const float inv = 1.0f / globalMax;

        for (float& p : peaks)
        {
            p = std::min(1.0f, p * inv);
        }
    }

    return peaks;
}

float ComputeRms(const std::vector<float>& samples)
{
    if (samples.empty())
    {
        return 0.0f;
    }

    double sumSq = 0.0;

    for (const float v : samples)
    {
        const double d = guitarfx::IsFinite(v) ? static_cast<double>(v) : 0.0;
        sumSq += d * d;
    }

    return static_cast<float>(std::sqrt(sumSq / static_cast<double>(samples.size())));
}

std::pair<double, double> PickInitialSnippetRange(double durationSec, const std::vector<float>& monoSamples,
                                                  int sampleRate)
{
    if (!guitarfx::IsFinite(durationSec) || durationSec <= 0.0)
    {
        return {0.0, 0.0};
    }

    const double targetLen = std::min(durationSec, kTone2VecDefaultSnippetSeconds);

    if (durationSec <= kTone2VecDefaultSnippetSeconds + 0.5 || monoSamples.empty() || sampleRate <= 0)
    {
        return {0.0, std::min(durationSec, kTone2VecMaxSeconds)};
    }

    const std::size_t blockSamples = std::max<std::size_t>(1, static_cast<std::size_t>(sampleRate / 2));
    const std::size_t blockCount = monoSamples.size() / blockSamples;

    if (blockCount <= 1)
    {
        return {0.0, targetLen};
    }

    const std::size_t windowBlocks = std::max<std::size_t>(1, static_cast<std::size_t>(std::lround(targetLen / 0.5)));
    std::vector<double> blockEnergy(blockCount, 0.0);

    for (std::size_t b = 0; b < blockCount; ++b)
    {
        const std::size_t offset = b * blockSamples;
        double sumSq = 0.0;

        for (std::size_t i = 0; i < blockSamples; ++i)
        {
            const double s = static_cast<double>(monoSamples[offset + i]);
            sumSq += s * s;
        }

        blockEnergy[b] = sumSq / static_cast<double>(blockSamples);
    }

    std::size_t bestStartBlock = 0;
    double bestSum = -1.0;
    double running = 0.0;

    for (std::size_t b = 0; b < blockCount; ++b)
    {
        running += blockEnergy[b];

        if (b >= windowBlocks)
        {
            running -= blockEnergy[b - windowBlocks];
        }

        if (b >= windowBlocks - 1 && running > bestSum)
        {
            bestSum = running;
            bestStartBlock = b - windowBlocks + 1;
        }
    }

    const double startSec =
        std::clamp(static_cast<double>(bestStartBlock) * 0.5, 0.0, std::max(0.0, durationSec - targetLen));
    return {startSec, std::min(durationSec, startSec + targetLen)};
}

std::optional<DecodedSnippetSource> LoadAudioFileForTone2Vec(const std::filesystem::path& path, std::string& error)
{
    error.clear();
    const std::vector<std::uint8_t> bytes = util::ReadFileBytes(path);

    if (bytes.empty())
    {
        error = Tr("tone3000.couldNotReadAudioFile");
        return std::nullopt;
    }

    const auto decoded = util::DecodeAudioBytes(bytes);

    if (!decoded || decoded->channelSamples.empty() || decoded->sampleRate <= 0.0 ||
        decoded->channelSamples.front().empty())
    {
        error = Tr("tone3000.couldNotDecodeAudioFileChoose");
        return std::nullopt;
    }

    const std::size_t frames = decoded->channelSamples.front().size();
    const std::size_t numChannels = decoded->channelSamples.size();
    std::vector<float> mono(frames, 0.0f);
    const double invChannels = 1.0 / static_cast<double>(numChannels);

    for (std::size_t ch = 0; ch < numChannels; ++ch)
    {
        const auto& src = decoded->channelSamples[ch];
        const std::size_t n = std::min(frames, src.size());

        for (std::size_t i = 0; i < n; ++i)
        {
            mono[i] += static_cast<float>(src[i] * invChannels);
        }
    }

    DecodedSnippetSource out;
    out.path = util::PathToUtf8(path);
    out.fileName = util::PathToUtf8(path.filename());
    out.sampleRate = static_cast<int>(std::lround(decoded->sampleRate));
    out.channels = static_cast<int>(numChannels);
    out.durationSec = static_cast<double>(frames) / decoded->sampleRate;
    out.peaks = ComputePeakTrace(mono, kTone2VecWaveformBins);
    const auto [startSec, endSec] = PickInitialSnippetRange(out.durationSec, mono, out.sampleRate);
    out.startSec = startSec;
    out.endSec = endSec;
    out.monoSamples = std::move(mono);
    return out;
}

std::string BuildTone2VecSnippetWav(const DecodedSnippetSource& source, double startSec, double endSec,
                                    std::string& error)
{
    error.clear();

    if (source.monoSamples.empty() || source.sampleRate <= 0 || source.durationSec <= 0.0)
    {
        error = Tr("tone3000.noAudioFileLoaded");
        return {};
    }

    const double clampedStart = std::clamp(startSec, 0.0, source.durationSec);
    const double clampedEnd = std::clamp(endSec, clampedStart, source.durationSec);
    const double span = clampedEnd - clampedStart;

    if (span < kTone2VecMinSeconds - 0.01)
    {
        error = Tr("tone3000.selectASnippetOfAt");
        return {};
    }

    if (span > kTone2VecMaxSeconds + 0.01)
    {
        error = Tr("tone3000.selectASnippetOfAtMost");
        return {};
    }

    const auto startIdx =
        std::min(source.monoSamples.size(), static_cast<std::size_t>(std::floor(clampedStart * source.sampleRate)));
    const auto endIdx =
        std::min(source.monoSamples.size(), static_cast<std::size_t>(std::ceil(clampedEnd * source.sampleRate)));

    if (endIdx <= startIdx)
    {
        error = Tr("tone3000.selectedAudioSnippetIsEmpty");
        return {};
    }

    std::vector<float> mono48k;

    if (source.sampleRate == kTone2VecSampleRate)
    {
        mono48k.assign(source.monoSamples.begin() + static_cast<std::ptrdiff_t>(startIdx),
                       source.monoSamples.begin() + static_cast<std::ptrdiff_t>(endIdx));
    }
    else
    {
        util::DecodedWav sliceWav;
        sliceWav.sampleRate = static_cast<double>(source.sampleRate);
        sliceWav.channels = 1;
        sliceWav.bitsPerSample = 24;
        sliceWav.channelSamples.resize(1);
        auto& dst = sliceWav.channelSamples.front();
        dst.reserve(endIdx - startIdx);

        for (std::size_t i = startIdx; i < endIdx; ++i)
        {
            dst.push_back(static_cast<double>(source.monoSamples[i]));
        }

        const auto resampled = util::ConvertToSampleRate(sliceWav, static_cast<double>(kTone2VecSampleRate));

        if (resampled.empty() || resampled.front().empty())
        {
            error = Tr("tone3000.couldNotResampleAudioSnippet");
            return {};
        }

        mono48k = resampled.front();
    }

    if (ComputeRms(mono48k) < kTone2VecSilenceRmsThreshold)
    {
        error = Tr("tone3000.theSelectedSnippetAppearsToBe");
        return {};
    }

    const auto wavBytes = util::EncodeMono24BitWav(mono48k, kTone2VecSampleRate);

    if (wavBytes.empty())
    {
        error = Tr("tone3000.couldNotEncode24Bit");
        return {};
    }

    return std::string(reinterpret_cast<const char*>(wavBytes.data()), wavBytes.size());
}

std::optional<AudioEmbedding> ParseAudioEmbedding(const nlohmann::json& body)
{
    if (!body.is_object())
    {
        return std::nullopt;
    }

    const auto vecIt = body.find("embedding");

    if (vecIt == body.end() || !vecIt->is_array() || vecIt->empty())
    {
        return std::nullopt;
    }

    AudioEmbedding out;

    if (const auto it = body.find("model"); it != body.end() && it->is_string())
    {
        out.model = it->get<std::string>();
    }

    if (const auto it = body.find("metric"); it != body.end() && it->is_string())
    {
        out.metric = it->get<std::string>();
    }

    if (const auto it = body.find("dimensions"); it != body.end() && it->is_number())
    {
        out.dimensions = it->get<int>();
    }
    else
    {
        out.dimensions = static_cast<int>(vecIt->size());
    }

    out.paired = body.contains("paired") && body["paired"].is_boolean() && body["paired"].get<bool>();

    if (const auto secIt = body.find("seconds"); secIt != body.end() && secIt->is_number())
    {
        out.seconds = secIt->get<double>();
    }

    out.embedding.reserve(vecIt->size());

    for (const auto& entry : *vecIt)
    {
        if (!entry.is_number())
        {
            return std::nullopt;
        }

        out.embedding.push_back(entry.get<double>());
    }

    return out;
}

std::string FormatSimilarityPercent(double similarity)
{
    if (!guitarfx::IsFinite(similarity))
    {
        return {};
    }

    const int pct = std::clamp(static_cast<int>(std::lround(similarity * 100.0)), 0, 100);
    return Tr("tone3000.match2", {{"pct", pct}});
}
} // namespace guitarfx::uiclient::tone3000
