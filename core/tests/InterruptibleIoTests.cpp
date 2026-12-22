/**
 * InterruptibleIoTests.cpp — closing while a folder worker is stuck in a file call.
 *
 * A server that is switched off holds such a call for about 20 seconds. Here an oplock does it
 * instead, with no network: opening a file waits until whoever holds its oplock lets go, which
 * these tests do only at the end. Windows only, like the breaking off itself.
 */

#include <iostream>

#ifndef _WIN32

int main()
{
    std::cout << "InterruptibleIoTests: only Windows can break off a file call\n";
    return 0;
}

#else

    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #include <windows.h>
    #include <winioctl.h>

    #include <atomic>
    #include <chrono>
    #include <filesystem>
    #include <functional>
    #include <future>
    #include <string>
    #include <thread>
    #include <vector>

    #include <nlohmann/json.hpp>

    #include "LocalIndexTestSupport.h"
    #include "MessageHandlerRegistry.h"
    #include "controller/LocalFolderIndexer.h"
    #include "controller/ResourceFolderScanner.h"
    #include "resources/ResourceLibrary.h"
    #include "storage/LocalResourceIndex.h"
    #include "util/InterruptibleIo.h"
    #include "util/PathEncoding.h"

using namespace guitarfx;
using namespace std::chrono_literals;
using test::Expect;

namespace
{
/// Far more than closing takes, far less than the stuck call would last.
constexpr auto kPromptly = 5s;

/// Holds the file so that the next thread to open it for reading waits.
class StuckFile
{
  public:
    explicit StuckFile(const std::filesystem::path& path)
        : mFile(::CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                              nullptr, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, nullptr))
    {
        mAsked.hEvent = ::CreateEventW(nullptr, TRUE, FALSE, nullptr);
        mHeld =
            mFile != INVALID_HANDLE_VALUE &&
            ::DeviceIoControl(mFile, FSCTL_REQUEST_OPLOCK_LEVEL_1, nullptr, 0, nullptr, 0, nullptr, &mAsked) == FALSE &&
            ::GetLastError() == ERROR_IO_PENDING;
    }

    ~StuckFile()
    {
        LetGo();
        ::CloseHandle(mAsked.hEvent);
    }

    StuckFile(const StuckFile&) = delete;
    StuckFile& operator=(const StuckFile&) = delete;

    [[nodiscard]] bool Held() const
    {
        return mHeld;
    }

    /// True once somebody is waiting to open it.
    [[nodiscard]] bool SomebodyWaits() const
    {
        return ::WaitForSingleObject(mAsked.hEvent, 10000) == WAIT_OBJECT_0;
    }

    void LetGo()
    {
        if (mFile != INVALID_HANDLE_VALUE)
        {
            ::CloseHandle(mFile);
            mFile = INVALID_HANDLE_VALUE;
            ::WaitForSingleObject(mAsked.hEvent, mHeld ? 10000 : 0);
        }
    }

  private:
    HANDLE mFile;
    OVERLAPPED mAsked{};
    bool mHeld = false;
};

/// Runs `close` while `file` is stuck; lets the file go in the end, so a failure does not hang.
bool ClosesPromptly(StuckFile& file, const std::function<void()>& close, const std::string& what)
{
    auto closing = std::async(std::launch::async, close);
    const bool prompt = closing.wait_for(kPromptly) == std::future_status::ready;
    file.LetGo();
    closing.wait();
    return Expect(prompt, what + " should not wait for a file call that is stuck");
}

/// Only what a worker does in a section is broken off.
bool TestOnlySectionsAreBrokenOff()
{
    HANDLE readEnd = nullptr;
    HANDLE writeEnd = nullptr;

    if (!Expect(::CreatePipe(&readEnd, &writeEnd, nullptr, 0) != FALSE, "could not make a pipe"))
    {
        return false;
    }

    util::InterruptibleIo io;
    std::atomic<DWORD> insideError{0};
    std::atomic<bool> insideDone{false};
    std::atomic<bool> outsideRead{false};
    std::thread worker([&] {
        util::InterruptibleIo::Worker self(io);
        char byte = 0;
        DWORD got = 0;
        self.Run([&] {
            if (::ReadFile(readEnd, &byte, 1, &got, nullptr) == FALSE)
            {
                insideError = ::GetLastError();
            }
        });
        insideDone = true;
        outsideRead = ::ReadFile(readEnd, &byte, 1, &got, nullptr) != FALSE && got == 1 && byte == 'x';
    });

    const auto until = std::chrono::steady_clock::now() + kPromptly;

    while (!insideDone && std::chrono::steady_clock::now() < until)
    {
        io.Interrupt();
        std::this_thread::sleep_for(5ms);
    }

    bool ok = Expect(insideDone, "a read in a section should be broken off");

    if (!insideDone)
    {
        DWORD wrote = 0;
        ::WriteFile(writeEnd, "x", 1, &wrote, nullptr);
    }

    // The worker is in its second read by now, outside any section.
    for (int i = 0; i < 20; ++i)
    {
        std::this_thread::sleep_for(5ms);
        io.Interrupt();
    }

    DWORD wrote = 0;
    ::WriteFile(writeEnd, "x", 1, &wrote, nullptr);
    worker.join();
    ok &= Expect(insideError == ERROR_OPERATION_ABORTED, "the read should say it was broken off");
    ok &= Expect(outsideRead, "a read outside a section should be left alone");
    ::CloseHandle(readEnd);
    ::CloseHandle(writeEnd);
    return ok;
}

/// The indexer, stuck on a file it is reading: it closes, and leaves the index as it was.
bool TestIndexerCloses()
{
    test::IndexTempDir tmp;
    const auto folder = tmp.path / "folder";
    test::WriteSmallWav(folder / "Known.wav", 101);

    storage::LocalResourceIndex index;
    std::string error;

    if (!Expect(index.Open(tmp.path / "local-index.db", error), "Open failed: " + error))
    {
        return false;
    }

    const std::vector<IndexedFolderRoot> roots = {{"root-1", folder}};
    LocalFolderIndexer indexer([](const std::string&) {}, index, true);
    indexer.IndexRootsSynchronously(roots);
    test::WriteSmallWav(folder / "New.wav", 202);
    StuckFile stuck(folder / "New.wav");

    if (!Expect(stuck.Held(), "could not hold the file (is the temp folder on NTFS?)"))
    {
        return false;
    }

    indexer.RequestIndexRoots(roots);
    bool ok = Expect(stuck.SomebodyWaits(), "the indexer should be reading the new file");
    ok &= ClosesPromptly(stuck, [&] { indexer.Shutdown(); }, "the indexer");
    const auto known = index.GetLocationFastChecksForRoot("root-1");
    ok &= Expect(known.size() == 1 && known.begin()->second.status == "present",
                 "a scan that was broken off should leave the index as it was");
    return ok;
}

/// The Folder tab's workers: one hashing a file, and one reading a listed file's details.
bool TestScannerCloses(const std::string& what, const std::function<nlohmann::json(const std::filesystem::path&)>& ask)
{
    test::IndexTempDir tmp;
    const auto file = tmp.path / "folder" / "Cab.wav";
    test::WriteSmallWav(file, 303);
    StuckFile stuck(file);

    if (!Expect(stuck.Held(), "could not hold the file (is the temp folder on NTFS?)"))
    {
        return false;
    }

    ResourceLibrary library;
    MessageHandlerRegistry registry;
    ResourceFolderScanner scanner([](const std::string&) {}, library);
    scanner.RegisterMessageHandlers(registry);
    registry.Dispatch(what, ask(file));
    bool ok = Expect(stuck.SomebodyWaits(), what + " should be reading the file");
    ok &= ClosesPromptly(stuck, [&] { scanner.Shutdown(); }, what);
    return ok;
}
} // namespace

int main()
{
    int failures = TestOnlySectionsAreBrokenOff() ? 0 : 1;
    failures += TestIndexerCloses() ? 0 : 1;
    failures += TestScannerCloses("hashResourceFile",
                                  [](const std::filesystem::path& file) {
                                      return nlohmann::json{{"path", util::PathToUtf8(file)}, {"resourceType", "ir"}};
                                  })
                    ? 0
                    : 1;
    failures += TestScannerCloses("listResourceFolder",
                                  [](const std::filesystem::path& file) {
                                      return nlohmann::json{{"path", util::PathToUtf8(file.parent_path())}};
                                  })
                    ? 0
                    : 1;

    if (failures == 0)
    {
        std::cout << "InterruptibleIoTests: ALL PASSED\n";
    }

    return failures;
}

#endif
