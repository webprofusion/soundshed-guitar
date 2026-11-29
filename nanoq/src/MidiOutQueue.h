#pragma once

// MidiOutQueue - MIDI messages from the audio thread to the thread that sends them to a port.
//
// The standalone app's MIDI output (StandaloneDevices) is an RtMidi port, and sending to one can
// block (a SysEx on Windows waits for the driver to finish with it), so the audio thread never
// sends. It copies what the engine has for the MIDI output (the controller display's SysEx, a
// setlist pick) in here, and the main thread takes it out and sends it.
//
// One producer and one consumer, lock-free, with fixed slots: Push never allocates or blocks,
// and a message that does not fit, or finds the queue full, is dropped. Pure, so the tests can
// reach it (tests/StandaloneDeviceTests.cpp).

#include <algorithm>
#include <array>
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <span>

namespace nanoq
{
template <std::size_t Capacity, std::size_t MaxBytes> class MidiOutQueue
{
    static_assert(Capacity >= 2 && (Capacity & (Capacity - 1)) == 0, "Capacity is a power of two");
    static_assert(MaxBytes > 0 && MaxBytes <= 255, "a message's size is kept in a byte");

  public:
    struct Message
    {
        std::array<std::uint8_t, MaxBytes> bytes{};
        std::uint8_t size = 0;

        [[nodiscard]] std::span<const std::uint8_t> Bytes() const
        {
            return {bytes.data(), size};
        }
    };

    /// The producer's: whether `count` more messages would all fit, so that messages that belong
    /// together (a Bank Select and its Program Change) go in together or not at all.
    [[nodiscard]] bool HasRoomFor(std::size_t count) const
    {
        const auto head = mHead.load(std::memory_order_relaxed);
        const auto tail = mTail.load(std::memory_order_acquire);
        return Capacity - (head - tail) >= count;
    }

    /// The producer's: copies `message` in. False, keeping nothing, when it is empty, longer than
    /// MaxBytes, or the queue is full.
    bool Push(std::span<const std::uint8_t> message)
    {
        if (message.empty() || message.size() > MaxBytes)
        {
            return false;
        }

        const auto head = mHead.load(std::memory_order_relaxed);

        if (head - mTail.load(std::memory_order_acquire) >= Capacity)
        {
            return false;
        }

        auto& slot = mSlots[head & (Capacity - 1)];
        std::copy(message.begin(), message.end(), slot.bytes.begin());
        slot.size = static_cast<std::uint8_t>(message.size());
        mHead.store(head + 1, std::memory_order_release);
        return true;
    }

    /// The consumer's: the oldest message into `out`. False when there is none.
    bool Pop(Message& out)
    {
        const auto tail = mTail.load(std::memory_order_relaxed);

        if (tail == mHead.load(std::memory_order_acquire))
        {
            return false;
        }

        out = mSlots[tail & (Capacity - 1)];
        mTail.store(tail + 1, std::memory_order_release);
        return true;
    }

  private:
    // Free-running counters: their difference is how many are queued, and an unsigned wrap keeps
    // that right.
    alignas(64) std::atomic<std::size_t> mHead{0}; // the producer's
    alignas(64) std::atomic<std::size_t> mTail{0}; // the consumer's
    std::array<Message, Capacity> mSlots{};
};
} // namespace nanoq
