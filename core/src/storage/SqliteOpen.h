#pragma once

/**
 * SqliteOpen.h - What the profile's databases share about being opened: several processes (a DAW
 * that gives each plugin its own, the Standalone beside it) can open one at the same moment.
 */

#include <sqlite3.h>

#include <chrono>
#include <string>
#include <thread>

namespace guitarfx::storage
{
/// True when the file itself is wrong, rather than locked, unreadable or on a full disk.
[[nodiscard]] inline bool IsDamage(int resultCode)
{
    const int primary = resultCode & 0xff;
    return primary == SQLITE_NOTADB || primary == SQLITE_CORRUPT;
}

/// Sets the busy timeout and switches the database to WAL. The switch needs the file to itself, and
/// on a new database sqlite can answer "locked" at once whatever the timeout, so it is tried again.
[[nodiscard]] inline bool EnterWalMode(sqlite3* db, int busyTimeoutMs, std::string& error)
{
    sqlite3_busy_timeout(db, busyTimeoutMs);
    const auto end = std::chrono::steady_clock::now() + std::chrono::milliseconds(busyTimeoutMs);

    for (;;)
    {
        const int rc = sqlite3_exec(db, "PRAGMA journal_mode=WAL;", nullptr, nullptr, nullptr);

        if (rc == SQLITE_OK)
        {
            return true;
        }

        if (const int primary = rc & 0xff;
            (primary != SQLITE_BUSY && primary != SQLITE_LOCKED) || std::chrono::steady_clock::now() >= end)
        {
            error = sqlite3_errmsg(db);
            return false;
        }

        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }
}
} // namespace guitarfx::storage
