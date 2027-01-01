// The NAM core fixes carried in core/patches/nam-upstream-fixes.patch:
//
// - An A2-shaped model with a condition DSP (or the old `gated: true`) does not take the A2 fast
//   path, which cannot run it, and its condition DSP is heard.
// - layer1x1_post_film is applied in layers without gating.
// - An LSTM cell hands out its hidden state without a copy (a heap allocation per sample), and
//   still computes what an LSTM computes.

#include <algorithm>
#include <cmath>
#include <iostream>
#include <memory>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#include "NAM/dsp.h"
#include "NAM/get_dsp.h"
#include "NAM/lstm.h"
#include "NAM/wavenet/a2_fast.h"

using nlohmann::json;

namespace nam::factory
{
void ForceFactoryRegistration();
}

// Counting allocations would not see it: Eigen allocates with malloc, not operator new.
static_assert(
    !std::is_same_v<decltype(std::declval<const ::nam::lstm::LSTMCell&>().get_hidden_state()), Eigen::VectorXf>,
    "LSTMCell::get_hidden_state() copies the hidden state, which allocates on the audio thread");

namespace
{
bool gAllPassed = true;
constexpr double kSampleRate = 48000.0;
constexpr int kBlock = 64;
constexpr int kFrames = kBlock * 64;

void Check(bool condition, const std::string& what)
{
    (condition ? std::cout << "  ok: " : std::cerr << "FAIL: ") << what << std::endl;
    gAllPassed = gAllPassed && condition;
}

/// Repeatable weights within +-0.2.
struct Weights
{
    unsigned seed;
    std::vector<float> values;

    void Add(size_t count)
    {
        for (size_t i = 0; i < count; ++i)
        {
            seed = seed * 1664525u + 1013904223u;
            values.push_back(static_cast<float>((double(seed >> 8) / double(1 << 24) - 0.5) * 0.4));
        }
    }

    void Add(size_t count, float value)
    {
        values.insert(values.end(), count, value);
    }
};

json ModelFile(const std::string& architecture, const json& config, const std::vector<float>& weights)
{
    return {{"version", "0.5.4"},
            {"architecture", architecture},
            {"config", config},
            {"weights", weights},
            {"sample_rate", kSampleRate}};
}

std::vector<double> Input()
{
    std::vector<double> in(kFrames);

    for (int i = 0; i < kFrames; ++i)
    {
        in[static_cast<size_t>(i)] = 0.4 * std::sin(0.031 * i) + 0.2 * std::sin(0.17 * i);
    }

    return in;
}

std::vector<double> Render(::nam::DSP& model)
{
    std::vector<double> in = Input();
    std::vector<double> out(kFrames, 0.0);
    model.Reset(kSampleRate, kBlock);

    for (int pos = 0; pos < kFrames; pos += kBlock)
    {
        NAM_SAMPLE* inPtr[1] = {in.data() + pos};
        NAM_SAMPLE* outPtr[1] = {out.data() + pos};
        model.process(inPtr, outPtr, kBlock);
    }

    return out;
}

std::vector<double> Render(const json& file)
{
    const auto model = ::nam::get_dsp(file);
    return Render(*model);
}

/// How far apart two renders are, against the level of the first.
double DifferenceDb(const std::vector<double>& a, const std::vector<double>& b)
{
    double error = 1e-30;
    double signal = 1e-30;

    for (size_t i = 0; i < a.size(); ++i)
    {
        error += (a[i] - b[i]) * (a[i] - b[i]);
        signal += a[i] * a[i];
    }

    return 10.0 * std::log10(error / signal);
}

// ---------------------------------------------------------------- FiLM after the 1x1

enum class Film
{
    None,
    Identity, // scale 1, shift 0
    Silence,  // scale 0, shift 0
};

/// One WaveNet array of three ungated layers. `mute1x1` zeroes every layer's 1x1 convolution.
json FilmModel(Film film, bool mute1x1)
{
    constexpr size_t c = 4;
    constexpr size_t kernel = 3;
    const std::vector<int> dilations = {1, 2, 4};
    Weights w{77, {}};
    w.Add(c); // rechannel

    for (size_t layer = 0; layer < dilations.size(); ++layer)
    {
        w.Add(c * c * kernel + c); // dilated convolution
        w.Add(c);                  // input mixin
        w.Add(c * c + c);          // 1x1

        if (mute1x1)
        {
            std::fill(w.values.end() - static_cast<long>(c * c + c), w.values.end(), 0.0f);
        }

        if (film != Film::None)
        {
            w.Add(2 * c, 0.0f);                             // the condition drives nothing:
            w.Add(c, film == Film::Identity ? 1.0f : 0.0f); // scale
            w.Add(c, 0.0f);                                 // shift
        }
    }

    w.Add(c + 1);    // head, with bias
    w.Add(1, 0.05f); // head scale

    json layers = {{"input_size", 1},      {"condition_size", 1},   {"channels", c},
                   {"head_size", 1},       {"kernel_size", kernel}, {"dilations", dilations},
                   {"activation", "Tanh"}, {"gated", false},        {"head_bias", true}};

    if (film != Film::None)
    {
        layers["layer1x1_post_film"] = {{"active", true}, {"shift", true}, {"groups", 1}};
    }

    return ModelFile("WaveNet", {{"layers", json::array({layers})}, {"head", nullptr}, {"head_scale", 0.05}}, w.values);
}

void TestPostFilmWithoutGating()
{
    std::cout << "\n[layer1x1_post_film without gating]\n";
    const auto plain = Render(FilmModel(Film::None, false));
    const auto identity = Render(FilmModel(Film::Identity, false));
    const auto silenced = Render(FilmModel(Film::Silence, false));
    const auto muted = Render(FilmModel(Film::None, true));

    Check(DifferenceDb(plain, muted) > -60.0, "the 1x1 convolutions are audible in the test model");
    Check(DifferenceDb(plain, identity) < -100.0, "a FiLM of scale 1 and shift 0 changes nothing");
    Check(DifferenceDb(muted, silenced) < -100.0, "a FiLM of scale 0 silences the 1x1 convolutions");
}

// ---------------------------------------------------------------- the A2 detector

/// The layer array the A2 fast path is written for, at three channels.
json A2Config()
{
    const auto& kernels = ::nam::wavenet::a2_fast::kKernelSizes;
    const json leaky = {{"type", "LeakyReLU"}, {"negative_slope", 0.01}};
    json activations = json::array();

    for (size_t i = 0; i < kernels.size(); ++i)
    {
        activations.push_back(leaky);
    }

    json layers = {{"input_size", 1},
                   {"condition_size", 1},
                   {"channels", 3},
                   {"bottleneck", 3},
                   {"kernel_sizes", kernels},
                   {"dilations", ::nam::wavenet::a2_fast::kDilations},
                   {"activation", activations},
                   {"layer1x1", {{"active", true}, {"groups", 1}}},
                   {"head", {{"out_channels", 1}, {"kernel_size", 16}, {"bias", true}}}};
    return {{"layers", json::array({layers})}, {"head", nullptr}, {"head_scale", 0.05}};
}

std::vector<float> A2Weights(const json& config)
{
    constexpr size_t c = 3;
    Weights w{5, {}};
    w.Add(c);

    for (const auto& kernel : config["layers"][0]["kernel_sizes"])
    {
        w.Add(c * c * kernel.get<size_t>() + c + c + c * c + c);
    }

    w.Add(c * 16 + 1);
    w.Add(1, 0.05f);
    return w.values;
}

void TestA2Detector()
{
    std::cout << "\n[A2 fast path and models it cannot run]\n";
    const json plain = A2Config();
    const auto weights = A2Weights(plain);
    Check(::nam::wavenet::a2_fast::is_a2_shape(plain, nullptr), "the plain A2 shape is recognised");

    json gated = plain;
    gated["layers"][0]["gated"] = true;
    Check(!::nam::wavenet::a2_fast::is_a2_shape(gated, nullptr), "the old `gated: true` is refused");

    json conditioned = plain;
    conditioned["condition_dsp"] = FilmModel(Film::None, false);
    Check(!::nam::wavenet::a2_fast::is_a2_shape(conditioned, nullptr), "a condition DSP is refused");

    const auto plainModel = ::nam::get_dsp(ModelFile("WaveNet", plain, weights));
    const auto conditionedModel = ::nam::get_dsp(ModelFile("WaveNet", conditioned, weights));
    Check(::nam::wavenet::a2_fast::is_a2_fast_dsp(plainModel.get()), "the plain model still takes the fast path");
    Check(!::nam::wavenet::a2_fast::is_a2_fast_dsp(conditionedModel.get()), "the conditioned model does not");
    Check(DifferenceDb(Render(*plainModel), Render(*conditionedModel)) > -60.0, "its condition DSP is heard");
}

// ---------------------------------------------------------------- LSTM

/// The LSTM of the file below worked out in plain loops.
std::vector<double> ReferenceLstm(const std::vector<float>& weights, int layers, int hidden,
                                  const std::vector<double>& in)
{
    struct Cell
    {
        int inputs;
        const float* w;
        const float* b;
        std::vector<double> h;
        std::vector<double> c;
    };

    const float* next = weights.data();
    std::vector<Cell> cells;

    for (int l = 0; l < layers; ++l)
    {
        Cell cell{l == 0 ? 1 : hidden, next, nullptr, {}, {}};
        next += 4 * hidden * (cell.inputs + hidden);
        cell.b = next;
        next += 4 * hidden;
        cell.h.assign(next, next + hidden);
        next += hidden;
        cell.c.assign(next, next + hidden);
        next += hidden;
        cells.push_back(cell);
    }

    std::vector<double> out;
    const auto sigmoid = [](double x) { return 1.0 / (1.0 + std::exp(-x)); };

    for (const double sample : in)
    {
        std::vector<double> x = {sample};

        for (auto& cell : cells)
        {
            x.insert(x.end(), cell.h.begin(), cell.h.end());
            std::vector<double> gates(static_cast<size_t>(4 * hidden));

            for (size_t row = 0; row < gates.size(); ++row)
            {
                gates[row] = cell.b[row];

                for (size_t col = 0; col < x.size(); ++col)
                {
                    gates[row] += cell.w[row * x.size() + col] * x[col];
                }
            }

            for (int i = 0; i < hidden; ++i)
            {
                const auto gate = [&](int which) { return gates[static_cast<size_t>(which * hidden + i)]; };
                auto& c = cell.c[static_cast<size_t>(i)];
                c = sigmoid(gate(1)) * c + sigmoid(gate(0)) * std::tanh(gate(2));
                cell.h[static_cast<size_t>(i)] = sigmoid(gate(3)) * std::tanh(c);
            }

            x = cell.h;
        }

        double y = next[hidden];

        for (int i = 0; i < hidden; ++i)
        {
            y += next[i] * x[static_cast<size_t>(i)];
        }

        out.push_back(y);
    }

    return out;
}

void TestLstm()
{
    std::cout << "\n[LSTM]\n";
    constexpr int layers = 2;
    constexpr int hidden = 8;
    Weights w{31, {}};

    for (int l = 0; l < layers; ++l)
    {
        w.Add(static_cast<size_t>(4 * hidden * ((l == 0 ? 1 : hidden) + hidden) + 4 * hidden + 2 * hidden));
    }

    w.Add(hidden + 1);
    const auto model = ::nam::get_dsp(
        ModelFile("LSTM", {{"input_size", 1}, {"hidden_size", hidden}, {"num_layers", layers}}, w.values));

    const auto rendered = Render(*model);
    const auto reference = ReferenceLstm(w.values, layers, hidden, Input());

    // Loading warms the model up with silence and the reference starts cold, so compare the second
    // half, once the start is forgotten.
    const auto tail = [](const std::vector<double>& x) {
        return std::vector<double>(x.begin() + kFrames / 2, x.end());
    };
    Check(DifferenceDb(tail(reference), tail(rendered)) < -90.0, "the model matches the equations");
}
} // namespace

int main()
{
    nam::factory::ForceFactoryRegistration();
    TestPostFilmWithoutGating();
    TestA2Detector();
    TestLstm();
    std::cout << (gAllPassed ? "\nNamUpstreamFixesTests passed" : "\nNamUpstreamFixesTests FAILED") << std::endl;
    return gAllPassed ? 0 : 1;
}
