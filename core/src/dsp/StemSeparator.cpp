#include "dsp/StemSeparator.h"

#include "dsp/StemSegmentRunner.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"
#include "util/Qoa.h"
#include "util/Sha256.h"
#include "util/SystemMemory.h"
#include "util/Wav.h"

#ifdef GUITARFX_ENABLE_STEM_SEPARATION
    #include "model.hpp"
#endif

#include <algorithm>
#include <cmath>
#include <fstream>
#include <sstream>
#include <thread>

#ifdef _WIN32
    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #ifndef WIN32_LEAN_AND_MEAN
        #define WIN32_LEAN_AND_MEAN
    #endif
    #include <windows.h>
#endif

namespace guitarfx
{
namespace
{
constexpr double kDemucsSampleRate = 44100.0;
constexpr double kPi = 3.14159265358979323846;

std::string PathForCStdio(const std::filesystem::path& path)
{
#ifdef _WIN32
    const std::wstring wide = path.wstring();
    const DWORD needed = GetShortPathNameW(wide.c_str(), nullptr, 0);

    if (needed > 0)
    {
        std::wstring shortWide(needed, L'\0');
        const DWORD written = GetShortPathNameW(wide.c_str(), shortWide.data(), needed);

        if (written > 0 && written < needed)
        {
            shortWide.resize(written);
            std::string ascii;
            ascii.reserve(shortWide.size());

            for (wchar_t ch : shortWide)
            {
                ascii.push_back(static_cast<char>(ch));
            }

            return ascii;
        }
    }

#endif
    return util::PathToUtf8(path);
}

/// Fast, clean 8-tap Lanczos windowed-sinc resampler for offline stereo stems.
std::vector<float> ResampleMono(const std::vector<float>& input, double srcRate, double dstRate,
                                std::size_t targetFrames)
{
    if (input.empty() || targetFrames == 0)
    {
        return {};
    }

    if (std::abs(srcRate - dstRate) < 1.0 && input.size() == targetFrames)
    {
        return input;
    }

    std::vector<float> output(targetFrames, 0.0f);
    const double ratio = srcRate / dstRate;
    const double cutoff = std::min(1.0, dstRate / srcRate);
    constexpr int kRadius = 6;
    const int srcLen = static_cast<int>(input.size());

    for (std::size_t i = 0; i < targetFrames; ++i)
    {
        const double center = static_cast<double>(i) * ratio;
        const int centerIdx = static_cast<int>(std::floor(center));
        const int start = std::max(0, centerIdx - kRadius + 1);
        const int end = std::min(srcLen - 1, centerIdx + kRadius);

        double sum = 0.0;
        double weightSum = 0.0;

        for (int j = start; j <= end; ++j)
        {
            const double x = (center - static_cast<double>(j)) * cutoff;
            const double ax = std::abs(x);
            double w = 0.0;

            if (ax < 1.0e-7)
            {
                w = 1.0;
            }
            else if (ax < static_cast<double>(kRadius))
            {
                const double pix = kPi * x;
                const double pixA = pix / static_cast<double>(kRadius);
                w = (std::sin(pix) / pix) * (std::sin(pixA) / pixA);
            }

            sum += static_cast<double>(input[static_cast<std::size_t>(j)]) * w;
            weightSum += w;
        }

        output[i] = weightSum > 1.0e-9 ? static_cast<float>(sum / weightSum) : 0.0f;
    }

    return output;
}

std::string LowerHex(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

#ifdef GUITARFX_ENABLE_STEM_SEPARATION
/// The network's buffers for one thread. The weights are shared, and only read.
class DemucsWorker final : public StemSegmentWorker
{
  public:
    explicit DemucsWorker(const demucscpp::demucs_model& model)
        : mModel(model), mBuffers(2, static_cast<int>(kStemSegmentFrames), kStemCount),
          mStft(mBuffers.padded_segment_samples)
    {
    }

    void Process(const std::vector<float>& left, const std::vector<float>& right,
                 const std::function<void(float)>& onProgress, StemSet& out) override
    {
        for (std::size_t i = 0; i < kStemSegmentFrames; ++i)
        {
            mBuffers.mix(0, static_cast<Eigen::Index>(i)) = left[i];
            mBuffers.mix(1, static_cast<Eigen::Index>(i)) = right[i];
        }

        demucscpp::model_inference(
            mModel, mBuffers, mStft, [&onProgress](float done, const std::string&) { onProgress(done); }, 0.0f, 1.0f);

        for (int s = 0; s < kStemCount; ++s)
        {
            auto& stem = out[static_cast<std::size_t>(s)];

            for (std::size_t i = 0; i < kStemSegmentFrames; ++i)
            {
                stem.left[i] = mBuffers.targets_out(s, 0, static_cast<Eigen::Index>(i));
                stem.right[i] = mBuffers.targets_out(s, 1, static_cast<Eigen::Index>(i));
            }
        }
    }

  private:
    const demucscpp::demucs_model& mModel;
    demucscpp::demucs_segment_buffers mBuffers;
    demucscpp::stft_buffers mStft;
};
#endif
} // namespace

const char* StemIdKey(int index) noexcept
{
    switch (index)
    {
    case 0:
        return "drums";
    case 1:
        return "bass";
    case 2:
        return "other";
    case 3:
        return "vocals";
    case 4:
        return "guitar";
    case 5:
        return "piano";
    default:
        return "";
    }
}

const char* StemDisplayName(int index) noexcept
{
    switch (index)
    {
    case 0:
        return "Drums";
    case 1:
        return "Bass";
    case 2:
        return "Other";
    case 3:
        return "Vocals";
    case 4:
        return "Guitar";
    case 5:
        return "Piano";
    default:
        return "";
    }
}

int StemIndexFromKey(const std::string& key) noexcept
{
    for (int i = 0; i < kStemCount; ++i)
    {
        if (key == StemIdKey(i))
        {
            return i;
        }
    }

    return -1;
}

bool StemSeparator::IsEngineAvailable() noexcept
{
#ifdef GUITARFX_ENABLE_STEM_SEPARATION
    return true;
#else
    return false;
#endif
}

std::filesystem::path StemSeparator::ModelPath(const std::filesystem::path& userDataRoot)
{
    return userDataRoot / "models" / "stems" / StemModelInfo::kModelFileName;
}

bool StemSeparator::IsModelDownloaded(const std::filesystem::path& userDataRoot)
{
    if (userDataRoot.empty())
    {
        return false;
    }

    std::error_code ec;
    const auto path = ModelPath(userDataRoot);

    if (!std::filesystem::is_regular_file(path, ec))
    {
        return false;
    }

    const auto size = std::filesystem::file_size(path, ec);
    return !ec && size == StemModelInfo::kModelBytes;
}

bool StemSeparator::EnsureModelDownloaded(const std::filesystem::path& userDataRoot, net::CancelToken& cancel,
                                          const ProgressFn& onProgress, std::string& outError)
{
    if (IsModelDownloaded(userDataRoot))
    {
        return true;
    }

    if (userDataRoot.empty())
    {
        outError = "User data directory is not configured.";
        return false;
    }

    const auto destPath = ModelPath(userDataRoot);
    const auto partPath = std::filesystem::path(destPath.wstring() + L".part");

    std::error_code ec;
    std::filesystem::create_directories(destPath.parent_path(), ec);

    if (ec)
    {
        outError = "Failed to create stem model directory: " + ec.message();
        return false;
    }

    std::ofstream out(partPath, std::ios::binary | std::ios::trunc);

    if (!out)
    {
        outError = "Failed to open temporary model file for writing.";
        return false;
    }

    if (onProgress)
    {
        onProgress(0.0f, "Downloading stem separation model (~55 MB)...");
    }

    auto transport = net::MakePlatformTransport();
    net::HttpRequest req;
    req.method = "GET";
    req.url = StemModelInfo::kModelUrl;
    req.timeoutMs = 120000;

    std::uint64_t received = 0;
    float lastReported = -1.0f;
    bool writeFailed = false;

    req.onChunk = [&](const void* data, std::size_t size, std::uint64_t totalBytes) -> bool {
        if (cancel.IsCancelled())
        {
            return false;
        }

        out.write(static_cast<const char*>(data), static_cast<std::streamsize>(size));

        if (!out)
        {
            writeFailed = true;
            return false;
        }

        received += size;
        const std::uint64_t denom = totalBytes > 0 ? totalBytes : StemModelInfo::kModelBytes;
        const float frac = std::clamp(static_cast<float>(received) / static_cast<float>(denom), 0.0f, 0.99f);

        if (onProgress && (frac - lastReported >= 0.01f || lastReported < 0.0f))
        {
            lastReported = frac;
            const double mb = static_cast<double>(received) / (1024.0 * 1024.0);
            const double totalMb = static_cast<double>(denom) / (1024.0 * 1024.0);
            std::ostringstream msg;
            msg.precision(1);
            msg << std::fixed << "Downloading stem model (" << mb << " / " << totalMb << " MB)...";
            onProgress(frac, msg.str());
        }

        return true;
    };

    const auto response = transport->Perform(req, cancel);
    out.close();

    if (response.cancelled || cancel.IsCancelled())
    {
        std::filesystem::remove(partPath, ec);
        outError = "Model download cancelled.";
        return false;
    }

    if (writeFailed)
    {
        std::filesystem::remove(partPath, ec);
        outError = "Failed writing stem model to disk (check free space).";
        return false;
    }

    if (response.status < 200 || response.status >= 300)
    {
        std::filesystem::remove(partPath, ec);
        outError = response.error.empty()
                       ? ("Failed to download stem model (HTTP " + std::to_string(response.status) + ").")
                       : ("Failed to download stem model: " + response.error);
        return false;
    }

    // Some transports (e.g. non-streaming fallbacks) populate response.body instead of calling onChunk.
    if (received == 0 && !response.body.empty())
    {
        std::ofstream fallbackOut(partPath, std::ios::binary | std::ios::trunc);
        fallbackOut.write(response.body.data(), static_cast<std::streamsize>(response.body.size()));
        fallbackOut.close();
        received = response.body.size();
    }

    if (onProgress)
    {
        onProgress(0.99f, "Verifying stem model checksum...");
    }

    std::vector<std::uint8_t> downloadedBytes = util::ReadFileBytes(partPath);

    if (downloadedBytes.empty())
    {
        std::filesystem::remove(partPath, ec);
        outError = "Failed to read downloaded stem model for verification.";
        return false;
    }

    const std::string hashHex = util::Sha256Hex(downloadedBytes);
    downloadedBytes.clear();
    downloadedBytes.shrink_to_fit();

    if (LowerHex(hashHex) != StemModelInfo::kModelSha256)
    {
        std::filesystem::remove(partPath, ec);
        outError = "Downloaded stem model checksum mismatch. Please retry.";
        return false;
    }

    std::filesystem::rename(partPath, destPath, ec);

    if (ec)
    {
        // On Windows, rename may fail if destPath exists; remove and retry.
        std::filesystem::remove(destPath, ec);
        ec.clear();
        std::filesystem::rename(partPath, destPath, ec);

        if (ec)
        {
            std::filesystem::remove(partPath, ec);
            outError = "Failed to finalize stem model file: " + ec.message();
            return false;
        }
    }

    if (onProgress)
    {
        onProgress(1.0f, "Stem model ready.");
    }

    return true;
}

std::filesystem::path StemSeparator::TrackCacheDir(const std::filesystem::path& userDataRoot,
                                                   const std::string& trackHashHex)
{
    return userDataRoot / "cache" / "stems" / trackHashHex;
}

bool StemSeparator::HasCachedStems(const std::filesystem::path& userDataRoot, const std::string& trackHashHex)
{
    if (userDataRoot.empty() || trackHashHex.empty())
    {
        return false;
    }

    std::error_code ec;
    const auto dir = TrackCacheDir(userDataRoot, trackHashHex);

    if (!std::filesystem::is_regular_file(dir / "complete.txt", ec))
    {
        return false;
    }

    for (int i = 0; i < kStemCount; ++i)
    {
        const std::string key = StemIdKey(i);
        const bool hasQoa = std::filesystem::is_regular_file(dir / (key + ".qoa"), ec);
        const bool hasWav = !hasQoa && std::filesystem::is_regular_file(dir / (key + ".wav"), ec);

        if (!hasQoa && !hasWav)
        {
            return false;
        }
    }

    return true;
}

bool StemSeparator::LoadCachedStems(const std::filesystem::path& userDataRoot, const std::string& trackHashHex,
                                    double targetSampleRate, std::size_t expectedFrames, SeparatedStems& outStems,
                                    std::string& outError)
{
    if (!HasCachedStems(userDataRoot, trackHashHex))
    {
        outError = "No cached stems found for this track.";
        return false;
    }

    const auto dir = TrackCacheDir(userDataRoot, trackHashHex);
    SeparatedStems loaded;
    loaded.sampleRate = targetSampleRate;
    loaded.totalFrames = expectedFrames;

    std::error_code ec;

    for (int i = 0; i < kStemCount; ++i)
    {
        const std::string key = StemIdKey(i);
        const auto qoaPath = dir / (key + ".qoa");
        const auto wavPath = dir / (key + ".wav");

        std::vector<float> srcL;
        std::vector<float> srcR;
        double srcRate = kDemucsSampleRate;

        if (std::filesystem::is_regular_file(qoaPath, ec))
        {
            const std::vector<std::uint8_t> rawBytes = util::ReadFileBytes(qoaPath);

            if (rawBytes.empty())
            {
                outError = "Failed to read cached stem " + key + ".";
                return false;
            }

            const auto decoded = util::DecodeQoa(rawBytes);

            if (!decoded || decoded->channelSamples.empty())
            {
                outError = "Failed to decode cached QOA stem " + key + ".";
                return false;
            }

            srcL = decoded->channelSamples[0];
            srcR = decoded->channelSamples.size() > 1 ? decoded->channelSamples[1] : decoded->channelSamples[0];

            if (decoded->sampleRate > 0)
            {
                srcRate = static_cast<double>(decoded->sampleRate);
            }
        }
        else
        {
            const std::vector<std::uint8_t> rawBytes = util::ReadFileBytes(wavPath);

            if (rawBytes.empty())
            {
                outError = "Failed to read cached stem " + key + ".";
                return false;
            }

            const auto decoded = util::DecodePcmWav(rawBytes);

            if (!decoded || decoded->channelSamples.empty())
            {
                outError = "Failed to decode cached WAV stem " + key + ".";
                return false;
            }

            const auto& srcLD = decoded->channelSamples[0];
            const auto& srcRD =
                decoded->channelSamples.size() > 1 ? decoded->channelSamples[1] : decoded->channelSamples[0];
            srcL.resize(srcLD.size());
            srcR.resize(srcRD.size());

            for (std::size_t k = 0; k < srcLD.size(); ++k)
            {
                srcL[k] = static_cast<float>(srcLD[k]);
                srcR[k] = static_cast<float>(srcRD[k]);
            }

            if (decoded->sampleRate > 0.0)
            {
                srcRate = decoded->sampleRate;
            }
        }

        loaded.stems[static_cast<std::size_t>(i)].left = ResampleMono(srcL, srcRate, targetSampleRate, expectedFrames);
        loaded.stems[static_cast<std::size_t>(i)].right = ResampleMono(srcR, srcRate, targetSampleRate, expectedFrames);
    }

    outStems = std::move(loaded);
    return true;
}

bool StemSeparator::SaveCachedStems(const std::filesystem::path& userDataRoot, const std::string& trackHashHex,
                                    const SeparatedStems& stems44k)
{
    if (userDataRoot.empty() || trackHashHex.empty() || stems44k.totalFrames == 0)
    {
        return false;
    }

    std::error_code ec;
    const auto dir = TrackCacheDir(userDataRoot, trackHashHex);
    std::filesystem::create_directories(dir, ec);

    if (ec)
    {
        return false;
    }

    const int sr = static_cast<int>(std::llround(stems44k.sampleRate > 0.0 ? stems44k.sampleRate : kDemucsSampleRate));

    for (int i = 0; i < kStemCount; ++i)
    {
        const std::string key = StemIdKey(i);
        const auto& stem = stems44k.stems[static_cast<std::size_t>(i)];

        if (!util::WriteStereoQoa(dir / (key + ".qoa"), stem.left, stem.right, sr))
        {
            return false;
        }

        std::filesystem::remove(dir / (key + ".wav"), ec);
    }

    std::ofstream marker(dir / "complete.txt", std::ios::binary | std::ios::trunc);
    marker << "htdemucs_6s_qoa\n";
    return static_cast<bool>(marker);
}

bool StemSeparator::Separate(const std::filesystem::path& userDataRoot, const std::string& trackHashHex,
                             const std::vector<float>& inputL, const std::vector<float>& inputR, double inputSampleRate,
                             const std::atomic<bool>& cancelFlag, const ProgressFn& onProgress,
                             SeparatedStems& outStems, std::string& outError)
{
#ifndef GUITARFX_ENABLE_STEM_SEPARATION
    (void)userDataRoot;
    (void)trackHashHex;
    (void)inputL;
    (void)inputR;
    (void)inputSampleRate;
    (void)cancelFlag;
    (void)onProgress;
    (void)outStems;
    outError = "Stem separation engine is not enabled in this build.";
    return false;
#else

    if (inputL.empty() || inputSampleRate <= 0.0)
    {
        outError = "No audio loaded to separate.";
        return false;
    }

    const std::size_t inputFrames = inputL.size();

    // Fast path: disk cache hit.
    if (!userDataRoot.empty() && !trackHashHex.empty() && HasCachedStems(userDataRoot, trackHashHex))
    {
        if (onProgress)
        {
            onProgress(0.2f, "Loading cached stems...");
        }

        std::string cacheErr;

        if (LoadCachedStems(userDataRoot, trackHashHex, inputSampleRate, inputFrames, outStems, cacheErr))
        {
            if (onProgress)
            {
                onProgress(1.0f, "Stems ready.");
            }

            return true;
        }
    }

    const auto modelPath = ModelPath(userDataRoot);

    if (!IsModelDownloaded(userDataRoot))
    {
        outError = "Stem separation model is not downloaded yet.";
        return false;
    }

    if (cancelFlag.load(std::memory_order_relaxed))
    {
        outError = "Stem separation cancelled.";
        return false;
    }

    if (onProgress)
    {
        onProgress(0.02f, "Loading HTDemucs 6-stem model...");
    }

    auto model = std::make_unique<demucscpp::demucs_model>();

    if (!demucscpp::load_demucs_model(PathForCStdio(modelPath), model.get()))
    {
        outError = "Failed to load HTDemucs model weights.";
        return false;
    }

    if (cancelFlag.load(std::memory_order_relaxed))
    {
        outError = "Stem separation cancelled.";
        return false;
    }

    if (onProgress)
    {
        onProgress(0.06f, "Preparing audio for separation...");
    }

    const auto& srcR = inputR.size() == inputFrames ? inputR : inputL;
    const std::size_t frames44k =
        std::max<std::size_t>(1, static_cast<std::size_t>(std::llround(static_cast<double>(inputFrames) *
                                                                       (kDemucsSampleRate / inputSampleRate))));

    const std::vector<float> audio44kL = ResampleMono(inputL, inputSampleRate, kDemucsSampleRate, frames44k);
    const std::vector<float> audio44kR = ResampleMono(srcR, inputSampleRate, kDemucsSampleRate, frames44k);

    float lastProgress = 0.06f;
    const auto reportProgress = [&](float done) {
        const float mapped = 0.08f + std::clamp(done, 0.0f, 1.0f) * 0.84f;

        if (onProgress && mapped - lastProgress >= 0.01f)
        {
            lastProgress = mapped;
            const int pct = static_cast<int>(std::round(mapped * 100.0f));
            onProgress(mapped, "Separating stems (" + std::to_string(pct) + "%)...");
        }
    };

    if (model->is_4sources)
    {
        outError = "Unexpected stem count in the HTDemucs model.";
        return false;
    }

    // The memory is asked for with the model and the song already loaded.
    const int threads = ChooseStemThreadCount(util::AvailableMemoryBytes(), std::thread::hardware_concurrency(),
                                              StemSegmentCount(frames44k));
    SeparatedStems stems44k;
    stems44k.sampleRate = kDemucsSampleRate;
    stems44k.totalFrames = frames44k;
    std::string runError;
    const StemRunResult run = RunStemSegments(
        audio44kL, audio44kR, threads, [&model]() { return std::make_unique<DemucsWorker>(*model); }, cancelFlag,
        reportProgress, stems44k.stems, runError);

    // Release model weights immediately to free RAM.
    model.reset();

    switch (run)
    {
    case StemRunResult::Done:
        break;
    case StemRunResult::Cancelled:
        outError = "Stem separation cancelled.";
        return false;
    case StemRunResult::OutOfMemory:
        outError = "Not enough memory to separate stems. Close some programs and try again.";
        return false;
    case StemRunResult::Failed:
        outError = "Stem separation failed: " + runError;
        return false;
    }

    if (onProgress)
    {
        onProgress(0.94f, "Finalizing stems...");
    }

    if (!userDataRoot.empty() && !trackHashHex.empty())
    {
        SaveCachedStems(userDataRoot, trackHashHex, stems44k);
    }

    SeparatedStems resampled;
    resampled.sampleRate = inputSampleRate;
    resampled.totalFrames = inputFrames;

    for (int s = 0; s < kStemCount; ++s)
    {
        // Taken, so that each stem's 44.1 kHz copy goes as soon as it has been used.
        const StemBuffer src = std::move(stems44k.stems[static_cast<std::size_t>(s)]);
        auto& dst = resampled.stems[static_cast<std::size_t>(s)];
        dst.left = ResampleMono(src.left, kDemucsSampleRate, inputSampleRate, inputFrames);
        dst.right = ResampleMono(src.right, kDemucsSampleRate, inputSampleRate, inputFrames);
    }

    outStems = std::move(resampled);

    if (onProgress)
    {
        onProgress(1.0f, "Stems ready.");
    }

    return true;
#endif
}
} // namespace guitarfx
