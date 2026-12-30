#include "util/SystemMemory.h"

#if defined(_WIN32)
    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #ifndef WIN32_LEAN_AND_MEAN
        #define WIN32_LEAN_AND_MEAN
    #endif
    #include <windows.h>
#elif defined(__APPLE__)
    #include <TargetConditionals.h>
    #include <mach/mach.h>
    #if TARGET_OS_IPHONE
        #include <os/proc.h>
    #endif
#else
    #include <cstdio>
#endif

namespace guitarfx::util
{
std::uint64_t AvailableMemoryBytes() noexcept
{
#if defined(_WIN32)
    MEMORYSTATUSEX status{};
    status.dwLength = sizeof(status);

    if (!GlobalMemoryStatusEx(&status))
    {
        return 0;
    }

    // The commit limit can run out first, when the page file is small or full.
    return status.ullAvailPhys < status.ullAvailPageFile ? status.ullAvailPhys : status.ullAvailPageFile;
#elif defined(__APPLE__) && TARGET_OS_IPHONE
    return static_cast<std::uint64_t>(os_proc_available_memory());
#elif defined(__APPLE__)
    vm_statistics64_data_t stats{};
    mach_msg_type_number_t count = HOST_VM_INFO64_COUNT;
    const mach_port_t host = mach_host_self();
    const kern_return_t result =
        host_statistics64(host, HOST_VM_INFO64, reinterpret_cast<host_info64_t>(&stats), &count);
    mach_port_deallocate(mach_task_self(), host);

    if (result != KERN_SUCCESS)
    {
        return 0;
    }

    // Inactive pages are given up on demand.
    return (static_cast<std::uint64_t>(stats.free_count) + stats.inactive_count) *
           static_cast<std::uint64_t>(vm_kernel_page_size);
#else
    // Linux and Android. MemAvailable counts the caches the kernel would drop.
    std::FILE* file = std::fopen("/proc/meminfo", "r");

    if (file == nullptr)
    {
        return 0;
    }

    char line[256];
    unsigned long long kilobytes = 0;

    while (std::fgets(line, sizeof(line), file) != nullptr)
    {
        if (std::sscanf(line, "MemAvailable: %llu kB", &kilobytes) == 1)
        {
            break;
        }
    }

    std::fclose(file);
    return static_cast<std::uint64_t>(kilobytes) * 1024;
#endif
}
} // namespace guitarfx::util
