// The convolutions of demucs.cpp (sevagh/demucs.cpp, MIT), in place of its conv.hpp.
//
// The original copies the whole input out once per kernel tap and multiplies that by the weights in
// one go. The last frequency decoder needs over 1 GB for it, three quarters of it the zeros between a
// transposed convolution's strides. Here the copy is made for a block of outputs at a time, and the
// zeros are left out: the same sums from a few megabytes, and with fewer multiplications.
//
// CMakeLists.txt includes this ahead of every source of the library. It takes conv.hpp's include
// guard, so the original is then skipped. Check it against conv.hpp when the library is updated.

#ifndef CONV_HPP
#define CONV_HPP

#include "model.hpp"
#include "tensor.hpp"

#include <Eigen/Dense>
#include <algorithm>
#include <array>
#include <cmath>
#include <unsupported/Eigen/CXX11/Tensor>

namespace demucscpp
{
namespace blockconv
{
// Outputs worked out at a time. Large enough for a fast matrix product.
constexpr int kBlock = 1024;

inline float Gelu(float value)
{
    return 0.5f * value * (1.0f + std::erf(value / std::sqrt(2.0f)));
}

// Output length along one axis, rounded as in the original.
inline int OutputLength(int input, int kernel, int stride, int pad, int dilation)
{
    return static_cast<int>(
               std::ceil(static_cast<float>(input + 2 * pad - dilation * (kernel - 1) - 1) / static_cast<float>(stride))) +
           1;
}

template <bool gelu> void Finish(Eigen::Ref<Eigen::MatrixXf, 0, Eigen::OuterStride<>> out, const Eigen::Tensor1dXf& bias)
{
    for (Eigen::Index column = 0; column < out.cols(); ++column)
    {
        for (Eigen::Index channel = 0; channel < out.rows(); ++channel)
        {
            const float value = out(channel, column) + bias(channel);
            out(channel, column) = gelu ? Gelu(value) : value;
        }
    }
}

template <bool gelu, int in_channels, int out_channels, int kernel_height, int kernel_width, int stride_height,
          int stride_width, int pad_height, int pad_width, int dilation_height, int dilation_width>
Eigen::Tensor3dXf Conv(const Eigen::Tensor3dXf& x, const Eigen::Tensor4dXf& w, const Eigen::Tensor1dXf& b)
{
    constexpr int kTaps = kernel_height * kernel_width;
    const int in_height = static_cast<int>(x.dimension(1));
    const int in_width = static_cast<int>(x.dimension(2));

    // The original leaves dilation out of the output's size: what is past the end stays 0.
    const int out_height = OutputLength(in_height, kernel_height, stride_height, pad_height, 1);
    const int out_width = OutputLength(in_width, kernel_width, stride_width, pad_width, 1);
    const int height = std::min(out_height, OutputLength(in_height, kernel_height, stride_height, pad_height, dilation_height));
    const int width = std::min(out_width, OutputLength(in_width, kernel_width, stride_width, pad_width, dilation_width));

    Eigen::MatrixXf weights(out_channels, in_channels * kTaps);

    for (int kh = 0; kh < kernel_height; ++kh)
    {
        for (int kw = 0; kw < kernel_width; ++kw)
        {
            for (int c = 0; c < in_channels; ++c)
            {
                for (int o = 0; o < out_channels; ++o)
                {
                    weights(o, (kh * kernel_width + kw) * in_channels + c) = w(o, c, kh, kw);
                }
            }
        }
    }

    Eigen::Tensor3dXf y(out_channels, out_height, out_width);
    y.setZero();
    Eigen::MatrixXf taps(in_channels * kTaps, std::min(kBlock, height * width));

    // Outputs in the order they have in memory: down the height, then along the width. One block can
    // span several widths.
    for (int first = 0; first < height * width; first += kBlock)
    {
        const int count = std::min(kBlock, height * width - first);

        for (int i = 0; i < count; ++i)
        {
            const int h = (first + i) % height;
            const int v = (first + i) / height;
            float* to = taps.data() + static_cast<Eigen::Index>(i) * taps.rows();

            for (int kh = 0; kh < kernel_height; ++kh)
            {
                const int from_h = h * stride_height + kh * dilation_height - pad_height;

                for (int kw = 0; kw < kernel_width; ++kw, to += in_channels)
                {
                    const int from_w = v * stride_width + kw * dilation_width - pad_width;

                    if (from_h >= 0 && from_h < in_height && from_w >= 0 && from_w < in_width)
                    {
                        std::copy_n(&x(0, from_h, from_w), in_channels, to);
                    }
                    else
                    {
                        std::fill_n(to, in_channels, 0.0f);
                    }
                }
            }
        }

        if (height == out_height)
        {
            Eigen::Map<Eigen::MatrixXf, 0, Eigen::OuterStride<>> out(
                y.data() + static_cast<Eigen::Index>(first) * out_channels, out_channels, count,
                Eigen::OuterStride<>(out_channels));
            out.noalias() = weights * taps.leftCols(count);
            Finish<gelu>(out, b);
        }
        else
        {
            Eigen::MatrixXf out = weights * taps.leftCols(count);
            Finish<gelu>(out, b);

            for (int i = 0; i < count; ++i)
            {
                std::copy_n(out.data() + static_cast<Eigen::Index>(i) * out_channels, out_channels,
                            &y(0, (first + i) % height, (first + i) / height));
            }
        }
    }

    return y;
}

// Transposed, along the height only. An output takes every stride-th tap of the kernel, so the outputs
// are worked out in `stride` groups, each with its own taps. All the groups read the same inputs.
template <bool gelu, int in_channels, int out_channels, int kernel_height, int kernel_width, int stride_height,
          int stride_width, int pad_height, int pad_width, int dilation_height, int dilation_width>
Eigen::Tensor3dXf ConvTransposed(const Eigen::Tensor3dXf& x, const Eigen::Tensor4dXf& w, const Eigen::Tensor1dXf& b)
{
    static_assert(kernel_width == 1 && stride_width == 1 && pad_width == 0 && dilation_height == 1 && dilation_width == 1,
                  "only the shapes the network has");
    static_assert(kernel_height % stride_height == 0, "every group needs the same number of taps");
    constexpr int kTaps = kernel_height / stride_height;
    const int in_height = static_cast<int>(x.dimension(1));
    const int width = static_cast<int>(x.dimension(2));
    const int out_height = (in_height - 1) * stride_height + kernel_height - 2 * pad_height;

    // Weights are stored as (in, out, height, width).
    std::array<Eigen::MatrixXf, stride_height> weights;

    for (int group = 0; group < stride_height; ++group)
    {
        weights[group].resize(out_channels, in_channels * kTaps);

        for (int tap = 0; tap < kTaps; ++tap)
        {
            for (int c = 0; c < in_channels; ++c)
            {
                for (int o = 0; o < out_channels; ++o)
                {
                    weights[group](o, tap * in_channels + c) = w(c, o, group + tap * stride_height, 0);
                }
            }
        }
    }

    Eigen::Tensor3dXf y(out_channels, out_height, width);
    y.setZero();

    // Output h, padding included, is step * stride + group, and takes inputs step, step - 1, ...
    const int steps = in_height + kTaps - 1;
    Eigen::MatrixXf taps(in_channels * kTaps, std::min(kBlock, steps));

    for (int v = 0; v < width; ++v)
    {
        for (int first = 0; first < steps; first += kBlock)
        {
            const int count = std::min(kBlock, steps - first);

            for (int i = 0; i < count; ++i)
            {
                float* to = taps.data() + static_cast<Eigen::Index>(i) * taps.rows();

                for (int tap = 0; tap < kTaps; ++tap, to += in_channels)
                {
                    const int from = first + i - tap;

                    if (from >= 0 && from < in_height)
                    {
                        std::copy_n(&x(0, from, v), in_channels, to);
                    }
                    else
                    {
                        std::fill_n(to, in_channels, 0.0f);
                    }
                }
            }

            for (int group = 0; group < stride_height; ++group)
            {
                // The steps whose output is inside the padding.
                int begin = first;
                int end = first + count;

                while (begin < end && begin * stride_height + group < pad_height)
                {
                    ++begin;
                }

                while (end > begin && (end - 1) * stride_height + group - pad_height >= out_height)
                {
                    --end;
                }

                if (begin == end)
                {
                    continue;
                }

                Eigen::Map<Eigen::MatrixXf, 0, Eigen::OuterStride<>> out(
                    &y(0, begin * stride_height + group - pad_height, v), out_channels, end - begin,
                    Eigen::OuterStride<>(static_cast<Eigen::Index>(out_channels) * stride_height));
                out.noalias() = weights[group] * taps.middleCols(begin - first, end - begin);
                Finish<gelu>(out, b);
            }
        }
    }

    return y;
}

// A 1D convolution over (width, channels, height), as one over (channels, height, width).
template <typename Convolution>
Eigen::Tensor3dXf Along(const Eigen::Tensor3dXf& x, const Eigen::Tensor3dXf& w, Convolution&& convolution)
{
    const Eigen::Tensor4dXf w_4d = w.reshape(Eigen::array<int, 4>{
        {static_cast<int>(w.dimension(0)), static_cast<int>(w.dimension(1)), static_cast<int>(w.dimension(2)), 1}});
    Eigen::Tensor3dXf y;
    {
        const Eigen::Tensor3dXf shuffled = x.shuffle(Eigen::array<int, 3>({1, 2, 0}));
        y = convolution(shuffled, w_4d);
    }
    return y.shuffle(Eigen::array<int, 3>({2, 0, 1}));
}
} // namespace blockconv

template <int in_channels, int out_channels, int kernel_height, int kernel_width, int stride_height, int stride_width,
          int pad_height, int pad_width, int dilation_height, int dilation_width>
Eigen::Tensor3dXf conv2d(const Eigen::Tensor3dXf& x, const Eigen::Tensor4dXf& w, const Eigen::Tensor1dXf& b)
{
    return blockconv::Conv<false, in_channels, out_channels, kernel_height, kernel_width, stride_height, stride_width,
                           pad_height, pad_width, dilation_height, dilation_width>(x, w, b);
}

template <int in_channels, int out_channels, int kernel_height, int kernel_width, int stride_height, int stride_width,
          int pad_height, int pad_width, int dilation_height, int dilation_width>
Eigen::Tensor3dXf conv2d_fused_gelu(const Eigen::Tensor3dXf& x, const Eigen::Tensor4dXf& w, const Eigen::Tensor1dXf& b)
{
    return blockconv::Conv<true, in_channels, out_channels, kernel_height, kernel_width, stride_height, stride_width,
                           pad_height, pad_width, dilation_height, dilation_width>(x, w, b);
}

template <int in_channels, int out_channels, int kernel_height, int kernel_width, int stride_height, int stride_width,
          int pad_height, int pad_width, int dilation_height, int dilation_width>
Eigen::Tensor3dXf conv2d_tr(const Eigen::Tensor3dXf& x, const Eigen::Tensor4dXf& w, const Eigen::Tensor1dXf& b)
{
    return blockconv::ConvTransposed<false, in_channels, out_channels, kernel_height, kernel_width, stride_height,
                                     stride_width, pad_height, pad_width, dilation_height, dilation_width>(x, w, b);
}

template <int in_channels, int out_channels, int kernel_height, int kernel_width, int stride_height, int stride_width,
          int pad_height, int pad_width, int dilation_height, int dilation_width>
Eigen::Tensor3dXf conv2d_tr_fused_gelu(const Eigen::Tensor3dXf& x, const Eigen::Tensor4dXf& w,
                                       const Eigen::Tensor1dXf& b)
{
    return blockconv::ConvTransposed<true, in_channels, out_channels, kernel_height, kernel_width, stride_height,
                                     stride_width, pad_height, pad_width, dilation_height, dilation_width>(x, w, b);
}

template <int in_channels, int out_channels, int kernel_size, int stride, int pad, int dilation>
Eigen::Tensor3dXf conv1d(const Eigen::Tensor3dXf& x, const Eigen::Tensor3dXf& w, const Eigen::Tensor1dXf& b)
{
    return blockconv::Along(x, w, [&b](const Eigen::Tensor3dXf& x_2d, const Eigen::Tensor4dXf& w_2d) {
        return conv2d<in_channels, out_channels, kernel_size, 1, stride, 1, pad, 0, dilation, 1>(x_2d, w_2d, b);
    });
}

template <int in_channels, int out_channels, int kernel_size, int stride, int pad, int dilation>
Eigen::Tensor3dXf conv1d_fused_gelu(const Eigen::Tensor3dXf& x, const Eigen::Tensor3dXf& w, const Eigen::Tensor1dXf& b)
{
    return blockconv::Along(x, w, [&b](const Eigen::Tensor3dXf& x_2d, const Eigen::Tensor4dXf& w_2d) {
        return conv2d_fused_gelu<in_channels, out_channels, kernel_size, 1, stride, 1, pad, 0, dilation, 1>(x_2d, w_2d,
                                                                                                           b);
    });
}

template <int in_channels, int out_channels, int kernel_size, int stride, int pad, int dilation>
Eigen::Tensor3dXf conv1d_tr(const Eigen::Tensor3dXf& x, const Eigen::Tensor3dXf& w, const Eigen::Tensor1dXf& b)
{
    return blockconv::Along(x, w, [&b](const Eigen::Tensor3dXf& x_2d, const Eigen::Tensor4dXf& w_2d) {
        return conv2d_tr<in_channels, out_channels, kernel_size, 1, stride, 1, pad, 0, dilation, 1>(x_2d, w_2d, b);
    });
}

template <int in_channels, int out_channels, int kernel_size, int stride, int pad, int dilation>
Eigen::Tensor3dXf conv1d_tr_fused_gelu(const Eigen::Tensor3dXf& x, const Eigen::Tensor3dXf& w,
                                       const Eigen::Tensor1dXf& b)
{
    return blockconv::Along(x, w, [&b](const Eigen::Tensor3dXf& x_2d, const Eigen::Tensor4dXf& w_2d) {
        return conv2d_tr_fused_gelu<in_channels, out_channels, kernel_size, 1, stride, 1, pad, 0, dilation, 1>(
            x_2d, w_2d, b);
    });
}
} // namespace demucscpp

#endif // CONV_HPP
