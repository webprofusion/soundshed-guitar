/**
 * UiClientLayoutHandlers.cpp - The custom effect layout library and its images
 * (Topic::EffectLayouts). The engine sends the library on uiReady and after any change to it;
 * the image list comes only when asked for, as the web UI asks the first time a layout draws.
 * A layout editor's save and image picks are answered here too.
 */

#include "uiclient/EffectLayouts.h"
#include "uiclient/UiClient.h"

namespace guitarfx::uiclient
{
void UiClient::RegisterLayoutHandlers()
{
    On("layoutLibraryLoaded", [this](const nlohmann::json& m) {
        auto& layouts = mState.layouts;
        const auto raw = m.value("layoutLibrary", nlohmann::json::object());
        layouts.library = ParseLayoutLibrary(raw);
        layouts.loaded = true;
        layouts.rawLayouts.clear();

        if (const auto byType = raw.find("byEffectType"); byType != raw.end() && byType->is_object())
        {
            for (const auto& [key, entries] : byType->items())
            {
                if (!entries.is_array())
                {
                    continue;
                }

                for (const auto& entry : entries)
                {
                    const auto layout = entry.is_object() ? entry.find("layout") : entry.end();

                    if (!entry.is_object() || layout == entry.end() || !layout->is_object())
                    {
                        continue;
                    }

                    std::string id = entry.value("layoutId", std::string());

                    if (id.empty())
                    {
                        id = layout->value("layoutId", std::string());
                    }

                    if (!id.empty())
                    {
                        layouts.rawLayouts[id] = *layout;
                    }
                }
            }
        }

        // A reloaded library may draw on images saved since the list came: ask again when it
        // next draws.
        if (layouts.imagesLoaded)
        {
            layouts.imagesRequested = false;
        }

        ++layouts.revision;
        Notify(Topic::EffectLayouts);
    });

    On("layoutImagesLoaded", [this](const nlohmann::json& m) {
        auto& layouts = mState.layouts;
        layouts.images.clear();

        if (const auto it = m.find("images"); it != m.end() && it->is_array())
        {
            for (const auto& raw : *it)
            {
                auto image = ParseLayoutImageRef(raw);

                if (!image.imageId.empty())
                {
                    layouts.images[image.imageId] = std::move(image);
                }
            }
        }

        layouts.imagesLoaded = true;
        ++layouts.revision;
        Notify(Topic::EffectLayouts);
    });

    const auto onSaveReply = [this](bool ok) {
        return [this, ok](const nlohmann::json& m) {
            auto& reply = mState.layouts.lastSave;
            ++reply.serial;
            reply.ok = ok;
            reply.layoutId = m.value("layoutId", std::string());
            reply.message = m.value("message", std::string());
            Notify(Topic::EffectLayouts);
        };
    };

    On("layoutSaved", onSaveReply(true));
    On("layoutSaveFailed", onSaveReply(false));

    // A picture chosen with browseLayoutImage: into the image list at once, so the editor can draw
    // it before the next layoutImagesLoaded. The message is the image entry itself; its "type" is
    // the message's.
    On("layoutImageSelected", [this](const nlohmann::json& m) {
        auto& layouts = mState.layouts;
        auto image = ParseLayoutImageRef(m);

        if (image.imageId.empty())
        {
            return;
        }

        auto& pick = layouts.lastImagePick;
        ++pick.serial;
        pick.imageId = image.imageId;
        pick.purpose = m.value("purpose", std::string());
        pick.layerIndex =
            m.contains("layerIndex") && m["layerIndex"].is_number_integer() ? m["layerIndex"].get<int>() : -1;
        pick.paramKey = m.value("paramKey", std::string());
        pick.pickerId = m.value("pickerId", std::string());
        layouts.images[image.imageId] = std::move(image);
        ++layouts.revision;
        Notify(Topic::EffectLayouts);
    });

    const auto onExportReply = [this](bool ok) {
        return [this, ok](const nlohmann::json& m) {
            auto& reply = mState.layouts.lastExport;
            ++reply.serial;
            reply.ok = ok;
            reply.path = m.value("path", std::string());
            reply.message = m.value("message", std::string());
            reply.canceled = m.value("canceled", false);
            Notify(Topic::EffectLayouts);
        };
    };

    On("layoutExportSaved", onExportReply(true));
    On("layoutExportFailed", onExportReply(false));

    On("layoutImported", [this](const nlohmann::json& m) {
        auto& reply = mState.layouts.lastImport;
        ++reply.serial;
        reply.ok = m.contains("layout") && m["layout"].is_object();
        reply.layout = reply.ok ? m["layout"] : nlohmann::json{};
        reply.importedImages = m.value("importedImages", 0);
        reply.skippedImages = m.value("skippedImages", 0);
        reply.message = m.value("message", std::string());
        Notify(Topic::EffectLayouts);
    });

    On("layoutImportFailed", [this](const nlohmann::json& m) {
        auto& reply = mState.layouts.lastImport;
        ++reply.serial;
        reply.ok = false;
        reply.layout = nlohmann::json{};
        reply.importedImages = 0;
        reply.skippedImages = 0;
        reply.message = m.value("message", std::string());
        reply.canceled = m.value("canceled", false);
        Notify(Topic::EffectLayouts);
    });
}

void UiClient::RequestLayoutImages()
{
    if (mState.layouts.imagesRequested)
    {
        return;
    }

    mState.layouts.imagesRequested = true;
    Send("requestLayoutImages");
}
} // namespace guitarfx::uiclient
