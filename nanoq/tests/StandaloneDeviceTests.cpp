// The standalone app's device pieces that need no device: the round trip the looper takes off
// (src/DeviceLatency.h), and the queue that carries the engine's MIDI output from the audio
// thread to the port (src/MidiOutQueue.h).

#include "DeviceLatency.h"
#include "MidiOutQueue.h"

#include <array>
#include <cstdint>
#include <iostream>
#include <string>
#include <thread>
#include <vector>

namespace
{
using nanoq::MidiOutQueue;
using nanoq::SaneDeviceLatencySamples;

int gFailures = 0;

void Expect(bool passed, const std::string& what)
{
    if (!passed)
    {
        std::cerr << "[StandaloneDeviceTests] " << what << std::endl;
        ++gFailures;
    }
}

void LatencyInSamplesIsKept()
{
    // An ASIO driver's 64-frame buffer each way plus its safety buffers.
    Expect(SaneDeviceLatencySamples(311, 48000, false) == 311, "a figure in samples is kept");
    Expect(SaneDeviceLatencySamples(24000, 48000, false) == 24000, "half a second is still believed");
}

void NoStreamIsNoLatency()
{
    Expect(SaneDeviceLatencySamples(0, 48000, false) == 0, "nothing reported");
    Expect(SaneDeviceLatencySamples(-5, 48000, false) == 0, "a negative figure");
    Expect(SaneDeviceLatencySamples(256, 0, false) == 0, "no sample rate");
}

void WasapiIsConverted()
{
    // IAudioClient::GetStreamLatency's 10 ms each way, in 100 ns units.
    Expect(SaneDeviceLatencySamples(200000, 48000, true) == 960, "20 ms of WASAPI is 960 samples at 48 kHz");
    Expect(SaneDeviceLatencySamples(200000, 44100, true) == 882, "and 882 at 44.1 kHz");
}

void ImplausibleLatencyIsDropped()
{
    // The same 20 ms read as samples: over four seconds.
    Expect(SaneDeviceLatencySamples(200000, 48000, false) == 0, "100 ns units taken as samples are dropped");
    Expect(SaneDeviceLatencySamples(24001, 48000, false) == 0, "anything over half a second is dropped");
    Expect(SaneDeviceLatencySamples(60000000, 48000, true) == 0, "six seconds of WASAPI is dropped too");
}

void QueueKeepsOrderAndBytes()
{
    MidiOutQueue<4, 8> q;
    const std::array<std::uint8_t, 3> programChange{0xC0, 0x05, 0x00};
    const std::array<std::uint8_t, 5> sysEx{0xF0, 0x7D, 0x01, 0x02, 0xF7};

    Expect(q.Push({programChange.data(), 2}), "a two-byte message goes in");
    Expect(q.Push(sysEx), "a longer one goes in");

    MidiOutQueue<4, 8>::Message m;
    Expect(q.Pop(m) && m.size == 2 && m.bytes[0] == 0xC0 && m.bytes[1] == 0x05, "the first comes out first, whole");
    Expect(q.Pop(m) && m.size == 5 && m.bytes[0] == 0xF0 && m.bytes[4] == 0xF7, "then the second");
    Expect(!q.Pop(m), "then nothing");
}

void QueueDropsWhatDoesNotFit()
{
    MidiOutQueue<2, 4> q;
    const std::array<std::uint8_t, 5> tooLong{0xF0, 1, 2, 3, 0xF7};
    const std::array<std::uint8_t, 3> note{0x90, 60, 100};

    Expect(!q.Push(tooLong), "a message longer than a slot is refused");
    Expect(!q.Push({note.data(), 0}), "an empty one is refused");
    Expect(q.HasRoomFor(2), "an empty queue has room for two");
    Expect(q.Push(note) && q.Push(note), "two fit");
    Expect(!q.HasRoomFor(1), "and then there is no room");
    Expect(!q.Push(note), "a third is dropped");

    MidiOutQueue<2, 4>::Message m;
    Expect(q.Pop(m), "one comes out");
    Expect(q.HasRoomFor(1) && !q.HasRoomFor(2), "which makes room for one");
    Expect(q.Push(note), "and one more goes in, past the end of the slots");
    Expect(q.Pop(m) && q.Pop(m) && !q.Pop(m), "both come out, and no more");
}

void QueueAcrossThreads()
{
    // One producer and one consumer, as the audio and main threads use it: every message that
    // went in comes out once, in order, with its bytes intact.
    MidiOutQueue<16, 4> q;
    constexpr int kCount = 200000;
    std::vector<int> seen;
    seen.reserve(kCount);

    std::thread producer([&] {
        for (int i = 0; i < kCount;)
        {
            const std::array<std::uint8_t, 3> m{static_cast<std::uint8_t>(i & 0x7F),
                                                static_cast<std::uint8_t>((i >> 7) & 0x7F),
                                                static_cast<std::uint8_t>((i >> 14) & 0x7F)};

            if (q.Push(m))
            {
                ++i;
            }
        }
    });

    MidiOutQueue<16, 4>::Message m;

    while (static_cast<int>(seen.size()) < kCount)
    {
        if (q.Pop(m))
        {
            seen.push_back(m.bytes[0] | (m.bytes[1] << 7) | (m.bytes[2] << 14));
        }
    }

    producer.join();
    bool inOrder = true;

    for (int i = 0; i < kCount; ++i)
    {
        inOrder = inOrder && seen[static_cast<std::size_t>(i)] == i;
    }

    Expect(inOrder, "every message crossed the threads once, in order");
    Expect(!q.Pop(m), "and the queue is empty after");
}
} // namespace

int main()
{
    LatencyInSamplesIsKept();
    NoStreamIsNoLatency();
    WasapiIsConverted();
    ImplausibleLatencyIsDropped();
    QueueKeepsOrderAndBytes();
    QueueDropsWhatDoesNotFit();
    QueueAcrossThreads();

    if (gFailures > 0)
    {
        std::cerr << "[StandaloneDeviceTests] " << gFailures << " failure(s)" << std::endl;
        return 1;
    }

    std::cout << "[StandaloneDeviceTests] all passed" << std::endl;
    return 0;
}
