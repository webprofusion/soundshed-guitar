#pragma once

/**
 * LayoutArchiveSupport.h - Building and reading .sgfxlayout.zip archives with miniz, matching
 * the web UI's format (core/ui/ts/layoutDesigner/layoutStore.ts and layoutImport.ts).
 */

#include "controller/internal/LayoutSupport.h"

#include <nlohmann/json.hpp>

#include <cstdint>
#include <map>
#include <string>
#include <vector>

namespace guitarfx::controller_detail
{
struct LayoutArchiveBuildResult
{
    bool ok = false;
    std::vector<std::uint8_t> zipBytes;
    std::string error;
};

/// Packages `layout` and every library image it references into a .sgfxlayout.zip archive
/// (layout.json envelope + images/<fileName>).
[[nodiscard]] LayoutArchiveBuildResult BuildLayoutArchiveZip(const nlohmann::json& layout,
                                                             const std::vector<LayoutImageSource>& sources,
                                                             const std::map<std::string, std::string>& categories,
                                                             const std::map<std::string, LayoutImageCredit>& credits,
                                                             const std::string& createdAtIso);

struct ExtractedLayoutImage
{
    std::string originalId;
    std::string imageId;
    std::string fileName;
    std::string category;
    std::string license;
    std::string credit;
    std::vector<std::uint8_t> bytes;
};

struct LayoutArchiveExtractResult
{
    bool ok = false;
    nlohmann::json layout;
    std::vector<ExtractedLayoutImage> images;
    int skippedImages = 0;
    std::string error;
};

/// Unpacks a .sgfxlayout.zip archive, validates each image's extension, size and magic bytes,
/// generates safe unique image ids, and rewrites all references inside `layout`.
[[nodiscard]] LayoutArchiveExtractResult ExtractLayoutArchiveZip(const std::vector<std::uint8_t>& zipBytes,
                                                                 const std::string& idStamp);
} // namespace guitarfx::controller_detail
