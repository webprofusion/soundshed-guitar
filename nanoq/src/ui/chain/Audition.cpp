// Audition: the play button on a model or IR loads it into the chain for a listen, and a bar at
// the foot of the window offers to keep it, put back what was there, or step to its neighbours
// in the list it was played from (the web UI's signalPath/resourceAudition.ts).
//
// A file that is not in the library yet plays straight from its folder; nothing is added until
// it is kept. Leaving the bar alone leaves the chain as it sounds.

#include "ui/shell/Shell.h"

#include "ui/library/ModelsIrsPage.h"

#include "ui/UiText.h"
#include "uiclient/NodeLabels.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <functional>

namespace nanoq::ui
{
namespace
{
/// The bar's lit dot (.resource-audition-pulse).
class AuditionDot final : public el::element
{
  public:
    explicit AuditionDot(el::color colour) : mColour(colour)
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{8.0f, 8.0f}, {8.0f, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        const auto c = cycfi::artist::center_point(ctx.bounds);
        ctx.canvas.fill_style(mColour);
        ctx.canvas.add_circle(cycfi::artist::circle(c, 4.0f));
        ctx.canvas.fill();
    }

  private:
    el::color mColour;
};

std::string UpperAscii(std::string text)
{
    for (auto& c : text)
    {
        c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
    }

    return text;
}

std::string Trimmed(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    return first == std::string::npos ? std::string()
                                      : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}
} // namespace

Shell::AuditionSession* Shell::LiveAudition()
{
    if (!mAudition)
    {
        return nullptr;
    }

    const bool stillThere = mState.activePreset && mState.activePreset->id == mAudition->presetId &&
                            mState.activePreset->graph.FindNode(mAudition->nodeId) != nullptr;

    if (!stillThere)
    {
        EndAudition();
        return nullptr;
    }

    return &*mAudition;
}

void Shell::AuditionResource(const ResourceChainDrag& item, AuditionSteps steps,
                             std::optional<std::pair<std::string, ResourceDropSlot>> explicitTarget)
{
    const auto target = explicitTarget ? explicitTarget : FindResourceLoadTarget(item.resourceType);

    if (!target)
    {
        const std::string needed =
            item.resourceType == "ir" ? Tr("effects.irCabinetOrIrReverb") : Tr("effects.namAmpOrNamPedal");
        ShowToast(Tr("effects.noCompatibleNode"), Tr("effects.addANodeToThe", {{"needed", needed}}), false);
        return;
    }

    // Another one played while listening on the same slot goes on with that listen: what the slot
    // held before the first is still what Revert puts back.
    if (auto* live = LiveAudition();
        live != nullptr && live->nodeId == target->first && live->slot.resourceIndex == target->second.resourceIndex)
    {
        if (steps.item)
        {
            live->steps = std::move(steps);
        }

        LoadAudition(item);
        return;
    }

    const auto* node = mState.activePreset->graph.FindNode(target->first);

    if (node == nullptr)
    {
        return;
    }

    AuditionSession session;
    session.presetId = mState.activePreset->id;
    session.nodeId = node->id;
    session.resourceType = item.resourceType;
    session.slot = target->second;

    // The node as the chain names it, but never by the model in it, which is what changes.
    session.nodeLabel = Trimmed(node->title);

    if (session.nodeLabel.empty())
    {
        const auto* type = mState.FindEffectType(node->type);
        session.nodeLabel = type != nullptr && !type->name.empty() ? type->name : node->type;
    }

    const auto index = static_cast<std::size_t>(std::max(0, session.slot.resourceIndex));

    if (index < node->resources.size())
    {
        const auto& before = node->resources[index];

        if (before.IsLibraryRef())
        {
            session.originalId = before.resourceId;
        }
        else if (before.IsFilePath())
        {
            session.originalPath = guitarfx::util::PathToUtf8(before.filePath);
        }

        if (!session.originalId.empty() || !session.originalPath.empty())
        {
            session.originalName = guitarfx::uiclient::NodeResourceName(mState, *node, index);
        }
    }

    session.steps = std::move(steps);
    mAudition = std::move(session);
    LoadAudition(item);
}

void Shell::LoadAudition(const ResourceChainDrag& item)
{
    if (!mAudition)
    {
        return;
    }

    auto& session = *mAudition;
    session.current = item;
    auto& commands = mSession.Commands();

    if (item.kind == ResourceChainDrag::Kind::FolderFile && item.resourceId.empty())
    {
        commands.SetNodeResourceFile(session.nodeId, item.resourceType, item.filePath, session.slot.resourceIndex);
    }
    else
    {
        commands.SetNodeResource(session.nodeId, item.resourceType, item.resourceId, session.slot.resourceIndex);
    }

    NoteChainEdit();
    Mark(kChain | kPage);
    ShowAuditionBar();
    // Its row is marked, and brought into view where a step left it outside.
    mAuditionReveal = true;
    RefreshAuditionRows();
}

void Shell::StepAudition(int direction)
{
    auto* live = LiveAudition();

    if (live == nullptr || !live->steps.item)
    {
        return;
    }

    const auto& keys = live->steps.keys;
    const auto& current = live->current;
    const auto& key = current.kind == ResourceChainDrag::Kind::FolderFile ? current.filePath : current.resourceId;
    const auto at = std::find(keys.begin(), keys.end(), key);

    if (at == keys.end())
    {
        return;
    }

    const auto next = (at - keys.begin()) + direction;

    if (next < 0 || next >= static_cast<std::ptrdiff_t>(keys.size()))
    {
        return;
    }

    if (const auto item = live->steps.item(static_cast<std::size_t>(next)))
    {
        LoadAudition(*item);
    }
}

void Shell::KeepAudition()
{
    auto* live = LiveAudition();

    if (live == nullptr)
    {
        return;
    }

    const auto kept = *live;
    EndAudition();
    const auto& item = kept.current;

    // Only now does a file from a folder go into the library.
    if (item.kind == ResourceChainDrag::Kind::FolderFile && item.resourceId.empty() && !item.filePath.empty())
    {
        mSession.Commands().SaveLocalLibraryResource(item.resourceType, item.filePath, item.name, item.metadata,
                                                     kept.nodeId, kept.slot.resourceIndex, item.category, item.tags);
        NoteChainEdit();
        Mark(kChain | kPage);
    }

    ShowToast(Tr("common.kept"), item.name + " \xE2\x86\x92 " + kept.nodeLabel, false);
}

void Shell::RevertAudition()
{
    auto* live = LiveAudition();

    if (live == nullptr)
    {
        return;
    }

    const auto reverted = *live;
    EndAudition();
    auto& commands = mSession.Commands();

    if (reverted.originalId.empty() && !reverted.originalPath.empty())
    {
        commands.SetNodeResourceFile(reverted.nodeId, reverted.resourceType, reverted.originalPath,
                                     reverted.slot.resourceIndex);
    }
    else
    {
        // The entry it held, or with no id the empty slot it was.
        commands.SetNodeResource(reverted.nodeId, reverted.resourceType, reverted.originalId,
                                 reverted.slot.resourceIndex);
    }

    NoteChainEdit();
    Mark(kChain | kPage);
    ShowToast(Tr("common.reverted"),
              reverted.originalName.empty()
                  ? Tr("library.isEmptyAgain", {{"nodeLabel", reverted.nodeLabel}})
                  : Tr("library.isBackOn", {{"nodeLabel", reverted.nodeLabel}, {"name", reverted.originalName}}),
              false);
}

void Shell::EndAudition()
{
    const bool was = mAudition.has_value();
    mAudition.reset();
    mAuditionReveal = false;

    if (mAuditionBar)
    {
        RemoveLayer(std::exchange(mAuditionBar, nullptr));
        mSession.View().refresh();
    }

    if (was)
    {
        RefreshAuditionRows();
    }
}

bool Shell::IsAuditioned(const std::string& resourceId, const std::string& filePath) const
{
    if (!mAudition)
    {
        return false;
    }

    const auto& current = mAudition->current;
    return (!resourceId.empty() && resourceId == current.resourceId) ||
           (!filePath.empty() && current.kind == ResourceChainDrag::Kind::FolderFile && filePath == current.filePath);
}

void Shell::RefreshAuditionRows()
{
    if (mPage != Page::Tones)
    {
        return;
    }

    // Models & IRs draws its rows again (each reads whether it is the one being listened to);
    // the other lists are rebuilt with their page.
    if (ResolveTonesSection(mTonesSection) == TonesSection::ModelsIrs && mModelsIrs)
    {
        mModelsIrs->RedrawRows();
    }
    else
    {
        Mark(kPage);
    }
}

std::size_t Shell::ChainResourceStamp() const
{
    std::size_t stamp = 0;

    if (mState.activePreset)
    {
        for (const auto& node : mState.activePreset->graph.nodes)
        {
            for (const auto& ref : node.resources)
            {
                const auto one = std::hash<std::string>{}(node.id + "|" + ref.resourceType + ":" + ref.resourceId +
                                                          "|" + guitarfx::util::PathToUtf8(ref.filePath));
                stamp = stamp * 1000003u + one;
            }
        }
    }

    return stamp;
}

bool Shell::AuditionKey(const el::key_info& k)
{
    using el::key_code;

    if (!mAudition || (k.key != key_code::up && k.key != key_code::down && k.key != key_code::enter &&
                       k.key != key_code::kp_enter && k.key != key_code::escape))
    {
        return false;
    }

    auto* live = LiveAudition();

    if (live == nullptr)
    {
        return false;
    }

    if ((k.key == key_code::up || k.key == key_code::down) && !live->steps.item)
    {
        return false;
    }

    // A held key acts once.
    if (k.action == el::key_action::repeat)
    {
        return true;
    }

    if (k.key == key_code::up || k.key == key_code::down)
    {
        StepAudition(k.key == key_code::down ? 1 : -1);
    }
    else if (k.key == key_code::escape)
    {
        RevertAudition();
    }
    else
    {
        KeepAudition();
    }

    return true;
}

void Shell::ShowAuditionBar()
{
    if (mAuditionBar)
    {
        RemoveLayer(std::exchange(mAuditionBar, nullptr));
    }

    if (!mAudition)
    {
        return;
    }

    const auto& session = *mAudition;
    const auto& current = session.current;
    const auto& keys = session.steps.keys;
    const bool steps = static_cast<bool>(session.steps.item);
    const auto& key = current.kind == ResourceChainDrag::Kind::FolderFile ? current.filePath : current.resourceId;
    const auto at = std::find(keys.begin(), keys.end(), key);
    const bool placed = steps && at != keys.end();
    const auto index = placed ? static_cast<std::size_t>(at - keys.begin()) : 0;

    const std::string labelText = Tr("effects.auditioningOn", {{"nodeLabel", UpperAscii(session.nodeLabel)}});
    auto label = std::make_shared<Text>(mTheme, labelText, 10.0f, Weight::SemiBold);
    label->Colour(mTheme.Accent()).Tracking(0.06f);
    auto name = std::make_shared<Text>(mTheme, current.name, 13.0f, Weight::SemiBold);
    name->Colour(mTheme.Text());

    std::vector<Ptr> tail;
    float tailWidth = 0.0f;
    const auto add = [&tail, &tailWidth](float width, Ptr cell) {
        tail.push_back(HGap(10));
        tail.push_back(FixedWidth(width, Middle(std::move(cell))));
        tailWidth += 10.0f + width;
    };

    if (placed)
    {
        const std::string where = Tr("common.of", {{"count", index + 1}, {"total", keys.size()}});
        auto position = std::make_shared<Text>(mTheme, where, 11.0f);
        position->Colour(mTheme.TextSecondary()).Fixed(true);
        add(MeasureTextWidth(where, Font(Weight::Regular).size(11.0f)) + 2.0f, position);
    }

    if (steps)
    {
        const auto stepButton = [this](const char* glyph, const std::string& title, bool enabled, int direction) {
            auto button = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            button->Size(30, 30).Label(glyph, 16.0f).Disabled(!enabled);
            button->AccessName(title);
            button->Tooltip(title);
            button->onClick = [this, direction] { StepAudition(direction); };
            return button;
        };
        add(30, stepButton("\xE2\x80\xB9", Tr("library.previousInTheListUp"), placed && index > 0, -1));
        add(30, stepButton("\xE2\x80\xBA", Tr("library.nextInTheListDown"), placed && index + 1 < keys.size(), 1));
    }

    auto revert = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    revert->Size(68, 30).Label(Tr("common.revert"), 12.0f);
    revert->Tooltip(session.originalName.empty() ? std::string(Tr("library.emptyTheSlotAgainEsc"))
                                                 : Tr("library.putBackEsc", {{"name", session.originalName}}));
    revert->onClick = [this] { RevertAudition(); };
    add(68, revert);

    const bool unimported = current.kind == ResourceChainDrag::Kind::FolderFile && current.resourceId.empty();
    auto keep = std::make_shared<Button>(mTheme, Tr("common.keep"), [this] { KeepAudition(); }, Button::Style::Primary);
    keep->MinWidth(64).TextSize(12.0f);
    keep->Tooltip(unimported ? Tr("library.keepThisOneAndAdd") : Tr("library.keepThisOneEnter"));
    add(64, FixedHeight(30, keep));

    // As wide as it reads, up to the window's width less a margin (and 760 at most); the name is
    // cut short first.
    const float room = std::min(760.0f, ViewSize().x - 32.0f);
    const float fixed = 14.0f + 8.0f + 10.0f + tailWidth + 10.0f;
    const float labelWidth = MeasureTextWidth(labelText, Font(Weight::SemiBold).size(10.0f)) * 1.1f + 4.0f;
    const float nameWidth = MeasureTextWidth(current.name, Font(Weight::SemiBold).size(13.0f)) + 4.0f;
    const float textWidth = std::clamp(std::max(labelWidth, nameWidth), 60.0f, std::max(60.0f, room - fixed));

    std::vector<Ptr> cells{
        FixedWidth(8, Middle(std::make_shared<AuditionDot>(mTheme.Accent()))), HGap(10),
        FixedWidth(textWidth, Middle(Col({FixedHeight(13, label), VGap(2), FixedHeight(17, name)})))};
    cells.insert(cells.end(), tail.begin(), tail.end());

    auto bar = FixedWidth(fixed + textWidth,
                          Over(Pad(14, 8, 10, 8, FixedHeight(32, Row(cells))),
                               el::share(Surface(mTheme.Elevated(), mTheme.Accent().opacity(0.55f), 24.0f))));
    // At the foot of the window, centred, clear of the footer bar, looper strip, and OSK.
    const float bottomPad = 62.0f + (mLooperOpen ? LooperStripHeight() : 0.0f);
    mAuditionBar = AvoidKeyboard(
        el::share(el::align_bottom(el::align_center(el::margin({0.0f, 0.0f, 0.0f, bottomPad}, el::hold_any(bar))))));
    mSession.View().add(mAuditionBar, false);
    mSession.View().refresh();
}
} // namespace nanoq::ui
