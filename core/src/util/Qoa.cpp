// Standard QOA (Quite OK Audio) 1.0 encoder & decoder.
// Spec: https://qoaformat.org/qoa-specification.pdf
// Self-contained, sample-exact (zero frame delay), ~3.2 bits/sample (~5x smaller than 16-bit WAV).

#include "util/Qoa.h"

#include "util/FileIO.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <limits>

namespace guitarfx::util
{
namespace
{
constexpr std::uint32_t kQoaMagic = 0x716F6166u; // "qoaf"
constexpr int kMaxChannels = 8;
constexpr int kLmsLen = 4;
constexpr int kSliceLen = 20;
constexpr int kSlicesPerFrame = 256;
constexpr int kFrameLen = kSlicesPerFrame * kSliceLen; // 5120 samples per channel

constexpr std::array<int, 17> kQuantTab = {7, 7, 7, 5, 5, 3, 3, 1, 0, 0, 2, 2, 4, 4, 6, 6, 6};

constexpr std::array<int, 16> kScaleFactorTab = {1,   7,   21,  45,  84,  138,  211,  304,
                                                 421, 562, 731, 928, 1157, 1419, 1715, 2048};

constexpr std::array<int, 16> kReciprocalTab = {65536, 9363, 3121, 1457, 781, 475, 311, 216,
                                                156,   117,  90,   71,   57,  47,  39,  32};

constexpr std::array<std::array<int, 8>, 16> kDequantTab = {{
    {1, -1, 3, -3, 5, -5, 7, -7},
    {5, -5, 18, -18, 32, -32, 49, -49},
    {16, -16, 53, -53, 95, -95, 147, -147},
    {34, -34, 113, -113, 203, -203, 315, -315},
    {63, -63, 210, -210, 378, -378, 588, -588},
    {104, -104, 345, -345, 621, -621, 966, -966},
    {158, -158, 528, -528, 950, -950, 1477, -1477},
    {228, -228, 760, -760, 1368, -1368, 2128, -2128},
    {316, -316, 1053, -1053, 1895, -1895, 2947, -2947},
    {422, -422, 1405, -1405, 2529, -2529, 3934, -3934},
    {548, -548, 1828, -1828, 3290, -3290, 5117, -5117},
    {696, -696, 2320, -2320, 4176, -4176, 6496, -6496},
    {868, -868, 2893, -2893, 5207, -5207, 8099, -8099},
    {1064, -1064, 3548, -3548, 6386, -6386, 9933, -9933},
    {1286, -1286, 4288, -4288, 7718, -7718, 12005, -12005},
    {1536, -1536, 5120, -5120, 9216, -9216, 14336, -14336},
}};

struct LmsState
{
    std::array<int, kLmsLen> history{0, 0, 0, 0};
    std::array<int, kLmsLen> weights{0, 0, -(1 << 13), 1 << 14};

    [[nodiscard]] int Predict() const noexcept
    {
        int prediction = 0;
        for (int i = 0; i < kLmsLen; ++i)
        {
            prediction += weights[static_cast<std::size_t>(i)] * history[static_cast<std::size_t>(i)];
        }
        return prediction >> 13;
    }

    void Update(int sample, int residual) noexcept
    {
        const int delta = residual >> 4;
        for (int i = 0; i < kLmsLen; ++i)
        {
            weights[static_cast<std::size_t>(i)] += history[static_cast<std::size_t>(i)] < 0 ? -delta : delta;
        }
        for (int i = 0; i < kLmsLen - 1; ++i)
        {
            history[static_cast<std::size_t>(i)] = history[static_cast<std::size_t>(i + 1)];
        }
        history[kLmsLen - 1] = sample;
    }
};

[[nodiscard]] int ClampS16(int v) noexcept
{
    return std::clamp(v, -32768, 32767);
}

[[nodiscard]] int QoaDiv(int v, int scalefactor) noexcept
{
    const int reciprocal = kReciprocalTab[static_cast<std::size_t>(scalefactor)];
    int n = (v * reciprocal + (1 << 15)) >> 16;
    n = n + ((v > 0) - (v < 0)) - ((n > 0) - (n < 0));
    return n;
}

[[nodiscard]] std::int16_t FloatToS16(float s) noexcept
{
    if (!std::isfinite(s))
    {
        return 0;
    }
    const float clamped = std::clamp(s, -1.0f, 1.0f);
    return static_cast<std::int16_t>(std::lrintf(clamped * 32767.0f));
}

void WriteU64BE(std::vector<std::uint8_t>& out, std::uint64_t v)
{
    for (int shift = 56; shift >= 0; shift -= 8)
    {
        out.push_back(static_cast<std::uint8_t>((v >> shift) & 0xFFu));
    }
}

[[nodiscard]] std::uint64_t ReadU64BE(const std::uint8_t* p) noexcept
{
    return (static_cast<std::uint64_t>(p[0]) << 56) | (static_cast<std::uint64_t>(p[1]) << 48) |
           (static_cast<std::uint64_t>(p[2]) << 40) | (static_cast<std::uint64_t>(p[3]) << 32) |
           (static_cast<std::uint64_t>(p[4]) << 24) | (static_cast<std::uint64_t>(p[5]) << 16) |
           (static_cast<std::uint64_t>(p[6]) << 8) | static_cast<std::uint64_t>(p[7]);
}

[[nodiscard]] std::size_t FrameSizeBytes(int channels, int numSlices) noexcept
{
    return 8u + static_cast<std::size_t>(channels) * kLmsLen * 4u +
           static_cast<std::size_t>(channels) * static_cast<std::size_t>(numSlices) * 8u;
}
} // namespace

std::vector<std::uint8_t> EncodeStereoQoa(const std::vector<float>& left, const std::vector<float>& right,
                                          int sampleRate)
{
    if (left.empty() || left.size() != right.size() || sampleRate <= 0 || sampleRate > 0xFFFFFF)
    {
        return {};
    }
    if (left.size() > static_cast<std::size_t>(std::numeric_limits<std::uint32_t>::max()))
    {
        return {};
    }

    constexpr int kChannels = 2;
    const std::size_t totalFrames = left.size();
    const std::size_t numQoaFrames = (totalFrames + kFrameLen - 1) / kFrameLen;
    const std::size_t numSlicesTotal = (totalFrames + kSliceLen - 1) / kSliceLen;

    std::vector<std::uint8_t> out;
    out.reserve(8u + numQoaFrames * (8u + kChannels * kLmsLen * 4u) + numSlicesTotal * kChannels * 8u);

    // 8-byte file header: "qoaf" + total samples per channel.
    const std::uint64_t fileHeader = (static_cast<std::uint64_t>(kQoaMagic) << 32) |
                                     static_cast<std::uint64_t>(static_cast<std::uint32_t>(totalFrames));
    WriteU64BE(out, fileHeader);

    std::array<LmsState, kChannels> lms;
    std::array<int, kChannels> prevScalefactor{0, 0};
    const std::array<const std::vector<float>*, kChannels> chPtrs = {&left, &right};

    for (std::size_t frameStart = 0; frameStart < totalFrames; frameStart += kFrameLen)
    {
        const int frameSamples =
            static_cast<int>(std::min<std::size_t>(kFrameLen, totalFrames - frameStart));
        const int numSlices = (frameSamples + kSliceLen - 1) / kSliceLen;
        const std::uint16_t fsize = static_cast<std::uint16_t>(FrameSizeBytes(kChannels, numSlices));

        // 8-byte frame header.
        const std::uint64_t frameHeader = (static_cast<std::uint64_t>(kChannels) << 56) |
                                          (static_cast<std::uint64_t>(sampleRate & 0xFFFFFF) << 32) |
                                          (static_cast<std::uint64_t>(frameSamples & 0xFFFF) << 16) |
                                          static_cast<std::uint64_t>(fsize);
        WriteU64BE(out, frameHeader);

        // Write per-channel LMS state (history then weights, 4 x int16 BE each).
        for (int c = 0; c < kChannels; ++c)
        {
            std::uint64_t historyPack = 0;
            std::uint64_t weightsPack = 0;
            for (int i = 0; i < kLmsLen; ++i)
            {
                historyPack = (historyPack << 16) |
                              static_cast<std::uint16_t>(lms[static_cast<std::size_t>(c)].history[static_cast<std::size_t>(i)]);
                weightsPack = (weightsPack << 16) |
                              static_cast<std::uint16_t>(lms[static_cast<std::size_t>(c)].weights[static_cast<std::size_t>(i)]);
            }
            WriteU64BE(out, historyPack);
            WriteU64BE(out, weightsPack);
        }

        // Encode slices interleaved by channel.
        for (int sliceStart = 0; sliceStart < frameSamples; sliceStart += kSliceLen)
        {
            const int sliceLen = std::min(kSliceLen, frameSamples - sliceStart);
            for (int c = 0; c < kChannels; ++c)
            {
                const auto chIdx = static_cast<std::size_t>(c);
                const auto& src = *chPtrs[chIdx];
                std::array<int, kSliceLen> pcm{};
                for (int i = 0; i < sliceLen; ++i)
                {
                    pcm[static_cast<std::size_t>(i)] =
                        FloatToS16(src[frameStart + static_cast<std::size_t>(sliceStart + i)]);
                }

                std::uint64_t bestRank = std::numeric_limits<std::uint64_t>::max();
                std::uint64_t bestSlice = 0;
                LmsState bestLms = lms[chIdx];
                int bestSf = 0;

                const int startSf = prevScalefactor[chIdx];
                for (int sfi = 0; sfi < 16; ++sfi)
                {
                    const int sf = (sfi + startSf) & 15;
                    LmsState trialLms = lms[chIdx];
                    std::uint64_t slice = static_cast<std::uint64_t>(sf);
                    std::uint64_t currentRank = 0;

                    for (int i = 0; i < sliceLen; ++i)
                    {
                        const int sample = pcm[static_cast<std::size_t>(i)];
                        const int predicted = trialLms.Predict();
                        const int residual = sample - predicted;
                        const int scaled = QoaDiv(residual, sf);
                        const int clamped = std::clamp(scaled, -8, 8);
                        const int quantized = kQuantTab[static_cast<std::size_t>(clamped + 8)];
                        const int dequantized =
                            kDequantTab[static_cast<std::size_t>(sf)][static_cast<std::size_t>(quantized)];
                        const int reconstructed = ClampS16(predicted + dequantized);

                        // Penalize large LMS weights to prevent filter blow-up on sharp transients.
                        const std::int64_t wSumSq =
                            static_cast<std::int64_t>(trialLms.weights[0]) * trialLms.weights[0] +
                            static_cast<std::int64_t>(trialLms.weights[1]) * trialLms.weights[1] +
                            static_cast<std::int64_t>(trialLms.weights[2]) * trialLms.weights[2] +
                            static_cast<std::int64_t>(trialLms.weights[3]) * trialLms.weights[3];
                        const std::int64_t weightsPenalty = std::max<std::int64_t>(0, (wSumSq >> 18) - 0x8FF);

                        const std::int64_t err = static_cast<std::int64_t>(sample) - reconstructed;
                        const std::uint64_t errSq = static_cast<std::uint64_t>(err * err);
                        currentRank += errSq + static_cast<std::uint64_t>(weightsPenalty * weightsPenalty);
                        if (currentRank > bestRank)
                        {
                            break;
                        }

                        trialLms.Update(reconstructed, dequantized);
                        slice = (slice << 3) | static_cast<std::uint64_t>(quantized);
                    }

                    if (currentRank < bestRank)
                    {
                        bestRank = currentRank;
                        bestSlice = slice;
                        bestLms = trialLms;
                        bestSf = sf;
                    }
                }

                prevScalefactor[chIdx] = bestSf;
                lms[chIdx] = bestLms;
                bestSlice <<= static_cast<unsigned>((kSliceLen - sliceLen) * 3);
                WriteU64BE(out, bestSlice);
            }
        }
    }

    return out;
}

bool WriteStereoQoa(const std::filesystem::path& path, const std::vector<float>& left, const std::vector<float>& right,
                    int sampleRate)
{
    const auto bytes = EncodeStereoQoa(left, right, sampleRate);
    if (bytes.empty())
    {
        return false;
    }
    try
    {
        if (path.has_parent_path())
        {
            std::filesystem::create_directories(path.parent_path());
        }
        return WriteFileAtomic(path, bytes);
    }
    catch (...)
    {
        return false;
    }
}

std::optional<DecodedQoa> DecodeQoa(const std::vector<std::uint8_t>& bytes)
{
    if (bytes.size() < 16u)
    {
        return std::nullopt;
    }

    const std::uint64_t fileHeader = ReadU64BE(bytes.data());
    if (static_cast<std::uint32_t>(fileHeader >> 32) != kQoaMagic)
    {
        return std::nullopt;
    }
    const std::size_t totalSamples = static_cast<std::size_t>(fileHeader & 0xFFFFFFFFu);
    if (totalSamples == 0)
    {
        return std::nullopt;
    }

    // Peek first frame header to discover channel count & sample rate.
    const std::uint64_t firstFrame = ReadU64BE(bytes.data() + 8);
    const int channels = static_cast<int>((firstFrame >> 56) & 0xFFu);
    const int sampleRate = static_cast<int>((firstFrame >> 32) & 0xFFFFFFu);
    if (channels <= 0 || channels > kMaxChannels || sampleRate <= 0)
    {
        return std::nullopt;
    }

    DecodedQoa out;
    out.channels = channels;
    out.sampleRate = sampleRate;
    out.channelSamples.resize(static_cast<std::size_t>(channels));
    for (int c = 0; c < channels; ++c)
    {
        out.channelSamples[static_cast<std::size_t>(c)].reserve(totalSamples);
    }

    std::size_t pos = 8;
    std::array<LmsState, kMaxChannels> lms;
    constexpr float kInv32768 = 1.0f / 32768.0f;

    while (pos + 8 <= bytes.size() && out.channelSamples[0].size() < totalSamples)
    {
        const std::uint64_t frameHeader = ReadU64BE(bytes.data() + pos);
        pos += 8;

        const int fChannels = static_cast<int>((frameHeader >> 56) & 0xFFu);
        const int fSamples = static_cast<int>((frameHeader >> 16) & 0xFFFFu);
        const int fSize = static_cast<int>(frameHeader & 0xFFFFu);

        if (fChannels != channels || fSamples <= 0 || fSamples > kFrameLen)
        {
            return std::nullopt;
        }
        const int numSlices = (fSamples + kSliceLen - 1) / kSliceLen;
        const std::size_t expectedSize = FrameSizeBytes(channels, numSlices);
        if (static_cast<std::size_t>(fSize) != expectedSize || pos + (expectedSize - 8u) > bytes.size())
        {
            return std::nullopt;
        }

        for (int c = 0; c < channels; ++c)
        {
            const std::uint64_t historyPack = ReadU64BE(bytes.data() + pos);
            const std::uint64_t weightsPack = ReadU64BE(bytes.data() + pos + 8);
            pos += 16;

            for (int i = 0; i < kLmsLen; ++i)
            {
                const unsigned shift = static_cast<unsigned>((kLmsLen - 1 - i) * 16);
                lms[static_cast<std::size_t>(c)].history[static_cast<std::size_t>(i)] =
                    static_cast<std::int16_t>((historyPack >> shift) & 0xFFFFu);
                lms[static_cast<std::size_t>(c)].weights[static_cast<std::size_t>(i)] =
                    static_cast<std::int16_t>((weightsPack >> shift) & 0xFFFFu);
            }
        }

        for (int sliceStart = 0; sliceStart < fSamples; sliceStart += kSliceLen)
        {
            const int sliceLen = std::min(kSliceLen, fSamples - sliceStart);
            for (int c = 0; c < channels; ++c)
            {
                const auto chIdx = static_cast<std::size_t>(c);
                std::uint64_t slice = ReadU64BE(bytes.data() + pos);
                pos += 8;

                const int sf = static_cast<int>((slice >> 60) & 0xFu);
                auto& dst = out.channelSamples[chIdx];
                for (int i = 0; i < sliceLen; ++i)
                {
                    const int quantized = static_cast<int>((slice >> static_cast<unsigned>(57 - i * 3)) & 0x7u);
                    const int predicted = lms[chIdx].Predict();
                    const int dequantized =
                        kDequantTab[static_cast<std::size_t>(sf)][static_cast<std::size_t>(quantized)];
                    const int reconstructed = ClampS16(predicted + dequantized);
                    lms[chIdx].Update(reconstructed, dequantized);
                    if (dst.size() < totalSamples)
                    {
                        dst.push_back(static_cast<float>(reconstructed) * kInv32768);
                    }
                }
            }
        }
    }

    if (out.channelSamples[0].size() != totalSamples)
    {
        return std::nullopt;
    }

    return out;
}
} // namespace guitarfx::util
