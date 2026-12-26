// Exporting a loop (exportLooperProject), through the controller: the mix as it is heard, once and
// several times round, every layer as a file of its own, and what is said when there is nothing to
// export. And the offline render a riff or a re-tone goes through (LooperRender), which ends its
// second pass early: what it gives is what the whole of it would.

#include "LooperControllerSession.h"
#include "controller/LooperProjectFiles.h"
#include "controller/LooperRender.h"
#include "dsp/EffectGuids.h"
#include "dsp/effects/BuiltinEffects.h"

#include <algorithm>
#include <filesystem>

namespace fs = std::filesystem;
using namespace guitarfx;
using namespace looper_session;

namespace
{
/// Answers a file dialog with `picked`, or cancels it while that is empty.
class ExportHost : public LooperHost
{
  public:
    using LooperHost::LooperHost;

    fs::path picked;
    std::string offeredName;

    void BrowseFileAsync(BrowseFileType type, const std::string&,
                         std::function<void(const BrowseFileResult&)> callback) override
    {
        Check(type == BrowseFileType::Folder, "the layers ask for a folder");
        Answer(callback);
    }

    void SaveFileAsync(BrowseFileType, const std::string&, const std::string& defaultName,
                       std::function<void(const BrowseFileResult&)> callback) override
    {
        offeredName = defaultName;
        Answer(callback);
    }

  private:
    void Answer(const std::function<void(const BrowseFileResult&)>& callback) const
    {
        BrowseFileResult result;
        result.success = !picked.empty();
        result.path = picked;
        callback(result);
    }
};

/// The first notice in the next `milliseconds`, which the state carries only once.
std::string NextNotice(Session& s, int milliseconds = 1500)
{
    for (int waited = 0; waited < milliseconds; waited += 20)
    {
        s.controller.OnIdle();
        s.host.Pump();

        if (const std::string notice = s.State().value("notice", std::string{}); !notice.empty())
        {
            return notice;
        }

        std::this_thread::sleep_for(std::chrono::milliseconds(20));
    }

    return {};
}

double Peak(const std::vector<float>& samples)
{
    double peak = 0.0;

    for (const float v : samples)
    {
        peak = std::max(peak, std::abs(static_cast<double>(v)));
    }

    return peak;
}

/// The largest difference between `a` and the sum of `parts`.
double SumDifference(const std::vector<float>& a, const std::vector<const std::vector<float>*>& parts)
{
    double worst = 0.0;

    for (std::size_t i = 0; i < a.size(); ++i)
    {
        double sum = 0.0;

        for (const auto* part : parts)
        {
            sum += i < part->size() ? (*part)[i] : 0.0f;
        }

        worst = std::max(worst, std::abs(sum - a[i]));
    }

    return worst;
}

void TestExport(const fs::path& sandbox)
{
    ExportHost host(sandbox, std::this_thread::get_id(), kSampleRate, kBlock);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(kSampleRate, kBlock);
    host.Pump();
    Session s{host, controller};
    s.Run(0.05);
    s.Send({{"type", "setLooper"}, {"enabled", true}, {"maxSeconds", 30}});
    s.Run(0.05);

    s.Send({{"type", "exportLooperProject"}, {"as", "mix"}});
    Check(NextNotice(s) == "nothingToExport", "an empty loop has nothing to export");

    // Two layers: the loop, and an overdub over part of it.
    s.playing = true;
    s.Command("recPlayDub");
    s.Run(1.0);
    s.Command("recPlayDub");
    s.Run(0.2);
    s.Command("recPlayDub");
    s.Run(0.4);
    s.Command("recPlayDub");
    s.playing = false;
    s.Run(0.5);
    s.Settle();
    const auto layers = host.Last("looperLayers")["layers"];
    Check(layers.is_array() && layers.size() == 2, "two layers");

    if (!layers.is_array() || layers.size() != 2)
    {
        return;
    }

    const std::string top = layers[0].value("id", std::string{});
    const std::string base = layers[1].value("id", std::string{});
    const fs::path mixFile = sandbox / "mix.wav";
    host.picked = mixFile;
    s.Send({{"type", "exportLooperProject"}, {"as", "mix"}});
    Check(NextNotice(s) == "projectExported", "the mix is saved");
    Check(host.offeredName == "Loop.wav", "an unsaved loop is offered as Loop.wav, not " + host.offeredName);
    const auto mix = looper_files::ReadWav(mixFile, kSampleRate);
    Check(mix && mix->size() == 2, "the mix is a stereo WAV");

    // Every layer, in a new folder named after the loop; a second export makes another.
    const fs::path folder = sandbox / "stems";
    fs::create_directories(folder);
    host.picked = folder;
    s.Send({{"type", "exportLooperProject"}, {"as", "stems"}});
    Check(NextNotice(s) == "layersExported", "the layers are saved");
    s.Run(0.05);
    s.Send({{"type", "exportLooperProject"}, {"as", "stems"}});
    Check(NextNotice(s) == "layersExported", "and again");
    std::vector<fs::path> files;

    for (const auto& entry : fs::directory_iterator(folder / "Loop"))
    {
        files.push_back(entry.path());
    }

    std::sort(files.begin(), files.end());
    Check(files.size() == 2 && files[0].filename().string().rfind("01 ", 0) == 0 &&
              files[1].filename().string().rfind("02 ", 0) == 0,
          "one numbered file a layer");
    Check(fs::exists(folder / "Loop 2"), "an earlier export is left as it was");

    if (!mix || mix->size() != 2 || files.size() != 2)
    {
        return;
    }

    const std::size_t length = (*mix)[0].size();
    const double lengthSec = s.State().value("lengthSec", 0.0);
    Check(std::abs(static_cast<double>(length) / kSampleRate - lengthSec) < 1.0e-3, "once round is the loop's length");
    Check(Peak((*mix)[0]) > 0.01, "and is not silent");
    const auto first = looper_files::ReadWav(files[0], kSampleRate);
    const auto second = looper_files::ReadWav(files[1], kSampleRate);
    Check(first && second && (*first)[0].size() == length && (*second)[0].size() == length,
          "each layer is the loop's length");

    if (!first || !second)
    {
        return;
    }

    Check(SumDifference((*mix)[0], {&(*first)[0], &(*second)[0]}) < 1.0e-5 &&
              SumDifference((*mix)[1], {&(*first)[1], &(*second)[1]}) < 1.0e-5,
          "the layers add up to the mix");

    // As it is heard: one layer muted, the other at half level and off to the right, twice round.
    s.Send({{"type", "setLooperLayer"}, {"layerId", top}, {"muted", true}});
    s.Send({{"type", "setLooperLayer"}, {"layerId", base}, {"level", 0.5}, {"balance", 1.0}});
    s.Run(0.05);
    host.picked = sandbox / "mix2"; // typed without the extension
    s.Send({{"type", "exportLooperProject"}, {"as", "mix"}, {"repeats", 2}});
    Check(NextNotice(s) == "projectExported", "the changed mix is saved");
    const auto twice = looper_files::ReadWav(sandbox / "mix2.wav", kSampleRate);

    if (twice && twice->size() == 2 && (*twice)[0].size() == 2 * length)
    {
        Check(Peak((*twice)[0]) < 1.0e-6, "turned right, the left is silent");
        double worst = 0.0;

        for (std::size_t i = 0; i < 2 * length; ++i)
        {
            worst = std::max(worst, std::abs(static_cast<double>((*twice)[1][i]) - 0.5 * (*first)[1][i % length]));
        }

        Check(worst < 1.0e-5, "the one layer heard, at its level, both times round");
    }
    else
    {
        Check(false, "twice round is twice the length");
    }

    s.Send({{"type", "setLooperLayer"}, {"layerId", base}, {"muted", true}});
    s.Run(0.05);
    s.Send({{"type", "exportLooperProject"}, {"as", "mix"}});
    Check(NextNotice(s) == "nothingToExport", "a mix of muted layers is nothing to export");
}

/// A graph of its own for a render, echoing, as a delay in the preset would.
std::unique_ptr<SignalGraphExecutor> MakeExecutor(bool echo)
{
    SignalGraph graph;
    graph.nodes.push_back({.id = "in", .type = "input"});
    graph.nodes.push_back({.id = "out", .type = "output"});

    if (echo)
    {
        GraphNode delay{.id = "delay", .type = EffectGuids::kDelayDigital};
        delay.params["time"] = 400.0;
        delay.params["feedback"] = 0.5;
        delay.params["mix"] = 0.5;
        graph.nodes.push_back(delay);
        graph.edges.push_back({.from = "in", .to = "delay"});
        graph.edges.push_back({.from = "delay", .to = "out"});
    }
    else
    {
        graph.edges.push_back({.from = "in", .to = "out"});
    }

    auto executor = std::make_unique<SignalGraphExecutor>();
    executor->SetInputLayout(ChannelLayout::Stereo);
    executor->SetGraph(graph);
    executor->Prepare(kSampleRate, looper_render::kBlockSize);
    return executor;
}

/// The metronome in the exports: in the mix, as it is heard over the loop, and a file beside the layers.
void TestDrums(const fs::path& sandbox)
{
    ExportHost host(sandbox, std::this_thread::get_id(), kSampleRate, kBlock);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(kSampleRate, kBlock);
    host.Pump();
    Session s{host, controller};
    s.Run(0.05);
    s.Send({{"type", "setLooper"}, {"enabled", true}, {"maxSeconds", 30}});
    s.Send({{"type", "setMetronome"}, {"enabled", false}, {"bpm", 140}, {"volumeDb", -6}, {"pan", -0.4}});
    s.Run(0.05);
    s.playing = true;
    s.Command("recPlayDub");
    s.Run(1.5);
    s.Command("recPlayDub");
    s.playing = false;
    s.Run(0.5);
    s.Settle();
    const auto layers = host.Last("looperLayers")["layers"];

    if (!layers.is_array() || layers.size() != 1)
    {
        Check(false, "one layer");
        return;
    }

    const auto exported = [&](const std::string& name, const std::string& notice) {
        host.picked = sandbox / name;
        s.Send({{"type", "exportLooperProject"}, {"as", "mix"}});
        const std::string got = NextNotice(s);
        Check(got == notice, name + ": " + notice + ", not " + got);
        s.Run(0.05);
        return got == "projectExported" ? looper_files::ReadWav(host.picked, kSampleRate) : std::nullopt;
    };
    const auto without = exported("without.wav", "projectExported");
    s.Send({{"type", "setMetronome"}, {"enabled", true}});
    s.Run(0.05);
    const auto with = exported("with.wav", "projectExported");

    // Every layer, and the drums last.
    const fs::path folder = sandbox / "drum-stems";
    fs::create_directories(folder);
    host.picked = folder;
    s.Send({{"type", "exportLooperProject"}, {"as", "stems"}});
    Check(NextNotice(s) == "layersExported", "the layers and the drums are saved");
    const auto stem = looper_files::ReadWav(folder / "Loop" / "02 Drums.wav", kSampleRate);
    Check(static_cast<bool>(stem), "the drums are the last file");

    // With the layer muted there are still the drums, and with them stopped there is nothing.
    s.Send({{"type", "setLooperLayer"}, {"layerId", layers[0].value("id", std::string{})}, {"muted", true}});
    s.Run(2.0);
    const auto alone = exported("alone.wav", "projectExported");
    std::vector<float> heard;
    s.capture = &heard;
    s.Run(3.5);
    s.capture = nullptr;
    s.Send({{"type", "setMetronome"}, {"enabled", false}});
    s.Run(0.05);
    exported("nothing.wav", "nothingToExport");

    if (!without || !with || !stem || !alone)
    {
        Check(false, "every file was written");
        return;
    }

    const auto& drums = (*stem)[0];
    Check(Peak(drums) > 0.01, "the drums are not silent");
    Check(Peak(drums) > 1.2 * Peak((*stem)[1]), "and are panned as the metronome is");
    Check(SumDifference((*with)[0], {&(*without)[0], &drums}) < 1.0e-5 &&
              SumDifference((*with)[1], {&(*without)[1], &(*stem)[1]}) < 1.0e-5,
          "the mix is the layer and the drums");
    Check(SumDifference((*alone)[0], {&drums}) < 1.0e-6, "and the drums alone while the layer is muted");

    // What was heard is the file going round, from wherever the loop was.
    const std::size_t length = drums.size();
    double best = 1.0e9;

    for (std::size_t from = 0; from < length; ++from)
    {
        double worst = 0.0;

        for (std::size_t i = 0; i < 2 * length && i < heard.size() && worst < best; ++i)
        {
            worst = std::max(worst, std::abs(static_cast<double>(heard[i]) - drums[(from + i) % length]));
        }

        best = std::min(best, worst);
    }

    Check(best < 1.0e-3, "the drums are what the metronome plays over the loop, not " + std::to_string(best) + " off");
}

void TestRenderEndsEarly()
{
    looper_render::Graphs graphs;
    graphs.pre = MakeExecutor(false);
    graphs.preset = MakeExecutor(true);
    graphs.post = MakeExecutor(false);
    graphs.sampleRate = kSampleRate;

    // Played near the loop point, so its echoes fall at the start of the next time round.
    const auto length = static_cast<std::size_t>(20.0 * kSampleRate);
    looper_render::Channels di(1, std::vector<float>(length));

    for (std::size_t i = length - 24000; i < length; ++i)
    {
        di[0][i] = static_cast<float>(0.5 * std::sin(static_cast<double>(i) * 0.05));
    }

    const auto quick = looper_render::RenderLoop(graphs, di, 1.0f);
    Check(quick.size() == 2 && quick[0].size() == length, "the render is the loop's length");

    // The same by hand: the DI round and round, and the last time kept.
    auto executor = MakeExecutor(true);
    const std::size_t rounds = 3;
    std::vector<float> in(looper_render::kBlockSize), outL(looper_render::kBlockSize), outR(looper_render::kBlockSize);
    double worst = 0.0;

    for (std::size_t done = 0; done < rounds * length; done += looper_render::kBlockSize)
    {
        const auto n = std::min<std::size_t>(looper_render::kBlockSize, rounds * length - done);

        for (std::size_t i = 0; i < n; ++i)
        {
            in[i] = di[0][(done + i) % length];
        }

        float* inputs[2] = {in.data(), in.data()};
        float* outputs[2] = {outL.data(), outR.data()};
        executor->Process(inputs, outputs, static_cast<int>(n));

        for (std::size_t i = 0; i < n && quick.size() == 2; ++i)
        {
            if (done + i >= (rounds - 1) * length)
            {
                const std::size_t pos = (done + i) % length;
                worst = std::max({worst, std::abs(static_cast<double>(outL[i]) - quick[0][pos]),
                                  std::abs(static_cast<double>(outR[i]) - quick[1][pos])});
            }
        }
    }

    const std::vector<float> start(quick[0].begin(), quick[0].begin() + 24000);
    Check(Peak(start) > 0.05, "the echoes cross the loop point");
    Check(worst < 1.0e-4, "a render that ends early is what the whole of it gives, to " + std::to_string(worst));
}
} // namespace

int main()
{
    const fs::path sandbox = fs::temp_directory_path() / "guitarfx-looper-export-tests";
    std::error_code ec;
    fs::remove_all(sandbox, ec);
    fs::create_directories(sandbox, ec);
    test::SetSettingsEnvRoot(sandbox);
    RegisterAllEffects();

    TestRenderEndsEarly();
    TestExport(sandbox);
    TestDrums(sandbox);
    fs::remove_all(sandbox, ec);

    if (gFailures > 0)
    {
        std::cerr << gFailures << " check(s) failed" << std::endl;
        return 1;
    }

    std::cout << "LooperExportTests passed" << std::endl;
    return 0;
}
