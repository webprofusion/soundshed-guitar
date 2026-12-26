// LooperService: exporting. A layer: its DI as a riff take to save in the riff library, or its wet
// sound as a WAV file. The loop: its mix as one WAV file, or every layer as a file of its own, with
// the metronome as its drums while that is on. See LooperService.h.

#include "controller/LooperService.h"

#include "IPluginHost.h"
#include "controller/LooperProjectFiles.h"
#include "controller/LooperWorker.h"
#include "controller/MetronomeService.h"
#include "dsp/MultiPresetMixer.h"
#include "util/FileIO.h"
#include "util/PathEncoding.h"
#include "util/Wav.h"
#include "i18n/Strings.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <functional>
#include <string_view>

namespace guitarfx
{
namespace lf = looper_files;
using looper::SlotInfo;
using looper::SlotStatus;

namespace
{
/// `title` as a file name: the characters a file system refuses become underscores.
std::string FileNameFor(const std::string& title, const char* fallback)
{
    std::string name = title;

    for (char& ch : name)
    {
        if (static_cast<unsigned char>(ch) < 0x20 || std::string_view("/\\:*?\"<>|").find(ch) != std::string_view::npos)
        {
            ch = '_';
        }
    }

    // Windows drops these from the end of a name, so the file would not be where it says.
    while (!name.empty() && (name.back() == '.' || name.back() == ' '))
    {
        name.pop_back();
    }

    return name.empty() ? std::string(fallback) : name;
}

/// Adds a layer's wet sound to `out`, the whole loop, where it sounds in it.
void AddWet(const lf::LayerCopy& copy, std::int64_t spanStart, float gainLeft, float gainRight, lf::Channels& out)
{
    const std::size_t length = out[0].size();

    for (std::size_t k = 0; k < copy.wet[0].size(); ++k)
    {
        const std::size_t pos = (static_cast<std::size_t>(spanStart) + k) % length;
        out[0][pos] += copy.wet[0][k] * gainLeft;
        out[1][pos] += copy.wet[1][k] * gainRight;
    }
}

/// The file picked in a save dialog, as a .wav: some dialogs give back a typed name as it is. Left
/// alone where the .wav exists, since the dialog did not ask about replacing that one.
std::filesystem::path AsWavFile(const std::filesystem::path& picked)
{
    std::string extension = picked.extension().string();
    std::transform(extension.begin(), extension.end(), extension.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    std::filesystem::path file = picked;
    std::error_code ec;
    return extension == ".wav" || std::filesystem::exists(file += ".wav", ec) ? picked : file;
}

bool WriteStereoWav(const std::filesystem::path& file, const lf::Channels& audio, double rate)
{
    const std::vector<const std::vector<float>*> channels{&audio[0], &audio[1]};
    const auto bytes = util::Encode32BitFloatWav(channels, static_cast<int>(std::lround(rate)));
    return !bytes.empty() && util::WriteFileAtomic(file, bytes);
}

/// `parent`/`name`, or "name 2" and so on when it is taken, so nothing already there is replaced.
std::filesystem::path NewFolder(const std::filesystem::path& parent, const std::string& name)
{
    std::error_code ec;

    for (int n = 1; n < 1000; ++n)
    {
        const std::filesystem::path folder =
            parent / util::PathFromUtf8(n == 1 ? name : name + " " + std::to_string(n));

        if (std::filesystem::create_directory(folder, ec))
        {
            return folder;
        }

        if (ec && !std::filesystem::exists(folder))
        {
            return {};
        }
    }

    return {};
}
} // namespace

void LooperService::HandleExportLayer(const nlohmann::json& payload)
{
    const std::string layerId = payload.contains("layerId") && payload["layerId"].is_string()
                                    ? payload["layerId"].get<std::string>()
                                    : std::string{};
    const int s = FindSlot(layerId);

    if (s < 0)
    {
        return;
    }

    const SlotInfo slot = mSnapshot.slots[static_cast<std::size_t>(s)];
    const std::int64_t length = mSnapshot.length;
    const auto buffer = FindBuffer(slot.audio);

    if (slot.status != SlotStatus::Visible || !slot.final || !buffer || length <= 0)
    {
        return;
    }

    const double rate = std::max(1.0, mSampleRate.load(std::memory_order_relaxed));
    const LayerMeta meta = mLayers.count(slot.serial) ? mLayers.at(slot.serial) : LayerMeta{};
    lf::LayerCopy copy = lf::ExtractLayer(slot, length);

    const std::string as =
        payload.contains("as") && payload["as"].is_string() ? payload["as"].get<std::string>() : std::string{};

    if (as == "riff")
    {
        // Riffs are DI, replayed through the rig: the DI over the layer's span, a mono DI on both sides.
        auto take = std::make_shared<RiffTake>();
        take->complete = true;
        take->takeId = "take-" + lf::NewKey();
        take->left = copy.di[0];
        take->right = copy.di.size() > 1 ? copy.di[1] : copy.di[0];
        take->sampleRate = rate;
        take->config.tempoBpm = mMetronome.EffectiveTempoBpm();
        take->config.timeSigNum = mMetronome.TimeSigNum();
        take->config.timeSigDen = mMetronome.TimeSigDen();
        const double samplesPerBar = mMetronome.Clock().samplesPerBar.load(std::memory_order_relaxed);
        take->config.bars =
            samplesPerBar > 1.0
                ? std::max(1, static_cast<int>(std::lround(static_cast<double>(take->left.size()) / samplesPerBar)))
                : 1;
        take->config.countInBars = 0;
        take->config.presetId = meta.tone.presetId;
        take->config.presetName = meta.tone.presetName;
        take->startedAt = take->endedAt = std::chrono::steady_clock::now();

        if (mHooks.offerRiffTake)
        {
            mHooks.offerRiffTake(std::move(take));
        }

        return;
    }

    // The wet sound across the whole loop, aligned to it, to a file the user picks.
    lf::Channels wet(2, std::vector<float>(static_cast<std::size_t>(length)));

    AddWet(copy, slot.spanStart, 1.0f, 1.0f, wet);
    const std::string name = FileNameFor(meta.title, "Layer") + ".wav";
    std::weak_ptr<bool> alive = mAlive;
    mHost.SaveFileAsync(BrowseFileType::AudioFile, Tr("engine.exportLayer"), name,
                        [this, alive, wet = std::move(wet), rate](const BrowseFileResult& result) {
                            if (alive.expired() || !result.success || result.path.empty())
                            {
                                return;
                            }

                            mPendingNotice =
                                WriteStereoWav(AsWavFile(result.path), wet, rate) ? "exported" : "exportFailed";
                            mLastState.clear();
                        });
}

void LooperService::HandleExportProject(const nlohmann::json& payload)
{
    const bool stems = payload.contains("as") && payload["as"].is_string() && payload["as"] == "stems";
    const int repeats = payload.contains("repeats") && payload["repeats"].is_number_integer()
                            ? std::clamp(payload["repeats"].get<int>(), 1, kMaxExportRepeats)
                            : 1;

    /// A layer as it stands now. Its audio is never written again once it is final, so the worker
    /// can read it; one still in the capture buffer, which is used again, is copied out here.
    struct Item
    {
        SlotInfo slot;
        std::shared_ptr<Buffer> buffer;
        std::shared_ptr<lf::LayerCopy> copy;
        std::string title;
        float gainLeft = 1.0f;
        float gainRight = 1.0f;
        bool audible = true;
    };

    const std::int64_t length = mHaveSnapshot ? mSnapshot.length : 0;
    std::vector<Item> items;
    bool anySolo = false;
    bool anyAudible = false;

    for (int s = 0; s < looper::kMaxLayers && length > 0; ++s)
    {
        const SlotInfo& slot = mSnapshot.slots[static_cast<std::size_t>(s)];

        if (slot.status == SlotStatus::Visible && slot.final && slot.audio)
        {
            anySolo = anySolo || mEngine.Mix(s).solo.load();
        }
    }

    for (int s = 0; s < looper::kMaxLayers && length > 0; ++s)
    {
        const SlotInfo& slot = mSnapshot.slots[static_cast<std::size_t>(s)];
        auto buffer = FindBuffer(slot.audio);

        if (slot.status != SlotStatus::Visible || !slot.final || !buffer)
        {
            continue;
        }

        // As LooperEngine::UpdateSlotTargets weighs it: a balance, not a pan.
        const auto& mix = mEngine.Mix(s);
        const float balance = std::clamp(mix.balance.load(), -1.0f, 1.0f);
        const float level = std::max(0.0f, mix.level.load()) * static_cast<float>(mSettings.level);
        const auto meta = mLayers.find(slot.serial);
        Item item{slot, std::move(buffer), nullptr, meta != mLayers.end() ? meta->second.title : std::string{}};
        item.gainLeft = level * (balance > 0.0f ? 1.0f - balance : 1.0f);
        item.gainRight = level * (balance < 0.0f ? 1.0f + balance : 1.0f);
        item.audible = !mix.muted.load() && (!anySolo || mix.solo.load());
        anyAudible = anyAudible || item.audible;

        if (slot.audio == mSnapshot.capture)
        {
            item.copy = std::make_shared<lf::LayerCopy>(lf::ExtractLayer(slot, length));
        }

        items.push_back(std::move(item));
    }

    // The metronome is the loop's drums. It joins the output after the output gain, which a loop is
    // exported without, so that is taken off it here to keep the balance the player hears.
    std::function<lf::Channels()> drums;

    if (mMetronome.IsEnabled())
    {
        const double master = std::max(0.01, mMixer.GetMasterGain());
        drums = mMetronome.LoopClickRenderer(length, mSnapshot.clickBar, 1.0 / master);
    }

    // A mix is what is heard; the layers on their own are all of them, muted or not.
    if (!mWorker || items.empty() || (!stems && !anyAudible && !drums))
    {
        mPendingNotice = "nothingToExport";
        mLastState.clear();
        return;
    }

    // In the order they were played.
    std::sort(items.begin(), items.end(), [](const Item& a, const Item& b) { return a.slot.serial < b.slot.serial; });
    const double rate = std::max(1.0, mSampleRate.load(std::memory_order_relaxed));
    const std::string name = FileNameFor(mProjectTitle, "Loop");
    std::weak_ptr<bool> alive = mAlive;

    const auto write = [this, alive, items = std::move(items), drums = std::move(drums), length, rate, repeats, stems,
                        name](const BrowseFileResult& result) {
        if (alive.expired() || !result.success || result.path.empty())
        {
            return;
        }

        LooperWorker* worker = mWorker.get();
        worker->Post([this, worker, items, drums, length, rate, repeats, stems, name, path = result.path] {
            const auto samples = static_cast<std::size_t>(length);
            const std::filesystem::path folder = stems ? NewFolder(path, name) : std::filesystem::path{};
            bool ok = !stems || !folder.empty();
            lf::Channels mix(2, std::vector<float>(samples));
            int number = 0;

            // Numbered, so they sort as they were played and two of one name both land.
            const auto writeStem = [&](const std::string& title, const lf::Channels& audio) {
                ++number;
                const std::string file = (number < 10 ? "0" : "") + std::to_string(number) + " " + title;
                return WriteStereoWav(folder / util::PathFromUtf8(file + ".wav"), audio, rate);
            };

            for (const Item& item : items)
            {
                if (!ok || (!stems && !item.audible))
                {
                    continue;
                }

                AddWet(item.copy ? *item.copy : lf::ExtractLayer(item.slot, length), item.slot.spanStart, item.gainLeft,
                       item.gainRight, mix);

                if (stems)
                {
                    ok = writeStem(FileNameFor(item.title, "Layer"), mix);
                    mix.assign(2, std::vector<float>(samples));
                }
            }

            if (ok && drums)
            {
                const lf::Channels click = drums();

                if (stems)
                {
                    ok = writeStem(FileNameFor(Tr("looper.drums"), "Drums"), click);
                }

                for (std::size_t c = 0; c < mix.size() && !stems; ++c)
                {
                    std::transform(mix[c].begin(), mix[c].end(), click[c].begin(), mix[c].begin(), std::plus<>());
                }
            }

            if (!stems)
            {
                for (auto& channel : mix)
                {
                    channel.resize(samples * static_cast<std::size_t>(repeats));

                    for (std::size_t i = samples; i < channel.size(); ++i)
                    {
                        channel[i] = channel[i - samples];
                    }
                }

                ok = WriteStereoWav(AsWavFile(path), mix, rate);
            }

            worker->Deliver([this, ok, stems] {
                mPendingNotice = !ok ? "projectExportFailed" : stems ? "layersExported" : "projectExported";
                mLastState.clear();
            });
        });
    };

    if (stems)
    {
        mHost.BrowseFileAsync(BrowseFileType::Folder, Tr("engine.exportLoopLayers"), write);
    }
    else
    {
        mHost.SaveFileAsync(BrowseFileType::AudioFile, Tr("engine.exportLoop"), name + ".wav", write);
    }
}
} // namespace guitarfx
