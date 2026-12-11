#pragma once

// What the local index query tests share: a scratch folder, a check that reports, small WAV
// files, and an index filled with entries for files that need not exist.

#include <algorithm>
#include <cctype>
#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <random>
#include <string>
#include <vector>

#include "storage/LocalResourceIndex.h"

namespace guitarfx::test
{
struct IndexTempDir
{
    std::filesystem::path path;

    IndexTempDir()
    {
        std::random_device rd;
        std::mt19937_64 gen(rd());
        path = std::filesystem::temp_directory_path() / ("soundshed_local_index_query_" + std::to_string(gen()));
        std::filesystem::create_directories(path);
    }

    ~IndexTempDir()
    {
        std::error_code ec;
        std::filesystem::remove_all(path, ec);
    }

    IndexTempDir(const IndexTempDir&) = delete;
    IndexTempDir& operator=(const IndexTempDir&) = delete;
};

inline bool Expect(bool cond, const std::string& msg)
{
    if (!cond)
    {
        std::cerr << "FAIL: " << msg << "\n";
    }

    return cond;
}

/// A 16-bit mono PCM WAV of `sampleCount` samples, all `sampleVal`: files that differ in content
/// and, when asked, in size.
inline void WriteSmallWav(const std::filesystem::path& filePath, std::int16_t sampleVal, int sampleCount = 4)
{
    std::filesystem::create_directories(filePath.parent_path());
    std::ofstream out(filePath, std::ios::binary);
    const std::uint32_t dataSize = static_cast<std::uint32_t>(sampleCount) * 2;
    const std::uint32_t riffSize = 36 + dataSize;
    const std::uint32_t fmtSize = 16;
    const std::uint16_t audioFmt = 1;
    const std::uint16_t channels = 1;
    const std::uint32_t sampleRate = 48000;
    const std::uint32_t byteRate = sampleRate * channels * 2;
    const std::uint16_t blockAlign = channels * 2;
    const std::uint16_t bitsPerSample = 16;

    out.write("RIFF", 4);
    out.write(reinterpret_cast<const char*>(&riffSize), 4);
    out.write("WAVE", 4);
    out.write("fmt ", 4);
    out.write(reinterpret_cast<const char*>(&fmtSize), 4);
    out.write(reinterpret_cast<const char*>(&audioFmt), 2);
    out.write(reinterpret_cast<const char*>(&channels), 2);
    out.write(reinterpret_cast<const char*>(&sampleRate), 4);
    out.write(reinterpret_cast<const char*>(&byteRate), 4);
    out.write(reinterpret_cast<const char*>(&blockAlign), 2);
    out.write(reinterpret_cast<const char*>(&bitsPerSample), 2);
    out.write("data", 4);
    out.write(reinterpret_cast<const char*>(&dataSize), 4);

    for (int i = 0; i < sampleCount; ++i)
    {
        out.write(reinterpret_cast<const char*>(&sampleVal), 2);
    }
}

/// What the query tests index: `count` models and IRs straight into the tables (no files), in
/// four folders, with names that repeat so the order has ties to keep stable.
inline void FillSyntheticIndex(storage::LocalResourceIndex& index, int count)
{
    for (int i = 0; i < count; ++i)
    {
        const bool isIr = i % 5 == 0;
        char number[16];
        std::snprintf(number, sizeof(number), "%05d", i);
        storage::IndexedFileUpsert item;
        item.contentHash = std::string(isIr ? "ir-content-v1:h" : "nam-content-v1:h") + number;
        item.resourceType = isIr ? "ir" : "nam";
        item.rootId = "root-a";
        item.fileName = std::string("file") + number + (isIr ? ".wav" : ".nam");
        item.displayPath = "X:/Index/Folder" + std::to_string(i % 4) + "/" + item.fileName;
        // Most names are shared, and their case differs.
        item.defaultDisplayName = (i % 2 == 0 ? "Amp " : "amp ") + std::to_string((i * 7) % (count * 3 / 5 + 1));
        item.sizeBytes = 1000 + (static_cast<std::int64_t>(i) * 7919) % 5003;
        item.mtimeNs = 1'000'000 + (static_cast<std::int64_t>(i) * 104'729) % 9973;
        item.fileMetadata = {{"gearMake", "Maker" + std::to_string(i % 9)},
                             {"toneType", i % 3 == 0 ? "clean" : "crunch"}};
        index.UpsertFile(item);
    }
}

inline std::string LowerAscii(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

inline const storage::LocalIndexLocation& PrimaryOf(const storage::LocalIndexQueryRow& row)
{
    return row.entry.locations[row.primaryLocation];
}

inline std::vector<std::string> RowKeys(const storage::LocalIndexQueryResult& result)
{
    std::vector<std::string> keys;

    for (const auto& row : result.rows)
    {
        keys.push_back(row.entry.id + "|" + PrimaryOf(row).normalizedPath);
    }

    return keys;
}
} // namespace guitarfx::test
