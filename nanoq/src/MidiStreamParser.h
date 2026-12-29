#pragma once

// MidiStreamParser - MIDI 1.0 bytes from a port, as whole channel messages.
//
// Android hands an app a port's bytes as they came, not one message at a time: a buffer can hold
// several messages, a message can be split across two, and a sender may leave out a repeated status
// byte (running status). One parser per port, used on the thread the port's bytes arrive on.
//
// System messages are left out: SysEx, clock and the rest drive nothing in the engine. Pure, so the
// tests can reach it (tests/MidiDeviceTests.cpp).

#include <cstdint>
#include <span>

namespace nanoq
{
struct MidiMessage
{
    std::uint8_t status = 0;
    std::uint8_t data1 = 0;
    std::uint8_t data2 = 0; // 0 for a message with one data byte
};

class MidiStreamParser
{
  public:
    /// Calls `emit(const MidiMessage&)` for each channel message `bytes` completes.
    template <typename Emit> void Parse(std::span<const std::uint8_t> bytes, Emit&& emit)
    {
        for (const auto byte : bytes)
        {
            if (byte >= 0xF8)
            {
                // Real-time bytes may come anywhere, even inside another message, and end nothing.
                continue;
            }

            if (byte >= 0xF0)
            {
                // A SysEx or another system message: it ends running status, so the data bytes
                // that follow belong to it and are dropped below.
                mStatus = 0;
                continue;
            }

            if (byte >= 0x80)
            {
                mStatus = byte;
                mHasData1 = false;
                continue;
            }

            if (mStatus == 0)
            {
                continue;
            }

            const auto kind = mStatus & 0xF0;
            const bool oneDataByte = kind == 0xC0 || kind == 0xD0;

            if (oneDataByte)
            {
                emit(MidiMessage{mStatus, byte, 0});
            }
            else if (!mHasData1)
            {
                mData1 = byte;
                mHasData1 = true;
            }
            else
            {
                mHasData1 = false;
                emit(MidiMessage{mStatus, mData1, byte});
            }
        }
    }

  private:
    std::uint8_t mStatus = 0; // the message under way, or running status; 0 for none
    std::uint8_t mData1 = 0;
    bool mHasData1 = false;
};
} // namespace nanoq
