#include "util/InterruptibleIo.h"

#ifdef _WIN32
    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #include <windows.h>
#endif

#include <algorithm>

namespace guitarfx::util
{
InterruptibleIo::Section::Section(Worker& worker) : mWorker(&worker)
{
    const std::lock_guard<std::mutex> lock(worker.mOwner.mMutex);
    worker.mInside = true;
}

InterruptibleIo::Section::~Section()
{
    Leave();
}

void InterruptibleIo::Section::Leave()
{
    if (mWorker != nullptr)
    {
        const std::lock_guard<std::mutex> lock(mWorker->mOwner.mMutex);
        mWorker->mInside = false;
        mWorker = nullptr;
    }
}

InterruptibleIo::Worker::Worker(InterruptibleIo& owner) : mOwner(owner)
{
#ifdef _WIN32
    // The right CancelSynchronousIo asks for.
    mThread = ::OpenThread(THREAD_TERMINATE, FALSE, ::GetCurrentThreadId());
#endif
    const std::lock_guard<std::mutex> lock(mOwner.mMutex);
    mOwner.mWorkers.push_back(this);
}

InterruptibleIo::Worker::~Worker()
{
    {
        const std::lock_guard<std::mutex> lock(mOwner.mMutex);
        mOwner.mWorkers.erase(std::remove(mOwner.mWorkers.begin(), mOwner.mWorkers.end(), this), mOwner.mWorkers.end());
    }
#ifdef _WIN32

    if (mThread != nullptr)
    {
        ::CloseHandle(mThread);
    }

#endif
}

void InterruptibleIo::Interrupt()
{
#ifdef _WIN32
    const std::lock_guard<std::mutex> lock(mMutex);

    for (const auto* worker : mWorkers)
    {
        if (worker->mInside && worker->mThread != nullptr)
        {
            // Fails when the thread is in no call at this moment, which is fine.
            ::CancelSynchronousIo(worker->mThread);
        }
    }

#endif
}
} // namespace guitarfx::util
