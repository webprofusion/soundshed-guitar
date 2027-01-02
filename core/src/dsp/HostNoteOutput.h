#pragma once

#include "dsp/NoteEvents.h"

#include <algorithm>
#include <array>
#include <cstddef>
#include <span>

namespace guitarfx
{
/**
 * Notes on their way out of the app: to the DAW, for an instrument or effect on another track or
 * after this plugin, or to the standalone's MIDI output.
 *
 * It is the player at the end of every chain. The mixer adds the blocks of each source that asks
 * for it (NoteBlock::toHost) among the chains being played, and one NotePlayer turns them into
 * MIDI, so a source that is bypassed, switched off, muted or swapped out with its preset has its
 * notes let go like a hosted instrument's.
 *
 * Take() says the messages are on their way. Messages nobody took are forgotten and the next block
 * works out afresh what the receiver is missing, so nothing hangs when a queue was full.
 *
 * Audio thread only, and nothing here allocates or locks.
 */
class HostNoteOutput
{
  public:
    static constexpr std::size_t kMaxMessages = NotePlayer::kMaxMessages;

    /// The start of a host block.
    void BeginBlock()
    {
        if (mCount > 0)
        {
            mPlayer = mDelivered;
            mActive = true;
        }

        mCount = 0;
        mOffset = 0;
        mSourceCount = 0;
    }

    /// A source that ran in the chunk being processed; it must stay put until EndChunk().
    void Add(const NoteBlock* source)
    {
        if (source && mSourceCount < mSources.size())
        {
            mSources[mSourceCount] = source;
            ++mSourceCount;
        }
    }

    /// The end of `numSamples` of the block: all of it, or a piece of one larger than the chains
    /// were prepared for.
    void EndChunk(int numSamples)
    {
        const std::span<const NoteBlock* const> sources(mSources.data(), mSourceCount);

        // Nearly every block: nothing is sending, and nothing sent is still sounding.
        if (!sources.empty() || mActive)
        {
            const auto messages = mPlayer.Build(sources, numSamples);

            // Short of room, none of it: the next chunk builds from the same place.
            if (mCount + messages.size() <= mMessages.size())
            {
                for (NoteMidiMessage message : messages)
                {
                    message.sampleOffset += mOffset;
                    mMessages[mCount] = message;
                    ++mCount;
                }

                mPlayer.Commit();
                mActive = !sources.empty() || mPlayer.Dropped() > 0;
            }
        }

        mOffset += std::max(0, numSamples);
        mSourceCount = 0;
    }

    /// A block the chains do not run, since the host bypasses the plugin: lets every note go.
    void Release()
    {
        BeginBlock();
        EndChunk(1);
    }

    /// The block's messages in time order, valid until the next block; none, and nothing taken,
    /// when there are more than `room`.
    [[nodiscard]] std::span<const NoteMidiMessage> Take(std::size_t room)
    {
        if (mCount == 0 || mCount > room)
        {
            return {};
        }

        mDelivered = mPlayer;
        const std::size_t count = mCount;
        mCount = 0;
        return {mMessages.data(), count};
    }

  private:
    NotePlayer mPlayer;
    NotePlayer mDelivered; ///< the player as of the last messages taken
    std::array<const NoteBlock*, NotePlayer::kMaxSources> mSources{};
    std::array<NoteMidiMessage, kMaxMessages> mMessages{};
    std::size_t mSourceCount = 0;
    std::size_t mCount = 0;
    int mOffset = 0;
    /// A source was sending, so there may be notes, bends or an MPE zone to take back.
    bool mActive = false;
};
} // namespace guitarfx
