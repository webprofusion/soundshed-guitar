// PickupMatchTab.cpp - the global chain's Pickup Match (the web UI's pickupMatchGlobal.ts, laid out
// as css/pickup-match-global.css): its tab in the input levelling flyout, and the indicator beside
// IN while it is on. It converts the player's pickup ahead of everything else, whatever preset
// plays. Behind the Pickup Match feature flag: with the flag off neither shows, and one left on is
// switched off.
//
// The tab is built from the pieces Pickup Match's effect page uses: the flyout rows (FlyoutParams,
// shared with the gate's flyout), the enum pickers, the conversion curve and the design blocks
// (EqPlot.cpp). Values live on the node; a change goes as pickup.<key>, which UiCommands writes
// into the client's copy as the engine does not echo it. My Guitars are Pickup Match's user effect
// presets: the one shown is the one whose every setting the node holds (uiclient/PickupMatch.h).
//
// The tab is rebuilt (the flyout reopened, at its new height) only when its layout changes: on or
// off, a pickup choice, a design type, a design's summary coming or going, the first guitar saved
// or the last deleted. Anything else moves the bound controls in place, so a knob being dragged
// is not pulled out from under the pointer.

#include "ui/dialogs/DialogChrome.h"
#include "ui/effects/EnumPicker.h"
#include "ui/effects/ResponsePlot.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/Shell.h"

#include "dsp/EffectGuids.h"
#include "uiclient/PickupMatch.h"

#include <algorithm>

namespace nanoq::ui
{
namespace pm = guitarfx::uiclient::pickup_match;
using guitarfx::uiclient::EffectParamInfo;

struct Shell::PickupMatchFlyout
{
    el::rect anchor;
    std::weak_ptr<el::element> layer; // its overlay, while a confirm is not over it
    std::string layout;               // what it was built for (LayoutKey)
    std::string draftName;            // the guitar name being typed, kept over a rebuild
    std::weak_ptr<el::port_base> scroll;
};

namespace
{
constexpr float kFlyoutWidth = 380.0f;    // .input-calibration-toolbar-menu.is-pickup-tab
constexpr std::size_t kNameMaxBytes = 60; // the name field's maxlength
constexpr float kCurveHeight = 110.0f;    // .pickup-match-tab .pickup-response-canvas

/// `text` cut to at most `bytes`, on a character's edge.
std::string Capped(std::string text, std::size_t bytes)
{
    if (text.size() <= bytes)
    {
        return text;
    }

    std::size_t end = bytes;

    while (end > 0 && (static_cast<unsigned char>(text[end]) & 0xC0) == 0x80)
    {
        --end;
    }

    return text.substr(0, end);
}

std::string Trimmed(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    return first == std::string::npos ? std::string()
                                      : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}

/// The indicator (.pickup-match-indicator): a 22 x 14 pill edged and tinted in the accent, 4 px
/// after IN, with the target pickup's picture. Hidden, it takes no room.
class PickupIndicator final : public Pressable
{
  public:
    struct Look
    {
        bool shown = false;
        std::string icon;
        std::string title;
        std::string accessName;

        bool operator==(const Look&) const = default;
    };

    PickupIndicator(const Theme& theme, Icons& icons) : mTheme(theme), mIcons(icons)
    {
        Enabled(false);
    }

    [[nodiscard]] bool Shown() const
    {
        return mLook.shown;
    }

    void Set(Look look)
    {
        mLook = std::move(look);
        Enabled(mLook.shown);
        AccessName(mLook.accessName);
        Tooltip(mLook.title);
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::Button;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float w = mLook.shown ? 26.0f : 0.0f, h = mLook.shown ? 14.0f : 0.0f;
        return {{w, h}, {w, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);

        if (!mLook.shown)
        {
            return;
        }

        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const float cy = b.top + b.height() * 0.5f;
        const el::rect pill{b.right - 22.0f, cy - 7.0f, b.right, cy + 7.0f};
        cnv.fill_style(mTheme.Accent().opacity(mHover ? 0.24f : 0.14f));
        cnv.fill_round_rect(pill, 7.0f);
        cnv.stroke_style(mTheme.Accent().opacity(0.7f));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(pill.inset(0.5f, 0.5f), 7.0f);
        DrawPickerIcon(cnv, mIcons, pill.inset(3.0f, 1.5f), mLook.icon, mTheme.Accent());
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    Look mLook;
};
} // namespace

Ptr Shell::BuildPickupMatchIndicator()
{
    auto indicator = std::make_shared<PickupIndicator>(mTheme, mIcons);
    indicator->onClick = [this, i = indicator.get()] { OpenInputLevelling(i->Bounds(), true); };
    mLive.Bind(
        indicator,
        [this] {
            PickupIndicator::Look look;
            look.shown = pm::IndicatorShown(mState);

            if (look.shown)
            {
                look.icon = pm::CurrentConversion(mState).icon;
                look.title = pm::IndicatorTitle(mState);
                look.accessName = pm::IndicatorAccessName(mState);
            }

            return look;
        },
        [this](PickupIndicator& i, const PickupIndicator::Look& look) {
            const bool moved = i.Shown() != look.shown;
            i.Set(look);

            // Shown or hidden, IN's row is laid out again: hidden, it takes no room.
            if (moved)
            {
                mSession.View().post([this, alive = mAlive] {
                    if (*alive)
                    {
                        mSession.View().layout();
                        mSession.View().refresh();
                    }
                });
            }
        });
    return indicator;
}

Ptr Shell::BuildInputLevellingTabs(el::rect anchor, bool pickupTab)
{
    // The params panel's tab strip (.node-param-tabs): 18 px apart, over a rule.
    if (!pm::TabShown(mState))
    {
        return nullptr;
    }

    auto tab = [this, anchor, pickupTab](const char* label, bool pickup) {
        auto t = std::make_shared<UnderlineTab>(mTheme, label, pickup == pickupTab);
        t->onClick = [this, anchor, pickup, pickupTab] {
            if (pickup != pickupTab)
            {
                mSession.View().post([this, anchor, pickup, alive = mAlive] {
                    if (*alive)
                    {
                        OpenInputLevelling(anchor, pickup);
                    }
                });
            }
        };
        return t;
    };
    auto row = Row({tab("Levelling", false), HGap(18), tab("Pickup Match", true), Stretch()});
    return Over(row, Col({Stretch(), FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>()))}));
}

namespace
{
/// The flyout's layout key: the node's (LayoutKey), whether any guitar is saved, and which sides'
/// design summaries are known.
std::string FlyoutLayout(const guitarfx::uiclient::ClientState& state, const std::map<std::string, std::string>& text)
{
    std::string key = pm::LayoutKey(state) + (pm::SavedGuitars(state).empty() ? "|0" : "|1");

    for (const char* side : {"source", "target"})
    {
        const auto it = text.find(side);
        key += it != text.end() && !it->second.empty() ? "S" : "-";
    }

    return key;
}
} // namespace

void Shell::OpenPickupMatchFlyout(el::rect anchor)
{
    // What a rebuild keeps: the scroll, and the name being typed.
    auto flyout = std::make_shared<PickupMatchFlyout>();
    flyout->anchor = anchor;

    if (mPickupFlyout)
    {
        flyout->scroll = mPickupFlyout->scroll;
        flyout->draftName = mPickupFlyout->draftName;
    }

    // Whatever overlay is up goes first, so its close cannot take this one's curve with it.
    CloseOverlay();
    auto& commands = mSession.Commands();
    const auto view = ViewSize();
    const float width = std::min(kFlyoutWidth, view.x - 16.0f);
    const float inner = width - 24.0f - 8.0f; // its padding, and room for the scroll bar
    const auto* node = pm::GlobalNode(mState);
    const auto& defs = pm::Params(mState);
    const bool on = pm::IsOn(mState);

    const auto heading = [this](const std::string& text, float size, el::color ink) {
        auto t = std::make_shared<Text>(mTheme, Upper(text), size, Weight::SemiBold);
        t->Colour(ink).Tracking(0.08f);
        return t;
    };
    const auto hint = [this, inner](const std::string& text, float& height) {
        auto p = std::make_shared<Paragraph>(mTheme, text, inner, 10.0f);
        p->Colour(mTheme.TextSecondary());
        height = p->Height();
        return FixedHeight(height, Row({el::share(el::hold_any(p)), Stretch()}));
    };

    std::vector<Ptr> column;
    float height = 0.0f;
    const auto add = [&column, &height](Ptr part, float h, float gapBefore) {
        if (!column.empty() && gapBefore > 0.0f)
        {
            column.push_back(VGap(gapBefore));
            height += gapBefore;
        }

        column.push_back(FixedHeight(h, std::move(part)));
        height += h;
    };

    if (auto tabs = BuildInputLevellingTabs(anchor, true))
    {
        add(tabs, 26.0f, 0.0f);
        column.push_back(VGap(4));
        height += 4.0f;
    }

    if (node == nullptr || defs.empty())
    {
        float h = 0.0f;
        add(hint("Pickup Match is not available yet.", h), h, 4.0f);
    }
    else
    {
        // ── The header (.flyout-settings-header): the title and its on/off, ruled off ──
        auto enabled = std::make_shared<ToggleSwitch>(mTheme, on);
        enabled->AccessName("Pickup Match on or off");
        enabled->Tooltip("Pickup Match on or off");
        enabled->onClick = [this, &commands] { commands.SetGlobalChainToggle("pickup.enabled", !pm::IsOn(mState)); };
        mLive.Bind(enabled, [this] { return pm::IsOn(mState); }, &ToggleSwitch::Set);
        auto title =
            heading("Pickup Match", 11.0f, mTheme.DarkOr(el::rgba(220, 227, 243, 200), mTheme.TextSecondary()));
        title->AccessHeading(2);
        auto header = Col({FixedHeight(26, Row({Middle(title), Stretch(), Middle(enabled)})), VGap(6),
                           FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>()))});
        add(header, 33.0f, 0.0f);

        // ── The rest, dimmed while it is off: it can still be set up before it is switched on ──
        std::vector<Ptr> body;
        float bodyHeight = 0.0f;
        const auto put = [&body, &bodyHeight](Ptr part, float h) {
            if (!body.empty())
            {
                body.push_back(VGap(8));
                bodyHeight += 8.0f;
            }

            body.push_back(FixedHeight(h, std::move(part)));
            bodyHeight += h;
        };

        float h = 0.0f;
        auto intro = hint("Converts your pickup first, before every preset: set Your Pickup to the guitar you play and "
                          "Sound Like to the pickup you want to hear.",
                          h);
        put(intro, h);

        // ── My Guitars ──
        std::vector<Ptr> guitars{FixedHeight(14, heading("My Guitars", 10.0f, mTheme.TextMuted())), VGap(4)};
        float guitarsHeight = 18.0f;
        const std::string effectType = node->type;

        if (pm::SavedGuitars(mState).empty())
        {
            float hintHeight = 0.0f;
            guitars.push_back(hint("Set Your Pickup for the guitar you are playing, then save it under the guitar's "
                                   "name to switch back to it in one click.",
                                   hintHeight));
            guitarsHeight += hintHeight;
        }
        else
        {
            // A drop-down of the saved guitars showing the current one, and a delete for it.
            auto field = std::make_shared<PickerField>(mTheme, mIcons);
            field->AccessName("Load a saved guitar");
            mLive.Bind(
                field,
                [this] {
                    const auto* current = pm::CurrentGuitar(mState);
                    return current != nullptr
                               ? std::make_pair(current->name, pm::SavedConversion(mState, *current).text)
                               : std::make_pair(std::string("Unsaved settings"), std::string());
                },
                [](PickerField& f, const std::pair<std::string, std::string>& shown) {
                    f.Set(shown.first);
                    f.Tooltip(shown.second);
                });
            field->onClick = [this, &commands, weak = std::weak_ptr<PickerField>(field)] {
                const auto f = weak.lock();

                if (!f)
                {
                    return;
                }

                const auto* current = pm::CurrentGuitar(mState);
                std::vector<MenuItem> items;

                for (const auto* guitar : pm::SavedGuitars(mState))
                {
                    items.push_back({guitar->name, current != nullptr && current->id == guitar->id, false,
                                     [this, &commands, id = guitar->id] {
                                         // Only the settings that differ, each as a knob turn would be.
                                         for (const auto* g : pm::SavedGuitars(mState))
                                         {
                                             if (g->id == id)
                                             {
                                                 for (const auto& [key, value] : pm::GuitarChanges(mState, *g))
                                                 {
                                                     commands.SetGlobalChainParam("pickup." + key, value);
                                                 }
                                             }
                                         }
                                     }});
                }

                OpenDropdown(f->Bounds(), std::move(items), std::max(180.0f, f->Bounds().width()));
            };

            auto remove = std::make_shared<IconButton>(mTheme, mIcons, "ui-trash");
            remove->Size(30, 32).IconSize(14).Ink(mTheme.TextMuted());
            mLive.Bind(
                remove, [this] { return pm::DeleteGuitarLabel(pm::CurrentGuitar(mState)); },
                [this](IconButton& b, const std::string& label) {
                    b.Enabled(pm::CurrentGuitar(mState) != nullptr);
                    b.AccessName(label);
                    b.Tooltip(label);
                });
            remove->onClick = [this, &commands, anchor, effectType] {
                const auto* current = pm::CurrentGuitar(mState);

                if (current == nullptr)
                {
                    return;
                }

                OpenConfirm("Delete guitar", "Delete the saved settings for \"" + current->name + "\"?", "OK",
                            [this, &commands, anchor, effectType, id = current->id, name = current->name] {
                                commands.DeleteEffectPreset(effectType, id);
                                ShowToast("Guitar deleted", name, false);
                                // The confirm took the flyout with it; it comes back as it was.
                                mSession.View().post([this, anchor, alive = mAlive] {
                                    if (*alive)
                                    {
                                        OpenInputLevelling(anchor, true);
                                    }
                                });
                            });
            };
            guitars.push_back(FixedHeight(32, Row({field, HGap(4), FixedWidth(30, remove)})));
            guitarsHeight += 32.0f;
        }

        // The name and Save (Enter saves too).
        auto [nameElement, nameBox] = el::input_box("Guitar name, e.g. My Strat", Font(Weight::Regular), 1.0f);
        std::shared_ptr<el::basic_input_box> name = nameBox;
        name->set_text(flyout->draftName);
        const auto save = [this, &commands, anchor, effectType, weakFlyout = std::weak_ptr<PickupMatchFlyout>(flyout),
                           weakName = std::weak_ptr<el::basic_input_box>(name)] {
            const auto box = weakName.lock();
            const auto entered = box ? Trimmed(box->get_utf8()) : std::string();

            if (entered.empty())
            {
                ShowToast("Name required", "Enter the name of the guitar these settings are for.", false);
                return;
            }

            auto store = [this, &commands, effectType, entered, weakFlyout, weakName] {
                commands.SaveEffectPreset(effectType, entered, pm::SaveParameters(mState));

                if (const auto f = weakFlyout.lock())
                {
                    f->draftName.clear();
                }

                if (const auto b = weakName.lock())
                {
                    b->set_text("");
                }

                ShowToast("Guitar saved", entered, false);
            };

            if (!pm::GuitarNameTaken(mState, entered))
            {
                store();
                return;
            }

            OpenConfirm("Overwrite guitar", "Replace the saved settings for \"" + entered + "\"?", "OK",
                        [this, anchor, store] {
                            store();
                            mPickupFlyout.reset(); // the name is saved: the field starts empty
                            mSession.View().post([this, anchor, alive = mAlive] {
                                if (*alive)
                                {
                                    OpenInputLevelling(anchor, true);
                                }
                            });
                        });
        };
        name->on_text = [weakFlyout = std::weak_ptr<PickupMatchFlyout>(flyout),
                         weakName = std::weak_ptr<el::basic_input_box>(name)](std::string_view text) {
            auto kept = std::string(text);

            if (kept.size() > kNameMaxBytes)
            {
                kept = Capped(kept, kNameMaxBytes);

                if (const auto box = weakName.lock())
                {
                    box->set_text(kept);
                }
            }

            if (const auto f = weakFlyout.lock())
            {
                f->draftName = kept;
            }
        };
        name->on_enter = [save](std::string_view) {
            save();
            return true;
        };
        name->on_escape = [this] { CloseOverlay(); };
        auto nameField = Over(
            PadXY(8, 0,
                  Middle(Labelled("Name of the guitar to save these settings for", el::share(std::move(nameElement))))),
            el::share(Surface(mTheme.Input(), mTheme.BorderStrong(), 6.0f)));
        auto saveButton = std::make_shared<Button>(mTheme, "Save", save, Button::Style::Plain);
        saveButton->MinWidth(56);
        guitars.push_back(VGap(4));
        guitars.push_back(FixedHeight(32, Row({nameField, HGap(6), saveButton})));
        guitarsHeight += 4.0f + 32.0f;
        put(Col(guitars), guitarsHeight);

        // ── The conversion curve, over no spectrum (the web UI's hosted curve draws without one) ──
        EqPlotSource source;
        source.effectType = guitarfx::EffectGuids::kPickupMatch;
        source.address = {"global", pm::kGlobalNodeId, {}};
        source.read = [this]() -> std::map<std::string, double> {
            const auto* n = pm::GlobalNode(mState);
            return n != nullptr ? n->params : std::map<std::string, double>{};
        };
        source.write = [&commands](const std::string& key, double value, bool) {
            commands.SetGlobalChainParam("pickup." + key, value);
        };
        auto plot = MakeEqPlot(std::move(source), true);

        if (mOverlayPlot)
        {
            mOverlayPlot->plot->Card("Pickup Conversion", "\xC2\xB1"
                                                          "24 dB");
        }

        put(plot, ResponsePlot::CardHeight(mTheme, kCurveHeight));

        // ── The rows: the main ones, a custom side's design, then Advanced ──
        FlyoutBinding binding;
        binding.value = [this](const EffectParamInfo& info) { return pm::ParamValue(pm::GlobalNode(mState), info); };
        binding.apply = [&commands](const std::string& key, double value, bool) {
            commands.SetGlobalChainParam("pickup." + key, value);
        };
        std::vector<EffectParamInfo> main, advanced;

        for (const auto& info : defs)
        {
            if (!IsPickupDesignParam(info.key))
            {
                (info.advanced ? advanced : main).push_back(info);
            }
        }

        if (!main.empty())
        {
            put(BuildFlyoutParamRows(main, binding), FlyoutParamRowsHeight(main));
        }

        float designHeight = 0.0f;
        const auto makeRows = [this, binding](const std::vector<EffectParamInfo>& params, float& rowsHeight) {
            rowsHeight = FlyoutParamRowsHeight(params);
            return BuildFlyoutParamRows(params, binding);
        };

        if (auto designs = BuildPickupDesignBlocks(*node, inner, ParamCellMaker{}, designHeight, makeRows, true))
        {
            put(designs, designHeight);
        }

        if (!advanced.empty())
        {
            put(Middle(heading("Advanced", 10.0f, mTheme.TextMuted())), 16.0f);
            body.push_back(VGap(4));
            bodyHeight += 4.0f;
            body.push_back(FixedHeight(FlyoutParamRowsHeight(advanced), BuildFlyoutParamRows(advanced, binding)));
            bodyHeight += FlyoutParamRowsHeight(advanced);
        }

        auto alpha = std::make_shared<float>(on ? 1.0f : 0.6f);
        add(std::make_shared<FadeLayer>(alpha, Col(body)), bodyHeight, 8.0f);
    }

    column.push_back(std::make_shared<el::element>());
    const float maxHeight = std::min(view.y * 0.78f, 720.0f);
    const float panelHeight = std::min(height + 20.0f, maxHeight);
    ShowPopover(Pad(12, 10, 12, 10, KeptVScroll(Pad(0, 0, 8, 0, Col(column)), flyout->scroll)), anchor, width,
                panelHeight);

    flyout->layer = mOverlay;
    flyout->layout = FlyoutLayout(mState, mOverlayPickupDesign.text);
    mPickupFlyout = flyout;
    mOnOverlayClosed = [this, flyout] {
        mOverlayPlot.reset();

        if (mPickupFlyout == flyout)
        {
            mPickupFlyout.reset();
        }
    };
}

void Shell::SyncPickupMatch()
{
    // With the flag off, a Pickup Match left on goes off (UiCommands mirrors it, so once).
    if (pm::ShouldSwitchOff(mState))
    {
        mSession.Commands().SetGlobalChainToggle("pickup.enabled", false);
    }

    if (!mPickupFlyout)
    {
        return;
    }

    // On the next turn, never under the click or the knob turn that changed it.
    mSession.View().post([this, alive = mAlive] {
        const auto flyout = mPickupFlyout;

        // Not while a confirm is over it: it catches up when it is shown again.
        if (!*alive || !flyout || mOverlay == nullptr || mOverlay != flyout->layer.lock())
        {
            return;
        }

        if (!pm::TabShown(mState) || FlyoutLayout(mState, mOverlayPickupDesign.text) != flyout->layout)
        {
            OpenInputLevelling(flyout->anchor, pm::TabShown(mState));
            return;
        }

        if (mOverlayPlot)
        {
            SyncEqPlot(*mOverlayPlot);
        }
    });
}
} // namespace nanoq::ui
