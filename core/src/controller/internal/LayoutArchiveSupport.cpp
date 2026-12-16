/**
 * LayoutArchiveSupport.cpp - Building and reading .sgfxlayout.zip archives with miniz.
 */

#include "controller/internal/LayoutArchiveSupport.h"

#include "util/PathEncoding.h"
#include "i18n/Strings.h"

#include <miniz.h>

#include <algorithm>
#include <cctype>
#include <cstdlib>
#include <fstream>
#include <functional>
#include <unordered_map>

namespace guitarfx::controller_detail
{
namespace
{
bool ReadAllBytes(const std::filesystem::path& path, std::vector<std::uint8_t>& out)
{
    std::ifstream file(path, std::ios::binary | std::ios::ate);

    if (!file)
    {
        return false;
    }

    const auto size = file.tellg();

    if (size < 0 || static_cast<std::size_t>(size) > kMaxLayoutImageBytes)
    {
        return false;
    }

    out.resize(static_cast<std::size_t>(size));
    file.seekg(0, std::ios::beg);
    return size == 0 || static_cast<bool>(file.read(reinterpret_cast<char*>(out.data()), size));
}

std::string LowerExt(const std::string& fileName)
{
    const auto dot = fileName.rfind('.');

    if (dot == std::string::npos || dot + 1 >= fileName.size())
    {
        return {};
    }

    std::string ext = fileName.substr(dot);
    std::transform(ext.begin(), ext.end(), ext.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return ext;
}

bool HasSafeArchiveImageName(const std::string& fileName)
{
    if (fileName.empty() || fileName.find('/') != std::string::npos || fileName.find('\\') != std::string::npos ||
        fileName.find("..") != std::string::npos)
    {
        return false;
    }

    for (unsigned char c : fileName)
    {
        if (c < 0x20 || c == 0x7F)
        {
            return false;
        }
    }

    const std::string ext = LowerExt(fileName);
    return !LayoutImageMimeType(std::filesystem::path(ext)).empty();
}

std::string ImportedImageId(const std::string& fileName, const std::string& stamp, std::size_t index)
{
    const auto dot = fileName.rfind('.');
    const std::string rawStem = dot != std::string::npos ? fileName.substr(0, dot) : fileName;
    std::string stem;
    stem.reserve(std::min<std::size_t>(rawStem.size(), 48));

    for (unsigned char c : rawStem)
    {
        if (std::isalnum(c) || c == '-' || c == '_')
        {
            stem.push_back(static_cast<char>(c));
        }
        else if (!stem.empty() && stem.back() != '_')
        {
            stem.push_back('_');
        }

        if (stem.size() >= 48)
        {
            break;
        }
    }

    while (!stem.empty() && stem.back() == '_')
    {
        stem.pop_back();
    }

    if (stem.empty())
    {
        stem = "image";
    }

    return stem + "_" + stamp + std::to_string(index);
}

void RenameLayoutImageIds(nlohmann::json& layout, const std::unordered_map<std::string, std::string>& renamed)
{
    if (!layout.is_object() || renamed.empty())
    {
        return;
    }

    const auto swapField = [&](nlohmann::json& obj, const char* key) {
        if (!obj.is_object())
        {
            return;
        }

        const auto it = obj.find(key);

        if (it != obj.end() && it->is_string())
        {
            if (const auto mapped = renamed.find(it->get<std::string>()); mapped != renamed.end())
            {
                *it = mapped->second;
            }
        }
    };

    const auto swapKnob = [&](nlohmann::json& obj) {
        swapField(obj, "imageId");
        swapField(obj, "baseImageId");
        swapField(obj, "glareImageId");
    };

    if (auto it = layout.find("backgrounds"); it != layout.end() && it->is_array())
    {
        for (auto& bg : *it)
        {
            if (bg.is_object() && bg.value("type", std::string()) == "image")
            {
                swapField(bg, "value");
            }
        }
    }

    if (auto it = layout.find("knobImage"); it != layout.end() && it->is_object())
    {
        swapKnob(*it);
    }

    if (auto it = layout.find("switchImage"); it != layout.end() && it->is_object())
    {
        swapField(*it, "offImageId");
        swapField(*it, "onImageId");

        if (auto sit = it->find("strip"); sit != it->end() && sit->is_object())
        {
            swapField(*sit, "imageId");
        }
    }

    if (auto it = layout.find("controls"); it != layout.end() && it->is_array())
    {
        for (auto& control : *it)
        {
            if (!control.is_object())
            {
                continue;
            }

            auto sit = control.find("style");

            if (sit == control.end() || !sit->is_object())
            {
                continue;
            }

            swapField(*sit, "knobImageId");

            if (auto kit = sit->find("knobImage"); kit != sit->end() && kit->is_object())
            {
                swapKnob(*kit);
            }

            if (auto tit = sit->find("toggleImage"); tit != sit->end() && tit->is_object())
            {
                swapField(*tit, "offImageId");
                swapField(*tit, "onImageId");

                if (auto stripIt = tit->find("strip"); stripIt != tit->end() && stripIt->is_object())
                {
                    swapField(*stripIt, "imageId");
                }
            }

            if (auto slit = sit->find("sliderImage"); slit != sit->end() && slit->is_object())
            {
                swapField(*slit, "trackImageId");
                swapField(*slit, "thumbImageId");

                if (auto stripIt = slit->find("strip"); stripIt != slit->end() && stripIt->is_object())
                {
                    swapField(*stripIt, "imageId");
                }
            }
        }
    }

    if (auto it = layout.find("overlays"); it != layout.end() && it->is_array())
    {
        for (auto& overlay : *it)
        {
            if (overlay.is_object())
            {
                if (auto sit = overlay.find("style"); sit != overlay.end() && sit->is_object())
                {
                    swapField(*sit, "imageId");
                }
            }
        }
    }
}

bool ExtractZipEntry(mz_zip_archive& zip, const std::string& entryName, std::vector<std::uint8_t>& out,
                     std::size_t maxBytes)
{
    const int index = mz_zip_reader_locate_file(&zip, entryName.c_str(), nullptr, 0);

    if (index < 0)
    {
        return false;
    }

    mz_zip_archive_file_stat stat{};

    if (!mz_zip_reader_file_stat(&zip, static_cast<mz_uint>(index), &stat) || stat.m_uncomp_size > maxBytes)
    {
        return false;
    }

    std::size_t extractedSize = 0;
    void* extracted = mz_zip_reader_extract_to_heap(&zip, static_cast<mz_uint>(index), &extractedSize, 0);

    if (extracted == nullptr)
    {
        return false;
    }

    out.assign(static_cast<const std::uint8_t*>(extracted),
               static_cast<const std::uint8_t*>(extracted) + extractedSize);
    std::free(extracted);
    return true;
}
} // namespace

LayoutArchiveBuildResult BuildLayoutArchiveZip(const nlohmann::json& layout,
                                               const std::vector<LayoutImageSource>& sources,
                                               const std::map<std::string, std::string>& categories,
                                               const std::map<std::string, LayoutImageCredit>& credits,
                                               const std::string& createdAtIso)
{
    LayoutArchiveBuildResult result;

    if (!layout.is_object())
    {
        result.error = Tr("engine.invalidLayoutPayload");
        return result;
    }

    std::unordered_map<std::string, const LayoutImageSource*> byId;

    for (const auto& source : sources)
    {
        byId[source.imageId] = &source;
    }

    nlohmann::json exportLayout = layout;

    if (exportLayout.value("useDefaultControls", false))
    {
        exportLayout["controls"] = nlohmann::json::array();
    }

    mz_zip_archive zip{};

    if (!mz_zip_writer_init_heap(&zip, 0, 0))
    {
        result.error = Tr("engine.couldNotInitialiseZipArchive");
        return result;
    }

    bool ok = mz_zip_writer_add_mem(&zip, "images/", nullptr, 0, MZ_NO_COMPRESSION) != 0;
    nlohmann::json imagesManifest = nlohmann::json::array();

    for (const auto& imageId : CollectLayoutImageIds(exportLayout))
    {
        const auto it = byId.find(imageId);

        if (it == byId.end())
        {
            continue;
        }

        const auto& source = *it->second;
        std::vector<std::uint8_t> bytes;

        if (!ReadAllBytes(source.path, bytes) || bytes.empty())
        {
            continue;
        }

        const std::string fileName = util::PathToUtf8(source.path.filename());
        const std::string entryPath = "images/" + fileName;
        ok = ok && mz_zip_writer_add_mem(&zip, entryPath.c_str(), bytes.data(), bytes.size(), MZ_NO_COMPRESSION) != 0;

        std::string category = source.category;

        if (category.empty())
        {
            if (const auto catIt = categories.find(imageId); catIt != categories.end())
            {
                category = catIt->second;
            }
        }

        nlohmann::json entry = {{"imageId", imageId}, {"fileName", fileName}};

        if (!category.empty())
        {
            entry["type"] = category;
        }

        if (const auto credIt = credits.find(imageId); credIt != credits.end())
        {
            if (!credIt->second.license.empty())
            {
                entry["license"] = credIt->second.license;
            }

            if (!credIt->second.credit.empty())
            {
                entry["credit"] = credIt->second.credit;
            }
        }

        imagesManifest.push_back(std::move(entry));
    }

    const nlohmann::json envelope = {{"formatVersion", 1},
                                     {"createdAt", createdAtIso},
                                     {"layout", std::move(exportLayout)},
                                     {"images", std::move(imagesManifest)}};
    const std::string manifestStr = envelope.dump(2);
    ok = ok && mz_zip_writer_add_mem(&zip, "layout.json", manifestStr.data(), manifestStr.size(),
                                     MZ_DEFAULT_COMPRESSION) != 0;

    void* buffer = nullptr;
    std::size_t size = 0;
    ok = ok && mz_zip_writer_finalize_heap_archive(&zip, &buffer, &size) != 0;

    if (ok && buffer != nullptr && size > 0)
    {
        result.zipBytes.assign(static_cast<const std::uint8_t*>(buffer),
                               static_cast<const std::uint8_t*>(buffer) + size);
        result.ok = true;
    }
    else
    {
        result.error = Tr("engine.couldNotBuildLayoutZip");
    }

    if (buffer != nullptr)
    {
        std::free(buffer);
    }

    mz_zip_writer_end(&zip);
    return result;
}

LayoutArchiveExtractResult ExtractLayoutArchiveZip(const std::vector<std::uint8_t>& zipBytes,
                                                   const std::string& idStamp)
{
    LayoutArchiveExtractResult result;

    if (zipBytes.empty())
    {
        result.error = Tr("engine.archiveFileIsEmpty");
        return result;
    }

    mz_zip_archive zip{};

    if (!mz_zip_reader_init_mem(&zip, zipBytes.data(), zipBytes.size(), 0))
    {
        result.error = Tr("engine.notAValidZipArchive");
        return result;
    }

    std::vector<std::uint8_t> manifestBytes;

    if (!ExtractZipEntry(zip, "layout.json", manifestBytes, 16u * 1024u * 1024u))
    {
        mz_zip_reader_end(&zip);
        result.error = Tr("engine.archiveDoesNotContainLayout");
        return result;
    }

    nlohmann::json envelope;

    try
    {
        envelope = nlohmann::json::parse(manifestBytes.begin(), manifestBytes.end());
    }
    catch (...)
    {
        mz_zip_reader_end(&zip);
        result.error = Tr("engine.couldNotParseLayoutJson");
        return result;
    }

    if (!envelope.is_object() || !envelope.contains("layout") || !envelope["layout"].is_object())
    {
        mz_zip_reader_end(&zip);
        result.error = Tr("engine.archiveIsMissingItsLayout");
        return result;
    }

    result.layout = envelope["layout"];
    std::unordered_map<std::string, std::string> renamed;

    if (const auto imgsIt = envelope.find("images"); imgsIt != envelope.end() && imgsIt->is_array())
    {
        for (std::size_t i = 0; i < imgsIt->size(); ++i)
        {
            const auto& meta = (*imgsIt)[i];

            if (!meta.is_object())
            {
                ++result.skippedImages;
                continue;
            }

            const std::string origId = meta.value("imageId", std::string());
            const std::string rawFileName = meta.value("fileName", std::string());

            if (origId.empty() || !HasSafeArchiveImageName(rawFileName))
            {
                ++result.skippedImages;
                continue;
            }

            std::vector<std::uint8_t> bytes;
            const std::string entryPath = "images/" + rawFileName;

            if (!ExtractZipEntry(zip, entryPath, bytes, kMaxLayoutImageBytes) || bytes.empty())
            {
                ++result.skippedImages;
                continue;
            }

            const std::string ext = LowerExt(rawFileName);

            if (!LooksLikeLayoutImage(bytes, std::filesystem::path(ext)))
            {
                ++result.skippedImages;
                continue;
            }

            const std::string newId = ImportedImageId(rawFileName, idStamp, i);
            const std::string newFileName = newId + ext;

            if (!IsSafeLayoutImageFileName(newFileName, newId))
            {
                ++result.skippedImages;
                continue;
            }

            ExtractedLayoutImage img;
            img.originalId = origId;
            img.imageId = newId;
            img.fileName = newFileName;
            const std::string cat = meta.value("type", meta.value("category", std::string()));

            if (IsLayoutImageCategory(cat))
            {
                img.category = cat;
            }

            const std::string lic = meta.value("license", std::string());

            if (IsLayoutImageLicense(lic))
            {
                img.license = lic;
            }

            img.credit = meta.value("credit", std::string());
            img.bytes = std::move(bytes);
            renamed[origId] = newId;
            result.images.push_back(std::move(img));
        }
    }

    mz_zip_reader_end(&zip);
    RenameLayoutImageIds(result.layout, renamed);
    result.ok = true;
    return result;
}
} // namespace guitarfx::controller_detail
