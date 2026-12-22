#pragma once

/**
 * InterruptibleIo.h — breaking off a file or folder call another thread is waiting in.
 *
 * Windows takes about 20 seconds to give up on a server that is switched off, and a thread in such
 * a call sees no stop flag until it returns. Whoever has to wait for that thread can break the call
 * off instead. It then fails like any other, so the thread must ask whether it is still wanted
 * before it takes the failure to mean anything.
 *
 * Only calls made between Enter() and Leave() are broken off: a database write must never be.
 *
 * Only Windows has a way to do this. Elsewhere the wait lasts as long as the call.
 */

#include <chrono>
#include <condition_variable>
#include <mutex>
#include <utility>
#include <vector>

namespace guitarfx::util
{
class InterruptibleIo
{
  public:
    class Worker;

    /// While this lives, the call its thread is waiting in may be broken off.
    class [[nodiscard]] Section
    {
      public:
        explicit Section(Worker& worker);
        ~Section();
        Section(const Section&) = delete;
        Section& operator=(const Section&) = delete;

        void Leave();

      private:
        Worker* mWorker;
    };

    /// The calling thread, for as long as this lives. For use on that thread only.
    class Worker
    {
      public:
        explicit Worker(InterruptibleIo& owner);
        ~Worker();
        Worker(const Worker&) = delete;
        Worker& operator=(const Worker&) = delete;

        /// Sections do not nest.
        Section Enter()
        {
            return Section(*this);
        }

        template <class Call> void Run(Call&& call)
        {
            const Section section(*this);
            std::forward<Call>(call)();
        }

      private:
        friend class InterruptibleIo;
        friend class Section;

        InterruptibleIo& mOwner;
        void* mThread = nullptr;
        bool mInside = false;
    };

    InterruptibleIo() = default;
    InterruptibleIo(const InterruptibleIo&) = delete;
    InterruptibleIo& operator=(const InterruptibleIo&) = delete;

    /// Breaks off the call every worker in a section is waiting in, if it is in one.
    void Interrupt();

    /// Waits on `cv` until `done`, breaking off calls all the while: one that starts just after an
    /// Interrupt() is caught by the next.
    template <class Done>
    void InterruptUntil(std::unique_lock<std::mutex>& lock, std::condition_variable& cv, Done done)
    {
        while (!done())
        {
            Interrupt();
            cv.wait_for(lock, std::chrono::milliseconds(10), done);
        }
    }

  private:
    /// Held while a section starts or ends and while calls are broken off, so a worker cannot
    /// leave its section and start something else in between.
    std::mutex mMutex;
    std::vector<Worker*> mWorkers;
};
} // namespace guitarfx::util
