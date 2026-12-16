#include "uiclient/FxLibrary.h"

#include "dsp/EffectGuids.h"
#include "uiclient/FxMarks.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/Strings.h"

#include <algorithm>

namespace guitarfx::uiclient
{
std::string FxLibraryItem::Key() const
{
    return FxItemKey(type, blendId, customEffectId);
}

FxLibraryItem FxItemForEffect(const EffectTypeInfo& info)
{
    FxLibraryItem item;
    item.type = info.type;
    item.name = info.name;

    if (info.type.rfind("composite:", 0) == 0)
    {
        item.compositeCategory = info.category.empty() ? std::string("channel") : info.category;
        item.category = "composite";
    }
    else
    {
        item.category = info.category;
    }

    item.requiresResource = info.requiresResource;
    item.resourceType = info.resourceType;
    return item;
}

std::vector<FxLibraryItem> BlendFxItems(const ClientState& state, const EffectPresentation& look)
{
    std::vector<FxLibraryItem> items;

    for (const auto& blend : state.blends)
    {
        FxLibraryItem item;
        item.type = EffectGuids::kAmpNamBlend;
        item.name = blend.name.empty() ? std::string(Tr("common.customBlend")) : blend.name;
        item.category = look.BlendCategory(blend.category);
        item.blendId = blend.id;
        item.requiresResource = true;
        item.resourceType = "nam";
        // As the web's fxItemNodeOptions: the blend, its name, and its gear as the node's category.
        item.options.config["blendId"] = blend.id;
        item.options.label = item.name;
        item.options.category = blend.category;
        items.push_back(std::move(item));
    }

    return items;
}

std::vector<FxLibraryItem> CustomEffectFxItems(const ClientState& state)
{
    std::vector<FxLibraryItem> items;

    for (const auto& entry : state.customEffects)
    {
        FxLibraryItem item;
        item.type = EffectGuids::kWasmHost;
        item.name = entry.name.empty() ? std::string(Tr("common.customEffect")) : entry.name;
        item.category = entry.category.empty() ? std::string("utility") : entry.category;
        item.description = entry.description;
        item.thumbnailDataUrl = entry.thumbnailDataUrl;
        item.customEffectId = entry.id;
        // As the web's buildCustomEffectNodeOptions: the entry, its name, category, settings and
        // the module it runs.
        item.options.config["customEffectId"] = entry.id;
        item.options.label = entry.name;
        item.options.category = entry.category;
        item.options.params = entry.defaultParams;
        item.options.resources.push_back({entry.moduleResourceType, entry.moduleResourceId});
        items.push_back(std::move(item));
    }

    return items;
}

std::vector<std::string> OrderedFxCategories(const std::vector<FxLibraryItem>& items, const EffectPresentation& look)
{
    std::vector<std::string> categories;

    for (const auto& item : items)
    {
        if (!item.category.empty() &&
            std::find(categories.begin(), categories.end(), item.category) == categories.end())
        {
            categories.push_back(item.category);
        }
    }

    const auto displayName = [&look](const std::string& id) -> const std::string& {
        const auto* cat = look.Category(id);
        return cat != nullptr ? cat->name : id;
    };

    std::sort(categories.begin(), categories.end(), [&displayName](const std::string& a, const std::string& b) {
        if (const int cmp = CompareNamesNaturally(displayName(a), displayName(b)); cmp != 0)
        {
            return cmp < 0;
        }

        return a < b;
    });

    return categories;
}
} // namespace guitarfx::uiclient
