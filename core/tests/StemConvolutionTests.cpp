// Checks the block-wise convolutions the stem separation network runs on (core/cmake/Demucs/BlockConv.hpp)
// against the definition of a convolution, for every kind of shape the network has.

#include <iostream>

#ifdef GUITARFX_ENABLE_STEM_SEPARATION

    #include "../cmake/Demucs/BlockConv.hpp"

    #include <cmath>
    #include <random>
    #include <string>

namespace
{
int gFailures = 0;
std::mt19937 gRandom(1);

float Next()
{
    return std::uniform_real_distribution<float>(-1.0f, 1.0f)(gRandom);
}

template <typename Tensor> Tensor Filled(Tensor tensor)
{
    for (Eigen::Index i = 0; i < tensor.size(); ++i)
    {
        tensor.data()[i] = Next();
    }

    return tensor;
}

float Activate(double value, bool gelu)
{
    return static_cast<float>(gelu ? 0.5 * value * (1.0 + std::erf(value / std::sqrt(2.0))) : value);
}

void Compare(const Eigen::Tensor3dXf& expected, const Eigen::Tensor3dXf& actual, const std::string& name)
{
    for (int d = 0; d < 3; ++d)
    {
        if (expected.dimension(d) != actual.dimension(d))
        {
            std::cerr << "FAIL: " << name << ": dimension " << d << " is " << actual.dimension(d) << ", not "
                      << expected.dimension(d) << "\n";
            ++gFailures;
            return;
        }
    }

    float worst = 0.0f;

    for (Eigen::Index i = 0; i < expected.size(); ++i)
    {
        worst = std::max(worst, std::abs(expected.data()[i] - actual.data()[i]));
    }

    if (!(worst < 2.0e-5f))
    {
        std::cerr << "FAIL: " << name << ": off by " << worst << "\n";
        ++gFailures;
    }
}

/// `extra` is how many rows of zeros the result has past its last output (the library's own habit
/// for dilated kernels, which its callers crop).
template <int in, int out, int kh, int kw, int sh, int sw, int ph, int pw, int dh, int dw>
void CheckConv(int height, int width, int outHeight, int outWidth, int extra, const std::string& name)
{
    const auto x = Filled(Eigen::Tensor3dXf(in, height, width));
    const auto w = Filled(Eigen::Tensor4dXf(out, in, kh, kw));
    const auto b = Filled(Eigen::Tensor1dXf(out));

    for (const bool gelu : {false, true})
    {
        Eigen::Tensor3dXf expected(out, outHeight + extra, outWidth);
        expected.setZero();

        for (int o = 0; o < out; ++o)
        {
            for (int h = 0; h < outHeight; ++h)
            {
                for (int v = 0; v < outWidth; ++v)
                {
                    double sum = b(o);

                    for (int c = 0; c < in; ++c)
                    {
                        for (int i = 0; i < kh; ++i)
                        {
                            for (int j = 0; j < kw; ++j)
                            {
                                const int fromH = h * sh + i * dh - ph;
                                const int fromV = v * sw + j * dw - pw;

                                if (fromH >= 0 && fromH < height && fromV >= 0 && fromV < width)
                                {
                                    sum += static_cast<double>(w(o, c, i, j)) * x(c, fromH, fromV);
                                }
                            }
                        }
                    }

                    expected(o, h, v) = Activate(sum, gelu);
                }
            }
        }

        Compare(expected,
                gelu ? demucscpp::conv2d_fused_gelu<in, out, kh, kw, sh, sw, ph, pw, dh, dw>(x, w, b)
                     : demucscpp::conv2d<in, out, kh, kw, sh, sw, ph, pw, dh, dw>(x, w, b),
                name + (gelu ? " with GELU" : ""));
    }
}

template <int in, int out, int kernel, int stride, int pad>
void CheckTransposed(int height, int width, const std::string& name)
{
    const auto x = Filled(Eigen::Tensor3dXf(in, height, width));
    const auto w = Filled(Eigen::Tensor4dXf(in, out, kernel, 1));
    const auto b = Filled(Eigen::Tensor1dXf(out));
    const int outHeight = (height - 1) * stride + kernel - 2 * pad;

    for (const bool gelu : {false, true})
    {
        Eigen::Tensor3dXf expected(out, outHeight, width);

        for (int o = 0; o < out; ++o)
        {
            for (int v = 0; v < width; ++v)
            {
                for (int h = 0; h < outHeight; ++h)
                {
                    double sum = b(o);

                    for (int from = 0; from < height; ++from)
                    {
                        const int tap = h + pad - from * stride;

                        for (int c = 0; c < in && tap >= 0 && tap < kernel; ++c)
                        {
                            sum += static_cast<double>(w(c, o, tap, 0)) * x(c, from, v);
                        }
                    }

                    expected(o, h, v) = Activate(sum, gelu);
                }
            }
        }

        Compare(expected,
                gelu ? demucscpp::conv2d_tr_fused_gelu<in, out, kernel, 1, stride, 1, pad, 0, 1, 1>(x, w, b)
                     : demucscpp::conv2d_tr<in, out, kernel, 1, stride, 1, pad, 0, 1, 1>(x, w, b),
                name + (gelu ? " with GELU" : ""));
    }
}

/// The 1D forms only move the axes, so they are checked against the 2D ones.
void CheckOneDimensional()
{
    const auto x = Filled(Eigen::Tensor3dXf(3, 5, 1500));
    const auto w = Filled(Eigen::Tensor3dXf(4, 5, 8));
    const auto wt = Filled(Eigen::Tensor3dXf(5, 4, 8));
    const auto b = Filled(Eigen::Tensor1dXf(4));
    const Eigen::Tensor3dXf x2 = x.shuffle(Eigen::array<int, 3>({1, 2, 0}));
    const Eigen::Tensor4dXf w2 = w.reshape(Eigen::array<int, 4>({4, 5, 8, 1}));
    const Eigen::Tensor4dXf wt2 = wt.reshape(Eigen::array<int, 4>({5, 4, 8, 1}));
    const Eigen::array<int, 3> back({2, 0, 1});
    Compare(demucscpp::conv2d<5, 4, 8, 1, 4, 1, 2, 0, 1, 1>(x2, w2, b).shuffle(back),
            demucscpp::conv1d<5, 4, 8, 4, 2, 1>(x, w, b), "1D");
    Compare(demucscpp::conv2d_fused_gelu<5, 4, 8, 1, 4, 1, 2, 0, 1, 1>(x2, w2, b).shuffle(back),
            demucscpp::conv1d_fused_gelu<5, 4, 8, 4, 2, 1>(x, w, b), "1D with GELU");
    Compare(demucscpp::conv2d_tr<5, 4, 8, 1, 4, 1, 0, 0, 1, 1>(x2, wt2, b).shuffle(back),
            demucscpp::conv1d_tr<5, 4, 8, 4, 0, 1>(x, wt, b), "1D transposed");
    Compare(demucscpp::conv2d_tr_fused_gelu<5, 4, 8, 1, 4, 1, 0, 0, 1, 1>(x2, wt2, b).shuffle(back),
            demucscpp::conv1d_tr_fused_gelu<5, 4, 8, 4, 0, 1>(x, wt, b), "1D transposed with GELU");
}
} // namespace

int main()
{
    // Sizes on both sides of the 1024 outputs worked out at a time.
    CheckConv<5, 7, 1, 1, 1, 1, 0, 0, 1, 1>(40, 60, 40, 60, 0, "1x1");
    CheckConv<4, 6, 3, 3, 1, 1, 1, 1, 1, 1>(37, 41, 37, 41, 0, "3x3");
    CheckConv<4, 6, 8, 1, 4, 1, 2, 0, 1, 1>(4800, 1, 1200, 1, 0, "stride 4");
    CheckConv<4, 6, 8, 1, 4, 1, 2, 0, 1, 1>(64, 9, 16, 9, 0, "stride 4, several widths");
    CheckConv<4, 6, 8, 1, 4, 1, 2, 0, 1, 1>(66, 3, 17, 3, 0, "stride 4 with a part left over");
    CheckConv<4, 6, 3, 1, 1, 1, 1, 0, 1, 1>(1030, 2, 1030, 2, 0, "3 taps");
    CheckConv<4, 6, 3, 1, 1, 1, 2, 0, 2, 1>(1030, 2, 1030, 2, 2, "3 taps, dilated");
    CheckTransposed<6, 4, 8, 4, 0>(16, 5, "transposed");
    CheckTransposed<6, 4, 8, 4, 0>(1023, 1, "transposed, one short of a block");
    CheckTransposed<6, 4, 8, 4, 0>(2500, 1, "transposed, long");
    CheckTransposed<6, 4, 8, 4, 2>(300, 2, "transposed, padded");
    CheckTransposed<6, 4, 4, 2, 0>(1, 3, "transposed, one input");
    CheckOneDimensional();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)\n";
        return 1;
    }

    std::cout << "StemConvolutionTests passed.\n";
    return 0;
}

#else

int main()
{
    std::cout << "StemConvolutionTests skipped: this build has no stem separation.\n";
    return 0;
}

#endif
