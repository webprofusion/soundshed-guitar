#pragma once

/**
 * ZipEntry.h - One entry of an open zip, with a limit on what it may unpack to: the zips are other
 * people's files, and a few megabytes of one can hold gigabytes.
 */

#include <cstdint>
#include <optional>
#include <vector>

#include <miniz.h>

namespace guitarfx::controller_detail
{
/// The entry's bytes. Nullopt when it will not extract, or would unpack to more than `maxBytes`.
[[nodiscard]] inline std::optional<std::vector<std::uint8_t>> ExtractZipEntryAt(mz_zip_archive& zip,
                                                                                std::uint32_t index,
                                                                                std::uint64_t maxBytes)
{
    mz_zip_archive_file_stat stat{};

    if (!mz_zip_reader_file_stat(&zip, index, &stat) || stat.m_uncomp_size > maxBytes)
    {
        return std::nullopt;
    }

    std::size_t size = 0;
    void* extracted = mz_zip_reader_extract_to_heap(&zip, index, &size, 0);

    if (extracted == nullptr)
    {
        return std::nullopt;
    }

    const auto* data = static_cast<const std::uint8_t*>(extracted);
    std::vector<std::uint8_t> bytes(data, data + size);
    mz_free(extracted);
    return bytes;
}
} // namespace guitarfx::controller_detail
