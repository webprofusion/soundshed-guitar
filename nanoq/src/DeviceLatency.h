#pragma once

// DeviceLatency - the audio device's round trip as the looper may take it off (IPluginHost::
// GetDeviceLatencySamples), from the figure RtAudio's getStreamLatency() reports.
//
// RtAudio's figure is in samples for every driver but one: WASAPI stores what IAudioClient::
// GetStreamLatency gives it, which is a REFERENCE_TIME in 100 ns units, so at 48 kHz 10 ms reads
// as 100,000 "samples" (RtAudio.cpp, RtApiWasapi::probeDeviceOpen). That one is converted. Past
// that, a figure longer than any real device's round trip is taken to be in some other wrong unit
// and dropped: an overdub shifted by a wrong amount is worse than one not shifted at all.
//
// Pure, so the tests can reach it (tests/StandaloneDeviceTests.cpp).

#include <cmath>

namespace nanoq
{
/// The longest round trip taken as real. A 4096-frame buffer each way at 44.1 kHz with a
/// driver's safety buffers is under 0.25 s.
inline constexpr double kMaxDeviceLatencySeconds = 0.5;

/// `reported` as getStreamLatency() returned it, at the stream's `sampleRate`; `wasapi` when
/// that is in WASAPI's 100 ns units. 0 when there is no stream or the figure is implausible.
[[nodiscard]] inline int SaneDeviceLatencySamples(long long reported, int sampleRate, bool wasapi)
{
    if (reported <= 0 || sampleRate <= 0)
    {
        return 0;
    }

    const double rate = static_cast<double>(sampleRate);
    const double samples = wasapi ? static_cast<double>(reported) * rate / 1.0e7 : static_cast<double>(reported);

    if (samples > kMaxDeviceLatencySeconds * rate)
    {
        return 0;
    }

    return static_cast<int>(std::lround(samples));
}
} // namespace nanoq
