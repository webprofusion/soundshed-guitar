// What a resource library entry offers beyond being chosen: its details, editing them and deleting
// it, from the chooser's rows and a node's slot, and the prompt they ask in.

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "uiclient/FeatureFlags.h"
#include "uiclient/FolderToneLookup.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/Tone3000.h"
#include "ui/library/ResourceBrowserParts.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <map>
#include <set>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

void Shell::OpenInlinePrompt(el::rect anchor, const std::string& title, const std::string& initial,
                             std::function<void(const std::string&)> onSubmit)
{
    // A prompt on the drop-down layer, so it stacks over a dialog (the resource chooser) rather
    // than taking its place as OpenPrompt does.
    auto heading = std::make_shared<Text>(mTheme, title, 12.5f, Weight::SemiBold);
    auto [boxElement, box] = el::input_box("", Font(Weight::Regular), 1.0f);
    box->set_text(initial);
    auto submit = [this, box, onSubmit] {
        auto text = box->get_utf8();
        const auto first = text.find_first_not_of(" \t");
        const auto last = text.find_last_not_of(" \t");
        text = first == std::string::npos ? std::string() : text.substr(first, last - first + 1);
        CloseDropdown();
        onSubmit(text);
    };
    box->on_enter = [submit](std::string_view) {
        submit();
        return true;
    };
    box->on_escape = [this] { CloseDropdown(); };
    auto ok = std::make_shared<Button>(mTheme, "OK", submit, Button::Style::Primary);
    ok->MinWidth(64);
    auto panel = PadXY(
        10, 8, Col({FixedHeight(22, heading), FixedHeight(36, Row({el::share(std::move(boxElement)), HGap(6), ok}))}));
    CloseDropdown();
    mDropdown = KeyLayer(
        PlacePanel(panel, anchor, 320.0f, 84.0f, anchor.top > ViewSize().y * 0.6f, [this] { CloseDropdown(); }));
    mSession.View().add(mDropdown);
}

namespace
{
std::string SpacedLabel(const std::string& key);

/// Whether `tags` has `tag` already, whatever its capitals: "Clean" and "clean" are one tag, and
/// the spelling it had first stays.
bool HasTag(const std::vector<std::string>& tags, const std::string& tag)
{
    const auto same = [](unsigned char a, unsigned char b) { return std::tolower(a) == std::tolower(b); };
    return std::any_of(tags.begin(), tags.end(), [&](const std::string& have) {
        return std::equal(have.begin(), have.end(), tag.begin(), tag.end(), same);
    });
}

/// The details table's labels for metadata keys (libraryDetails.ts' METADATA_LABELS); any other
/// key is spaced out from its camel case.
std::string MetadataLabel(const std::string& key)
{
    static const std::map<std::string, std::string> kLabels{{"provider", "Provider"},
                                                            {"authorUsername", "Author"},
                                                            {"modeledBy", "Modeled By"},
                                                            {"sourceUrl", "Source"},
                                                            {"architectureVersion", "Architecture"},
                                                            {"architecture_version", "Architecture"},
                                                            {"architecture", "Architecture"},
                                                            {"namFileVersion", "NAM File Version"},
                                                            {"sampleRate", "Sample Rate (Hz)"},
                                                            {"namName", "Model Name"},
                                                            {"gearMake", "Gear Make"},
                                                            {"gearModel", "Gear Model"},
                                                            {"gear_type", "Gear Type"},
                                                            {"toneType", "Tone Type"},
                                                            {"inputLevelDbu", "Input Level (dBu)"},
                                                            {"outputLevelDbu", "Output Level (dBu)"},
                                                            {"modelDate", "Model Date"},
                                                            {"trainingFinalLoss", "Training Final Loss"},
                                                            {"archive", "Pack Archive"},
                                                            {"factoryArchiveKey", "Pack"},
                                                            {"factoryArchiveHash", "Pack Hash"},
                                                            {"originalId", "Source ID"},
                                                            {"sourceFileName", "Source File"},
                                                            {"contentHash", "Content Hash"},
                                                            {"tone3000MatchedBy", "Tone3000 Match"}};

    if (const auto it = kLabels.find(key); it != kLabels.end())
    {
        return it->second;
    }

    return SpacedLabel(key);
}

/// A key spaced out from its camel case and underscores, its first letter a capital.
std::string SpacedLabel(const std::string& key)
{
    std::string label;

    for (const char c : key)
    {
        if (c == '_')
        {
            label += ' ';
        }
        else
        {
            if (std::isupper(static_cast<unsigned char>(c)) != 0 && !label.empty() && label.back() != ' ')
            {
                label += ' ';
            }

            label += c;
        }
    }

    if (!label.empty())
    {
        label.front() = static_cast<char>(std::toupper(static_cast<unsigned char>(label.front())));
    }

    return label;
}

/// A metadata value as the table shows it; nothing for an empty one or a list or object.
std::string MetadataValue(const nlohmann::json& value)
{
    if (value.is_string())
    {
        return value.get<std::string>();
    }

    if (value.is_boolean())
    {
        return value.get<bool>() ? "true" : "false";
    }

    return value.is_number() ? value.dump() : std::string();
}
} // namespace

namespace
{
constexpr float kDetailsInset = 24.0f;
constexpr float kDetailsCompactInset = 12.0f;

float DetailsMargin(float width)
{
    return width > 520.0f ? kDetailsInset : kDetailsCompactInset;
}

/// The details table (.resource-browser-details-table): a muted label over a third, the value
/// wrapping beside it.
struct DetailsTable
{
    const Theme& theme;
    std::vector<Ptr>& column;
    float inner, labelWidth;

    void Add(const std::string& label, Ptr value) const
    {
        auto name = std::make_shared<Text>(theme, label, 11.0f);
        name->Colour(theme.TextMuted());
        column.push_back(
            Pad(0, 2, 0, 2,
                Row({FixedWidth(labelWidth, el::share(el::align_top(el::hold_any(FixedHeight(16, name))))), value})));
    }

    [[nodiscard]] Ptr Value(const std::string& value, float less = 0.0f) const
    {
        auto paragraph = std::make_shared<Paragraph>(theme, value, inner - labelWidth - less, 11.0f);
        paragraph->Colour(theme.Ink());
        return paragraph;
    }
};

std::string TrimmedText(std::string text)
{
    const auto first = text.find_first_not_of(" \t");
    return first == std::string::npos ? std::string() : text.substr(first, text.find_last_not_of(" \t") - first + 1);
}
} // namespace

void Shell::AppendToneCard(std::vector<Ptr>& column, const nlohmann::json& metadata, float inner, bool packLevel,
                           std::function<void()> onOpen)
{
    const auto text = [&metadata](const char* key) {
        const auto it = metadata.is_object() ? metadata.find(key) : metadata.end();
        return TrimmedText(metadata.is_object() && it != metadata.end() ? MetadataValue(*it) : std::string());
    };
    const auto toneId = text("toneId");

    if (!toneId.empty())
    {
        auto title = text("toneTitle");
        title = title.empty() ? text("groupName") : title;
        auto creator = text("creatorName");
        creator = creator.empty() ? text("authorUsername") : creator;
        auto card = std::make_shared<resource_browser::BrowserRow>(
            mTheme, mIcons, title.empty() ? "Tone3000 tone" : title, creator.empty() ? std::string() : "by " + creator);
        const auto image = text("imageUrl");
        card->pictureSlot = true;

        if (image.rfind("https://", 0) == 0)
        {
            card->picture = [this, image] { return RemoteImage(image); };
        }

        std::string facts;
        auto modelName = text("modelName");
        modelName = modelName.empty() ? text("entryName") : modelName;

        if (!packLevel)
        {
            if (const auto modelId = text("modelId"); !modelName.empty() || !modelId.empty())
            {
                facts = "Model: " + (modelName.empty() ? std::string("unnamed") : modelName) +
                        (modelId.empty() ? "" : " #" + modelId) + " \xC2\xB7 ";
            }
        }

        facts += "Tone: #" + toneId;

        if (const auto licence = text("licence"); !licence.empty())
        {
            facts += " \xC2\xB7 Licence: " + licence;
        }

        if (text("tone3000MatchedBy") == "contentHash")
        {
            facts += " \xC2\xB7 Found by content hash";
        }

        auto factsText = std::make_shared<Paragraph>(mTheme, facts, inner - 60.0f, 11.0f);
        factsText->Colour(mTheme.TextSecondary());
        auto source = text("sourceUrl");
        const auto pageUrl = source.rfind(std::string(guitarfx::links::kTone3000) + "/", 0) == 0 ||
                                     source.rfind("https://tone3000.com/", 0) == 0
                                 ? source
                                 : guitarfx::links::kTone3000Tones + toneId;
        // The one way to its tone: the Tone 3000 tab where the list can open it there, else its page.
        auto page = std::make_shared<Button>(
            mTheme, "Open on Tone3000",
            onOpen ? onOpen : std::function<void()>([this, pageUrl] { mSession.Commands().OpenUrl(pageUrl); }),
            Button::Style::Flat);
        page->TextSize(11.0f);
        column.push_back(FixedHeight(48, card));
        column.push_back(Pad(60, 2, 0, 0, factsText));
        column.push_back(Pad(56, 2, 0, 6, Row({page, Stretch()})));
    }
}

Ptr Shell::LibraryPackDetailsPanel(const std::string& resourceType, const std::vector<std::string>& memberIds,
                                   float width, std::function<void()> onOpenTone)
{
    std::vector<std::pair<std::string, std::string>> members;
    members.reserve(memberIds.size());

    for (const auto& id : memberIds)
    {
        members.emplace_back(resourceType, id);
    }

    return LibraryPackDetailsPanel(members, width, std::move(onOpenTone), resource_browser::BrowserRow::kGroupIndent);
}

Ptr Shell::LibraryPackDetailsPanel(const std::vector<std::pair<std::string, std::string>>& members, float width,
                                   std::function<void()> onOpenTone, float indent)
{
    std::vector<const LibraryResource*> items;
    const LibraryResource* representative = nullptr;
    bool hasNam = false;
    bool hasIr = false;

    for (const auto& [type, id] : members)
    {
        if (const auto* r = mState.FindLibraryResource(type, id))
        {
            items.push_back(r);
            hasNam = hasNam || type == "nam";
            hasIr = hasIr || type == "ir";

            if (representative == nullptr && !resource_browser::MetaText(r->metadata, "toneId").empty())
            {
                representative = r;
            }
        }
    }

    if (items.empty())
    {
        return std::make_shared<el::element>();
    }

    if (representative == nullptr)
    {
        representative = items.front();
    }

    const float margin = width > 520.0f ? indent : std::min(indent, kDetailsCompactInset);
    const float inner = std::max(180.0f, width - 2.0f * margin - 24.0f);
    std::vector<Ptr> column;
    AppendToneCard(column, representative->metadata, inner, true,
                   guitarfx::uiclient::tone3000::SourceToneOf(*representative) ? onOpenTone : std::function<void()>());

    std::string description;
    std::string creator;
    std::vector<std::string> tags;

    for (const auto* r : items)
    {
        if (description.empty() && r->description.find_first_not_of(" \t\r\n") != std::string::npos)
        {
            description = r->description;
        }

        if (creator.empty())
        {
            creator = resource_browser::CreatorOf(r->metadata);
        }

        for (const auto& t : ResourceTags(*r))
        {
            if (!HasTag(tags, t))
            {
                tags.push_back(t);
            }
        }
    }

    const auto badge = [this](const std::string& label, const std::string& value) -> Ptr {
        auto name = std::make_shared<Text>(mTheme, label, 10.5f);
        name->Colour(mTheme.TextMuted()).Fixed(true);
        auto text = std::make_shared<Text>(mTheme, value, 11.0f, Weight::SemiBold);
        text->Colour(mTheme.Ink()).Fixed(true);
        return Over(PadXY(8, 0, Middle(Row({name, HGap(5), text}))),
                    el::share(Surface(mTheme.Input(), mTheme.Border(), 4.0f)));
    };

    std::string gear = resource_browser::MetaText(representative->metadata, "gear");

    if (gear.empty())
    {
        gear = resource_browser::MetaText(representative->metadata, "tone3000Category");
    }

    if (gear.empty())
    {
        gear = representative->category;
    }

    const std::string platform = resource_browser::MetaText(representative->metadata, "platform");
    const std::string noun = (hasNam && hasIr) ? "items" : (hasIr ? "IRs" : "models");
    std::vector<std::pair<std::string, std::string>> info;

    if (!gear.empty())
    {
        info.emplace_back("Gear", gear);
    }

    if (!platform.empty())
    {
        info.emplace_back("Platform", platform);
    }

    info.emplace_back("In library", std::to_string(items.size()) + " " + noun);

    if (!creator.empty())
    {
        info.emplace_back("Creator", creator);
    }

    std::vector<Ptr> badges;

    for (const auto& [label, value] : info)
    {
        badges.push_back(badge(label, value));
        badges.push_back(HGap(6));
    }

    badges.push_back(Stretch());
    column.push_back(FixedHeight(24, HScroll(Row(badges))));
    column.push_back(VGap(8));

    auto paragraph = std::make_shared<Paragraph>(
        mTheme, description.empty() ? std::string("No description provided.") : description, inner, 11.5f);
    paragraph->Colour(mTheme.TextSecondary());
    column.push_back(paragraph);
    column.push_back(VGap(8));

    std::vector<Ptr> tagChips;

    for (const auto& tag : tags)
    {
        tagChips.push_back(badge("", tag));
        tagChips.push_back(HGap(4));
    }

    if (tagChips.empty())
    {
        auto none = std::make_shared<Text>(mTheme, "No tags", 11.0f);
        none->Colour(mTheme.TextMuted()).Fixed(true);
        tagChips.push_back(none);
    }

    tagChips.push_back(Stretch());
    column.push_back(FixedHeight(24, HScroll(Row(tagChips))));

    return Pad(margin, 2, margin, 8,
               Over(PadXY(12, 10, Col(column)), el::share(Surface(mTheme.Card(), mTheme.Border(), 6.0f))));
}

/// What a details panel shows, whichever list its row is in.
struct Shell::DetailsSubject
{
    std::string key; // which panel this is, for All metadata's open state
    std::string type, id, name, kind, path, description, size;
    bool fileThere = true; // Show in folder makes sense
    std::vector<std::string> usedBy;
    std::vector<guitarfx::uiclient::ResourceUseItem> usedByItems;
    int usedByCount = 0;
    std::vector<std::string> tags, otherLocations;
    nlohmann::json metadata = nlohmann::json::object();
};

namespace
{
std::string UseKindLabel(const std::string& kind)
{
    if (kind == "preset")
    {
        return "Preset";
    }

    if (kind == "blend")
    {
        return "Blend";
    }

    if (kind == "composite")
    {
        return "Composite";
    }

    if (kind == "effectPreset")
    {
        return "Effect preset";
    }

    if (kind == "customEffect")
    {
        return "Custom effect";
    }

    if (kind == "globalChain")
    {
        return "Global chain";
    }

    return kind.empty() ? std::string("Preset") : kind;
}

std::vector<guitarfx::uiclient::ResourceUseItem> ResolveUsageItems(
    const guitarfx::uiclient::ClientState& state, const std::string& type, const std::string& id,
    const std::string& path, const std::vector<guitarfx::uiclient::ResourceUseItem>& items,
    const std::vector<std::string>& names)
{
    if (!items.empty())
    {
        return items;
    }

    std::vector<guitarfx::uiclient::ResourceUseItem> out;

    for (const auto& label : names)
    {
        guitarfx::uiclient::ResourceUseItem item;

        if (label.rfind("Blend: ", 0) == 0)
        {
            item.kind = "blend";
            item.name = label.substr(7);
        }
        else
        {
            item.kind = "preset";
            item.name = label;
        }

        out.push_back(std::move(item));
    }

    if (out.empty() && guitarfx::uiclient::models_irs::ActiveChainUse(state).Has(type, id, path))
    {
        guitarfx::uiclient::ResourceUseItem live;
        live.kind = state.activePresetId.empty() ? "globalChain" : "preset";
        live.id = state.activePresetId;
        live.name = (state.activePreset && !state.activePreset->name.empty()) ? state.activePreset->name
                                                                              : std::string("Active signal chain");
        out.push_back(std::move(live));
    }

    return out;
}
} // namespace

Ptr Shell::BuildDetailsPanel(const DetailsSubject& subject, float width, const DetailsHooks& hooks,
                             std::vector<Ptr> column)
{
    namespace mi = guitarfx::uiclient::models_irs;
    const float margin = DetailsMargin(width);
    const float inner = std::max(180.0f, width - 2.0f * margin - 24.0f);
    const float labelWidth = std::min(120.0f, inner * 0.3f);
    const int usageCount =
        std::max<int>(subject.usedByCount, std::max<int>(static_cast<int>(subject.usedByItems.size()),
                                                         static_cast<int>(subject.usedBy.size())));
    const bool showTabs = hooks.usageTab && !subject.usedByItems.empty();
    const bool onUsedBy = showTabs && !subject.key.empty() && mDetailsTabUsedByKey == subject.key;

    const auto postRedraw = [this, redraw = hooks.redraw, alive = std::weak_ptr<bool>(mAlive)] {
        mSession.View().post([this, redraw, alive] {
            if (!alive.lock())
            {
                return;
            }

            if (redraw)
            {
                redraw();
            }
            else
            {
                Mark(kPage);
            }
        });
    };

    const auto switchTab = [this, key = subject.key, postRedraw](bool toUsedBy) {
        mDetailsTabUsedByKey = toUsedBy ? key : std::string();
        postRedraw();
    };

    const auto makeTabHeader = [&]() -> Ptr {
        const std::string usedLabel = "Used by (" + std::to_string(usageCount) + ")";
        auto tabs = std::make_shared<Segmented>(mTheme, std::vector<std::string>{"Details", usedLabel});
        tabs->Select(onUsedBy ? 1 : 0);
        tabs->onSelect = [switchTab](int index) { switchTab(index == 1); };
        const float tabW = std::min(inner, 224.0f);
        return Pad(0, 0, 0, 8, FixedHeight(28, Row({FixedWidth(tabW, tabs), Stretch()})));
    };

    if (onUsedBy)
    {
        std::vector<Ptr> usageCol;
        usageCol.push_back(makeTabHeader());

        for (const auto& item : subject.usedByItems)
        {
            const bool isActive = item.kind == "preset" && !item.id.empty() && item.id == mState.activePresetId;
            const bool canPlay = item.kind == "preset" && !item.id.empty();
            const bool canEdit = (item.kind == "preset" && !item.id.empty()) ||
                                 (item.kind == "composite" && !item.id.empty()) ||
                                 (item.kind == "blend" && !item.id.empty()) || item.kind == "globalChain";

            auto playAction = [this, id = item.id, name = item.name] {
                if (id == mState.activePresetId)
                {
                    return;
                }

                ConfirmDiscardThen("Load " + name, [this, id] { mSession.Commands().LoadPreset(id); });
            };
            auto editAction = [this, kind = item.kind, id = item.id, name = item.name] {
                if (kind == "preset" && !id.empty())
                {
                    if (id == mState.activePresetId)
                    {
                        ShowPage(Split() ? Page::Effect : Page::Chain);
                        return;
                    }

                    ConfirmDiscardThen("Edit " + name, [this, id] {
                        mSession.Commands().LoadPreset(id);
                        ShowPage(Split() ? Page::Effect : Page::Chain);
                    });
                    return;
                }

                if (kind == "composite" && !id.empty())
                {
                    OpenCompositeForEdit(id);
                    return;
                }

                if (kind == "blend" && !id.empty())
                {
                    mSettingsSection = SettingsSection::Library;
                    mLibraryAdvancedTab = 1;
                    ShowPage(Page::Settings);
                    return;
                }

                if (kind == "globalChain")
                {
                    ShowPage(Split() ? Page::Effect : Page::Chain);
                }
            };

            auto kindText = std::make_shared<Text>(mTheme, UseKindLabel(item.kind), 10.0f);
            kindText->Colour(mTheme.TextMuted()).Fixed(true);
            auto kindPill = FixedHeight(
                20, Over(PadXY(7, 2, Middle(kindText)), el::share(Surface(mTheme.Elevated(), mTheme.Border(), 10.0f))));

            Ptr nameEl;

            if (canPlay || canEdit)
            {
                std::function<void()> primaryAction =
                    canPlay ? std::function<void()>(playAction) : std::function<void()>(editAction);
                auto nameBtn =
                    std::make_shared<Button>(mTheme, item.name, std::move(primaryAction), Button::Style::Flat);
                nameBtn->TextSize(11.5f).FaceHeight(22.0f);
                nameBtn->Tooltip(canPlay ? "Load and listen to " + item.name : "Edit " + item.name);
                nameEl = FixedHeight(24, nameBtn);
            }
            else
            {
                auto nameLabel = std::make_shared<Text>(mTheme, item.name, 11.5f);
                nameLabel->Colour(mTheme.Ink()).Fixed(false);
                nameEl = FixedHeight(24, Middle(nameLabel));
            }

            std::vector<Ptr> rowItems;
            rowItems.push_back(Middle(kindPill));
            rowItems.push_back(HGap(8));
            rowItems.push_back(Middle(nameEl));

            if (isActive)
            {
                auto activeText = std::make_shared<Text>(mTheme, "Active", 10.0f);
                activeText->Colour(mTheme.Accent()).Fixed(true);
                auto activePill = FixedHeight(
                    18, Over(PadXY(6, 1, Middle(activeText)),
                             el::share(Surface(mTheme.Accent().opacity(0.18f), mTheme.Accent().opacity(0.4f), 9.0f))));
                rowItems.push_back(HGap(6));
                rowItems.push_back(Middle(activePill));
            }

            rowItems.push_back(Stretch());

            if (canPlay)
            {
                auto playBtn = std::make_shared<Button>(mTheme, "Play", playAction, Button::Style::Flat);
                playBtn->TextSize(10.5f).FaceHeight(20.0f);
                playBtn->Tooltip("Load and listen to " + item.name);
                rowItems.push_back(Middle(FixedHeight(22, playBtn)));
            }

            if (canEdit)
            {
                if (canPlay)
                {
                    rowItems.push_back(HGap(4));
                }

                auto editBtn = std::make_shared<Button>(mTheme, "Edit", editAction, Button::Style::Plain);
                editBtn->TextSize(10.5f).FaceHeight(20.0f);
                editBtn->Tooltip(item.kind == "preset" ? "Load and edit " + item.name : "Edit " + item.name);
                rowItems.push_back(Middle(FixedHeight(22, editBtn)));
            }

            auto rowCard = Over(PadXY(8, 4, FixedHeight(30, Row(std::move(rowItems)))),
                                el::share(Surface(mTheme.Input(), mTheme.Border(), 5.0f)));
            usageCol.push_back(Pad(0, 0, 0, 4, rowCard));
        }

        auto body = Pad(12, 8, 12, 6, Col(std::move(usageCol)));
        return Pad(margin, 0, margin, 6, Over(body, el::share(Surface(mTheme.Card(), mTheme.Border(), 6.0f))));
    }

    if (showTabs)
    {
        column.insert(column.begin(), makeTabHeader());
    }

    if (subject.description.find_first_not_of(" \t\r\n") != std::string::npos)
    {
        auto paragraph = std::make_shared<Paragraph>(mTheme, subject.description, inner, 11.0f);
        paragraph->Colour(mTheme.TextSecondary());
        column.push_back(Pad(0, 0, 0, 8, paragraph));
    }

    const DetailsTable table{mTheme, column, inner, labelWidth};
    const auto small = [this](const std::string& label, std::function<void()> onClick) {
        auto button = std::make_shared<Button>(mTheme, label, std::move(onClick), Button::Style::Flat);
        button->TextSize(10.5f).FaceHeight(18.0f);
        return Ptr(FixedHeight(20, button));
    };

    table.Add("Name", table.Value(subject.name));
    table.Add("Kind", table.Value(subject.kind));

    if (!subject.path.empty())
    {
        std::vector<Ptr> actions;

        if (subject.fileThere)
        {
            actions.push_back(
                small("Show in folder", [this, path = subject.path] { mSession.Commands().RevealFileInFolder(path); }));
            actions.push_back(HGap(6));
        }

        actions.push_back(small("Copy path", [this, path = subject.path] {
            el::set_clipboard({{"text/plain", path}});
            ShowToast("Path copied", path, false);
        }));
        actions.push_back(Stretch());
        table.Add("Path", Col({table.Value(subject.path), VGap(2), Row(actions)}));
    }

    if (!subject.size.empty())
    {
        table.Add("Size", table.Value(subject.size));
    }

    if (showTabs)
    {
        const std::string summary =
            "View " + std::to_string(usageCount) + (usageCount == 1 ? " item \xE2\x86\x92" : " items \xE2\x86\x92");
        table.Add("Used by", Row({small(summary, [switchTab] { switchTab(true); }), Stretch()}));
    }
    else if (!subject.usedBy.empty())
    {
        std::string line;

        for (const auto& user : subject.usedBy)
        {
            line += (line.empty() ? "" : ", ") + user;
        }

        if (subject.usedByCount > static_cast<int>(subject.usedBy.size()))
        {
            line += " (+" + std::to_string(subject.usedByCount - static_cast<int>(subject.usedBy.size())) + " more)";
        }

        table.Add("Used by", table.Value(line));
    }

    {
        std::string joined;

        for (const auto& t : subject.tags)
        {
            joined += (joined.empty() ? "" : ", ") + t;
        }

        auto value = table.Value(joined.empty() ? std::string("None") : joined);

        if (hooks.onEditTags)
        {
            table.Add("Tags",
                      Col({value, VGap(2), Row({small("Edit tags\xE2\x80\xA6", hooks.onEditTags), Stretch()})}));
        }
        else if (!joined.empty())
        {
            table.Add("Tags", value);
        }
    }

    if (!subject.otherLocations.empty())
    {
        std::vector<Ptr> copies;

        for (const auto& location : subject.otherLocations)
        {
            copies.push_back(table.Value(location));
            copies.push_back(
                Row({small("Show in folder", [this, location] { mSession.Commands().RevealFileInFolder(location); }),
                     Stretch()}));
            copies.push_back(VGap(2));
        }

        table.Add("Other copies", Col(std::move(copies)));
    }

    // The capture's own facts, each once; what they were read from is not repeated below.
    std::set<std::string> shown{"imageUrl", "tags"};

    for (const auto& fact : mi::CaptureFacts(subject.metadata, subject.type, &shown))
    {
        table.Add(fact.label, table.Value(fact.value));
    }

    // Everything else as stored, closed until asked for.
    const bool open = !subject.key.empty() && mDetailsMetadataOpen == subject.key;
    auto disclose = std::make_shared<Button>(
        mTheme, std::string(open ? "\xE2\x96\xBE" : "\xE2\x96\xB8") + " All metadata",
        [this, key = subject.key, open, redraw = hooks.redraw, alive = std::weak_ptr<bool>(mAlive)] {
            mDetailsMetadataOpen = open ? std::string() : key;
            // The panel is inside the list this redraws: once the click has returned.
            mSession.View().post([this, redraw, alive] {
                if (!alive.lock())
                {
                    return;
                }

                if (redraw)
                {
                    redraw();
                }
                else
                {
                    Mark(kPage);
                }
            });
        },
        Button::Style::Flat);
    disclose->TextSize(10.5f).FaceHeight(18.0f);
    column.push_back(Pad(0, 6, 0, 2, Row({FixedHeight(20, disclose), Stretch()})));

    if (open)
    {
        if (!subject.id.empty())
        {
            table.Add("ID", table.Value(subject.id));
        }

        std::set<std::string> used;

        for (const auto& [key, value] : subject.metadata.items())
        {
            auto text = MetadataValue(value);

            if (text.empty() || shown.count(key) > 0)
            {
                continue;
            }

            auto label = MetadataLabel(key);
            label = used.insert(label).second ? label : SpacedLabel(key);
            table.Add(label, table.Value(text));
        }
    }

    auto body = Pad(12, 8, 12, 10, Col(column));
    return Pad(margin, 0, margin, 6, Over(body, el::share(Surface(mTheme.Card(), mTheme.Border(), 6.0f))));
}

Ptr Shell::LibraryDetailsPanel(const std::string& resourceType, const std::string& resourceId, float width,
                               DetailsHooks hooks)
{
    namespace mi = guitarfx::uiclient::models_irs;
    const auto* r = mState.FindLibraryResource(resourceType, resourceId);

    if (r == nullptr)
    {
        return std::make_shared<el::element>();
    }

    DetailsSubject subject;
    subject.key = "lib:" + resourceType + ":" + resourceId;
    subject.type = resourceType;
    subject.id = r->id;
    subject.name = r->name.empty() ? r->id : r->name;
    subject.kind = mi::RowKind(resourceType, r->category);
    subject.path = r->filePath;
    subject.fileThere = !r->fileMissing;
    subject.description = r->description;
    subject.size = r->fileSizeBytes > 0 ? FormatBytes(static_cast<std::int64_t>(r->fileSizeBytes)) : std::string();
    subject.usedBy = r->usedBy;
    subject.usedByItems = ResolveUsageItems(mState, resourceType, r->id, r->filePath, r->usedByItems, r->usedBy);
    subject.usedByCount = std::max<int>(r->usedByCount, static_cast<int>(subject.usedByItems.size()));
    subject.tags = ResourceTags(*r);
    subject.metadata = r->metadata.is_object() ? r->metadata : nlohmann::json::object();

    // Tone3000 actions: tone card when matched, plus content-hash lookup whenever available.
    const float margin = DetailsMargin(width);
    const float inner = std::max(180.0f, width - 2.0f * margin - 24.0f);
    std::vector<Ptr> head;
    const bool matched = mi::IsToneMatched(subject.metadata);

    if (matched)
    {
        AppendToneCard(head, subject.metadata, inner, false, hooks.onOpenTone);
    }

    if (IsFeatureEnabled(mState, Feature::Tone3000) && FolderToneLookup::CanLookUpEntry(*r))
    {
        const bool busy = mSession.FolderLookup().LookingUpEntry(resourceType, resourceId);
        const std::string label =
            busy ? "Looking up on Tone3000\xE2\x80\xA6" : (matched ? "Look up on Tone3000" : "Identify on Tone3000");
        auto find = std::make_shared<Button>(
            mTheme, label, [this, resourceType, resourceId, hooks, alive = std::weak_ptr<bool>(mAlive)] {
                const auto* entry = mState.FindLibraryResource(resourceType, resourceId);
                const auto name = entry != nullptr ? entry->name : resourceId;
                mSession.FolderLookup().LookUpEntry(
                    resourceType, resourceId,
                    [this, alive, resourceType, resourceId, name, hooks](const EntryLookupResult& result) {
                        if (!alive.lock())
                        {
                            return;
                        }

                        const auto notice = NoticeFor(result, resourceType, name);
                        ShowToast(notice.title, notice.body, notice.error);

                        if (result.found && result.tone && !result.tone->id.empty() && hooks.onMatched)
                        {
                            hooks.onMatched(resourceId, result.tone->id);
                        }
                        else if (hooks.redraw)
                        {
                            hooks.redraw();
                        }
                    });

                if (hooks.redraw)
                {
                    hooks.redraw();
                }
            });
        find->TextSize(11.0f).Enabled(!busy);
        find->Tooltip("Find the Tone3000 model with the same content, whatever this file is called, and take its "
                      "tone's details");
        head.push_back(Pad(0, 0, 0, 8, Row({find, Stretch()})));
    }

    // A local entry whose file has gone can be pointed at where it is now.
    if (r->fileMissing && !library_manager::PathActionLabel({r, resourceType}).empty())
    {
        auto locate = std::make_shared<Button>(mTheme, "Locate file\xE2\x80\xA6", [this, resourceType, resourceId] {
            mSession.Commands().BrowseLibraryResourcePath(resourceType, resourceId);
        });
        locate->TextSize(11.0f);
        locate->Tooltip("The file is not where it was. Choose where it is now.");
        head.push_back(Pad(0, 0, 0, 8, Row({locate, Stretch()})));
    }

    return BuildDetailsPanel(subject, width, hooks, std::move(head));
}

Ptr Shell::FolderFileDetailsPanel(const ResourceFolderListing::File& file, const nlohmann::json* tone, float width,
                                  DetailsHooks hooks)
{
    namespace mi = guitarfx::uiclient::models_irs;
    const auto* entry = mi::LibraryEntryOf(mState, file);
    DetailsSubject subject;
    subject.key = "file:" + file.path;
    subject.type = file.resourceType;
    subject.name = mi::ListedName(file);
    subject.kind = mi::RowKind(file.resourceType, entry != nullptr ? entry->category : std::string());
    subject.path = file.path;
    subject.fileThere = file.indexStatus != "missing" && file.indexStatus != "offline";
    subject.size = file.sizeBytes > 0 ? FormatBytes(file.sizeBytes) : std::string();
    subject.tags = mi::FolderRowFacts(file, entry).tags;
    subject.otherLocations = file.otherLocations;
    subject.metadata = file.metadata.is_object() ? file.metadata : nlohmann::json::object();

    if (entry != nullptr)
    {
        subject.id = entry->id;
        subject.usedBy = entry->usedBy;
        subject.usedByItems =
            ResolveUsageItems(mState, file.resourceType, entry->id, file.path, entry->usedByItems, entry->usedBy);
        subject.usedByCount = std::max<int>(entry->usedByCount, static_cast<int>(subject.usedByItems.size()));
    }
    else
    {
        subject.usedByItems = ResolveUsageItems(mState, file.resourceType, {}, file.path, {}, {});
        subject.usedByCount = static_cast<int>(subject.usedByItems.size());
    }

    // What a lookup found, or what the index kept of an earlier one, says which tone it is.
    const nlohmann::json* matched = tone != nullptr && tone->is_object() && mi::IsToneMatched(*tone) ? tone : nullptr;

    if (matched == nullptr && file.externalMetadata.is_object() && mi::IsToneMatched(file.externalMetadata))
    {
        matched = &file.externalMetadata;
    }

    const float margin = DetailsMargin(width);
    const float inner = std::max(180.0f, width - 2.0f * margin - 24.0f);
    std::vector<Ptr> head;

    if (matched != nullptr)
    {
        AppendToneCard(head, *matched, inner, false, hooks.onOpenTone);
    }

    if (IsFeatureEnabled(mState, Feature::Tone3000) && subject.fileThere && FolderToneLookup::CanLookUp(file))
    {
        const bool busy = mSession.FolderLookup().Running();
        const std::string label = busy ? "Looking up on Tone3000\xE2\x80\xA6"
                                       : (matched != nullptr ? "Look up on Tone3000" : "Identify on Tone3000");
        auto find = std::make_shared<Button>(mTheme, label, [this, file, hooks, alive = std::weak_ptr<bool>(mAlive)] {
            const auto again = [this, hooks, alive] {
                if (!alive.lock())
                {
                    return;
                }

                if (hooks.redraw)
                {
                    hooks.redraw();
                }
                else
                {
                    Mark(kPage);
                }
            };
            mSession.FolderLookup().Start(
                {file}, again,
                [this, again, alive](const FolderToneLookup::Summary& summary) {
                    if (!alive.lock())
                    {
                        return;
                    }

                    if (!summary.error.empty())
                    {
                        ShowToast("Could not identify it", summary.error, true);
                    }
                    else if (summary.found == 0)
                    {
                        ShowToast("Not found on Tone3000", "No Tone3000 model has the same content.", false);
                    }

                    again();
                },
                true);
        });
        find->TextSize(11.0f).Enabled(!busy);
        head.push_back(Pad(0, 0, 0, 8, Row({find, Stretch()})));
    }

    return BuildDetailsPanel(subject, width, hooks, std::move(head));
}

void Shell::ConfirmDeleteLibraryResource(const std::string& resourceType, const std::string& resourceId,
                                         el::rect anchor)
{
    const auto* r = mState.FindLibraryResource(resourceType, resourceId);

    if (r == nullptr)
    {
        return;
    }

    // The engine refuses one in use; the usage asked for when the row's menu opened says so here.
    mSession.Commands().QueryResourceUsage(resourceType, resourceId);
    const std::string name = r->name.empty() ? r->id : r->name;
    const auto usage = mState.resourceUsage.find(resourceType + ":" + resourceId);
    std::vector<MenuItem> confirm{{"Delete " + name + " from the library?", false, true, {}}};

    if (usage == mState.resourceUsage.end())
    {
        // Not offered until the engine says nothing uses it.
        confirm.push_back({"Checking whether it is in use...", false, true, {}});
    }
    else if (usage->second.inUse)
    {
        confirm.push_back({usage->second.detail + ": it cannot be deleted while in use.", false, true, {}});
    }
    else
    {
        confirm.push_back({"Delete", false, false, [this, resourceType, resourceId] {
                               mSession.Commands().DeleteLibraryResource(resourceType, resourceId);
                           }});
    }

    confirm.push_back({"Cancel", false, false, [] {}});
    OpenDropdown(anchor, std::move(confirm), 300.0f);
}

void Shell::EditLibraryResource(const std::string& resourceType, const std::string& resourceId, el::rect anchor)
{
    // The web UI's Edit resource popover (resourceBrowser.ts), over the row; the browser stays
    // open behind it.
    const auto* r = mState.FindLibraryResource(resourceType, resourceId);

    if (r == nullptr)
    {
        return;
    }

    const auto provider = Lower(
        MetadataValue(r->metadata.is_object() ? r->metadata.value("provider", nlohmann::json()) : nlohmann::json()));

    if (provider == "built-in" || provider == "builtin" || provider == "factory")
    {
        ShowToast("Built-in", "Built-in models and IRs cannot be edited.", false);
        return;
    }

    const auto name = TrimmedText(r->name);
    const auto category = TrimmedText(r->category);
    const auto shownName = name.empty() ? r->id : name;
    // The category is shown and saved as it is: one left empty stays empty.
    OpenResourceEditor(
        anchor, resourceType, shownName, category, ResourceTags(*r),
        [this, resourceType, resourceId](std::string name, std::string category, std::vector<std::string> tags) {
            name = name.empty() ? resourceId : name;
            mSession.Commands().UpdateLibraryResource(resourceType, resourceId, name, category, tags);
            ShowToast("Saved", name, false);
        },
        library_manager::SuggestTagsForItem(mState, {r, resourceType}, shownName, ResourceTags(*r)));
}

std::vector<std::string> Shell::SuggestFolderFileTags(const std::string& name, const std::string& path,
                                                      const std::vector<std::string>& tags) const
{
    // The folder a file sits in often names the amp or the pack.
    library_manager::TagSuggestionSubject subject;
    subject.name = name;
    subject.tags = tags;
    const auto end = path.find_last_of("/\\");

    if (end != std::string::npos && end > 0)
    {
        const auto start = path.find_last_of("/\\", end - 1);
        subject.folder =
            path.substr(start == std::string::npos ? 0 : start + 1, end - (start == std::string::npos ? 0 : start + 1));
    }

    return library_manager::SuggestTags(subject, library_manager::KnownTags(mState));
}

void Shell::OpenResourceEditor(el::rect anchor, const std::string& resourceType, const std::string& name,
                               const std::string& category, const std::vector<std::string>& tags,
                               std::function<void(std::string, std::string, std::vector<std::string>)> onSave,
                               std::vector<std::string> suggestedTags)
{
    struct Fields
    {
        std::shared_ptr<el::basic_input_box> name, category, tags;
    };

    auto fields = std::make_shared<Fields>();
    std::string tagText;

    for (const auto& t : tags)
    {
        tagText += (tagText.empty() ? "" : ", ") + t;
    }

    const auto field = [this](const char* label, const char* placeholder, const std::string& value,
                              std::shared_ptr<el::basic_input_box>& box) -> Ptr {
        auto [element, input] = el::input_box(placeholder, Font(Weight::Regular), 1.0f);
        input->set_text(value);
        box = input;
        auto title = std::make_shared<Text>(mTheme, label, 11.0f, Weight::SemiBold);
        title->Colour(mTheme.TextSecondary());
        auto boxed = Over(PadXY(8, 0, Middle(el::share(std::move(element)))),
                          el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));
        return Col({FixedHeight(18, title), FixedHeight(32, boxed), VGap(8)});
    };

    auto save = std::make_shared<Button>(
        mTheme, "Save",
        [this, fields, onSave] {
            auto tags = guitarfx::uiclient::models_irs::ParseTagList(fields->tags->get_utf8());
            auto name = TrimmedText(fields->name->get_utf8());
            auto category = TrimmedText(fields->category->get_utf8());
            CloseDropdown();

            if (onSave)
            {
                onSave(std::move(name), std::move(category), std::move(tags));
            }
        },
        Button::Style::Primary);
    save->MinWidth(80);
    auto cancel = std::make_shared<Button>(mTheme, "Cancel", [this] { CloseDropdown(); }, Button::Style::Plain);
    cancel->MinWidth(80);
    auto heading =
        std::make_shared<Text>(mTheme, resourceType == "ir" ? "Edit IR" : "Edit model", 13.0f, Weight::SemiBold);
    std::vector<Ptr> column{FixedHeight(26, heading), VGap(4), field("Name", "Name", name, fields->name),
                            field("Category", "Category", category, fields->category)};
    float height = 26.0f + 4.0f + 2.0f * 58.0f;

    if (resourceType == "ir")
    {
        // The IR slots' categories, as the web field's suggestions.
        std::vector<Ptr> chips;

        for (const char* suggestion : {"cab", "reverb"})
        {
            auto chip = std::make_shared<Button>(
                mTheme, suggestion, [fields, suggestion] { fields->category->set_text(suggestion); },
                Button::Style::Flat);
            chip->TextSize(11.0f);
            chips.push_back(chip);
            chips.push_back(HGap(4));
        }

        chips.push_back(Stretch());
        column.push_back(Pad(0, -6, 0, 8, FixedHeight(26, Row(chips))));
        height += 28.0f;
    }

    column.push_back(field("Tags", "Tags, separated by commas", tagText, fields->tags));

    if (!suggestedTags.empty())
    {
        // What it could be tagged with: a click adds one to the tags, nothing is saved until Save.
        auto suggested = MakeSuggestedTags(
            mTheme, mSession.View(), std::move(suggestedTags), 336.0f, mTheme.TextSecondary(),
            [fields](const std::string& tag) {
                auto text = fields->tags->get_utf8();
                const auto last = text.find_last_not_of(" \t");
                const bool open = last == std::string::npos || text[last] == ',';
                fields->tags->set_text(text + (open ? (text.empty() || text.back() == ' ' ? "" : " ") : ", ") + tag);
            });
        column.push_back(Pad(0, -4, 0, 6, FixedHeight(suggested.height, suggested.slot)));
        height += suggested.height + 2.0f;
    }

    column.push_back(FixedHeight(32, Row({Stretch(), cancel, HGap(8), save})));
    height += 58.0f + 32.0f + 20.0f;
    auto panel = Pad(12, 10, 12, 10, Col(column));
    CloseDropdown();
    mDropdown = KeyLayer(PlacePanel(panel, el::rect{anchor.right - 360.0f, anchor.top, anchor.right, anchor.bottom},
                                    360.0f, height, false, [this] { CloseDropdown(); }));
    mSession.View().add(mDropdown);
}

void Shell::OpenTagManagerDialog(TagManagerAdapter adapter, std::string initialQuery)
{
    struct State
    {
        TagManagerAdapter adapter;
        std::string query;
        std::shared_ptr<el::basic_input_box> searchBox;
        Ptr searchElement;
        SlotPtr listSlot;
    };

    auto st = std::make_shared<State>();
    st->adapter = std::move(adapter);
    st->query = std::move(initialQuery);

    const auto looseKey = [](const std::string& raw) {
        std::string out;

        for (unsigned char c : raw)
        {
            if (std::isalnum(c))
            {
                out.push_back(static_cast<char>(std::tolower(c)));
            }
        }

        return out;
    };

    const auto refill = std::make_shared<std::function<void()>>();
    const std::weak_ptr<std::function<void()>> weakRefill = refill;
    *refill = [this, st, weakRefill, looseKey] {
        if (!st->listSlot)
        {
            return;
        }

        const auto allCounts =
            st->adapter.getTagCounts ? st->adapter.getTagCounts() : std::vector<std::pair<std::string, int>>{};
        const std::string qLower = Lower(st->query);

        std::vector<Ptr> rows;

        // Detect near-duplicate tag groups (e.g. "hi-gain" / "high gain" / "HiGain") for 1-click merge.
        if (qLower.empty())
        {
            std::map<std::string, std::vector<std::pair<std::string, int>>> buckets;

            for (const auto& entry : allCounts)
            {
                const auto k = looseKey(entry.first);

                if (!k.empty())
                {
                    buckets[k].push_back(entry);
                }
            }

            int shownGroups = 0;

            for (auto& [k, grp] : buckets)
            {
                if (grp.size() < 2 || shownGroups >= 3)
                {
                    continue;
                }

                std::sort(grp.begin(), grp.end(), [](const auto& a, const auto& b) {
                    if (a.second != b.second)
                    {
                        return a.second > b.second;
                    }

                    const auto la = Lower(a.first);
                    const auto lb = Lower(b.first);
                    return la != lb ? la < lb : a.first < b.first;
                });

                const auto& canonical = grp.front();
                std::vector<std::string> others;
                std::string summary = "\"" + canonical.first + "\" (" + std::to_string(canonical.second) + ")";

                for (std::size_t i = 1; i < grp.size(); ++i)
                {
                    summary += " \xC2\xB7 \"" + grp[i].first + "\" (" + std::to_string(grp[i].second) + ")";

                    if (!st->adapter.isBuiltInTag || !st->adapter.isBuiltInTag(grp[i].first))
                    {
                        others.push_back(grp[i].first);
                    }
                }

                if (others.empty())
                {
                    continue;
                }

                ++shownGroups;
                auto lbl = std::make_shared<Text>(mTheme, "Similar: " + summary, 10.5f);
                lbl->Colour(mTheme.TextSecondary());
                auto mergeBtn = std::make_shared<Button>(
                    mTheme, "Merge into \"" + canonical.first + "\"",
                    [st, weakRefill, target = canonical.first, others] {
                        for (const auto& src : others)
                        {
                            if (st->adapter.onRenameTag)
                            {
                                st->adapter.onRenameTag(src, target);
                            }
                        }

                        if (const auto fn = weakRefill.lock())
                        {
                            (*fn)();
                        }
                    },
                    Button::Style::Flat);
                mergeBtn->TextSize(10.5f);
                rows.push_back(Rounded(
                    mTheme.Elevated(), 6.0f,
                    Pad(8, 4, 8, 4, FixedHeight(26, Row({Stretch(Middle(lbl), 1.0), HGap(8), Middle(mergeBtn)})))));
                rows.push_back(VGap(4));
            }

            if (shownGroups > 0)
            {
                rows.push_back(VGap(4));
            }
        }

        auto sortedCounts = allCounts;
        std::sort(sortedCounts.begin(), sortedCounts.end(), [](const auto& a, const auto& b) {
            const auto la = Lower(a.first);
            const auto lb = Lower(b.first);
            return la != lb ? la < lb : a.first < b.first;
        });

        int shown = 0;

        for (const auto& [tag, count] : sortedCounts)
        {
            if (!qLower.empty() && Lower(tag).find(qLower) == std::string::npos)
            {
                continue;
            }

            ++shown;
            const bool active = st->adapter.isFilterActive && st->adapter.isFilterActive(tag);
            const bool builtIn = st->adapter.isBuiltInTag && st->adapter.isBuiltInTag(tag);

            auto nameLbl = std::make_shared<Text>(mTheme, tag, 12.0f, Weight::Medium);
            nameLbl->Colour(active ? mTheme.Accent() : mTheme.Text());
            auto countLbl =
                std::make_shared<Text>(mTheme, std::to_string(count) + (count == 1 ? " item" : " items"), 10.5f);
            countLbl->Colour(mTheme.TextMuted());

            auto filterBtn = std::make_shared<Button>(
                mTheme, active ? "Filtered" : "Filter",
                [st, weakRefill, tag] {
                    if (st->adapter.onToggleFilter)
                    {
                        st->adapter.onToggleFilter(tag);
                    }

                    if (const auto fn = weakRefill.lock())
                    {
                        (*fn)();
                    }
                },
                Button::Style::Flat);
            filterBtn->Selected(active).TextSize(10.5f);

            std::vector<Ptr> actions{Middle(filterBtn)};

            if (builtIn)
            {
                auto lockLbl = std::make_shared<Text>(mTheme, "Built-in", 10.5f);
                lockLbl->Colour(mTheme.TextMuted());
                actions.push_back(HGap(8));
                actions.push_back(Middle(lockLbl));
            }
            else
            {
                auto renameBtn = std::make_shared<Button>(
                    mTheme, "Rename\xE2\x80\xA6",
                    [this, st, tag, count] {
                        PromptOptions opts;
                        opts.placeholder = "New tag name (enter an existing tag to merge)";
                        PostPrompt("Rename / Merge \"" + tag + "\" (" + std::to_string(count) + ")", tag, "Apply", opts,
                                   [this, st, tag](const std::string& entered) {
                                       const auto next = TrimmedText(entered);

                                       if (!next.empty() && next != tag && st->adapter.onRenameTag)
                                       {
                                           st->adapter.onRenameTag(tag, next);
                                       }

                                       OpenTagManagerDialog(st->adapter, st->query);
                                   });
                    },
                    Button::Style::Flat);
                renameBtn->TextSize(10.5f);

                auto delBtn = std::make_shared<Button>(
                    mTheme, "Delete",
                    [this, st, tag, count] {
                        OpenConfirm("Delete Tag",
                                    "Remove tag \"" + tag + "\" from " + std::to_string(count) +
                                        (count == 1 ? " item?" : " items?"),
                                    "Delete", [this, st, tag] {
                                        if (st->adapter.onDeleteTag)
                                        {
                                            st->adapter.onDeleteTag(tag);
                                        }

                                        OpenTagManagerDialog(st->adapter, st->query);
                                    });
                    },
                    Button::Style::Flat);
                delBtn->TextSize(10.5f);

                actions.push_back(HGap(6));
                actions.push_back(Middle(renameBtn));
                actions.push_back(HGap(4));
                actions.push_back(Middle(delBtn));
            }

            rows.push_back(Rounded(
                mTheme.Card(), 6.0f,
                Pad(10, 4, 10, 4,
                    FixedHeight(30, Row({Middle(nameLbl), HGap(8), Middle(countLbl), Stretch(), Tight(actions)})))));
            rows.push_back(VGap(4));
        }

        if (shown == 0)
        {
            auto empty = std::make_shared<Text>(
                mTheme, allCounts.empty() ? "No tags in this view yet." : "No tags match your search.", 11.5f);
            empty->Colour(mTheme.TextMuted());
            rows.push_back(FixedHeight(40, Middle(empty)));
        }

        Fill(*st->listSlot, Col(std::move(rows)));
        mSession.View().layout();
        mSession.View().refresh();
    };

    auto [searchEl, searchBox] = el::input_box("Search tags\xE2\x80\xA6", Font(Weight::Regular), 1.0f);
    st->searchBox = searchBox;
    st->searchBox->set_text(st->query);
    st->searchElement = el::share(std::move(searchEl));
    st->searchBox->on_text = [st, refill](std::string_view typed) {
        st->query = std::string(typed);
        (*refill)();
    };

    st->listSlot = MakeSlot();
    std::vector<Ptr> bodyCols;

    if (!st->adapter.subtitle.empty())
    {
        auto sub = std::make_shared<Paragraph>(mTheme, st->adapter.subtitle, 520.0f, 11.0f);
        sub->Colour(mTheme.TextSecondary());
        bodyCols.push_back(Row({el::share(el::hold_any(sub)), Stretch()}));
        bodyCols.push_back(VGap(8));
    }

    bodyCols.push_back(FixedHeight(
        32, Over(PadXY(10, 0, Middle(st->searchElement)), el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)))));
    bodyCols.push_back(VGap(8));
    bodyCols.push_back(FixedHeight(320, VScroll(st->listSlot)));

    auto clearBtn = DialogButton(
        "Clear Filters",
        [st, refill] {
            if (st->adapter.onClearFilters)
            {
                st->adapter.onClearFilters();
            }

            (*refill)();
        },
        false);
    auto closeBtn = DialogButton("Close", [this] { CloseOverlay(); }, true);

    DialogParts parts;
    parts.title = st->adapter.title;
    parts.width = 560.0f;
    parts.height = 480.0f;
    parts.body = Col(std::move(bodyCols));
    parts.footerLeft = clearBtn;
    parts.actions = {closeBtn};
    ShowDialog(std::move(parts));
    // Refresh in place once the engine answers a rename, merge or delete (both resourceLibrary
    // and localIndexStatus). Cleared by CloseOverlay when the dialog goes.
    const auto refresh = [weakSt = std::weak_ptr<State>(st), weakRefill = std::weak_ptr<std::function<void()>>(refill),
                          alive = std::weak_ptr<bool>(mAlive)] {
        if (alive.lock() && weakSt.lock())
        {
            if (const auto fn = weakRefill.lock())
            {
                (*fn)();
            }
        }
    };
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Resources, refresh));
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::ResourceFolders, refresh));
    (*refill)();
}
} // namespace nanoq::ui
