// The layout editor's panel (LayoutEditor.h): adding elements, the list of them bottom to top,
// and the selected one's properties (the canvas's when nothing is), as the web designer's
// layoutDesigner/elementProperties.ts and canvasProperties.ts. A field changes the layout as it is
// typed in, each field's typing one undo step; the panel is built again only when the selection
// or the layout's shape changes, so a field keeps its focus while it is used.

#include "ui/effects/LayoutEditor.h"

#include "ui/shell/Shell.h"

#include "uiclient/EffectLayouts.h"
#include "uiclient/ExposedResources.h"

#include <cstdlib>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;
using json = nlohmann::json;

namespace
{
constexpr float kRow = 30.0f;
constexpr float kLabelWidth = 96.0f;

std::optional<double> ParseNumber(std::string_view text)
{
    const std::string s(text);
    char* end = nullptr;
    const double v = std::strtod(s.c_str(), &end);
    return end != s.c_str() && std::isfinite(v) ? std::optional<double>(v) : std::nullopt;
}

std::string NumberText(double v)
{
    char text[32];
    std::snprintf(text, sizeof(text), "%g", std::round(v * 100.0) / 100.0);
    return text;
}

std::string StringAt(const json& object, const char* key, const std::string& fallback = {})
{
    return object.is_object() && object.contains(key) && object[key].is_string() ? object[key].get<std::string>()
                                                                                 : fallback;
}

double NumberAt(const json& object, const char* key, double fallback)
{
    return object.is_object() && object.contains(key) && object[key].is_number() ? object[key].get<double>() : fallback;
}

/// The style object of a control or rectangle, made if it has none.
json& StyleOf(json& element)
{
    auto& style = element["style"];

    if (!style.is_object())
    {
        style = json::object();
    }

    return style;
}

/// A colour field's swatch: the colour it holds (a cross for none), opening the swatches.
class ColourSwatch final : public Pressable
{
  public:
    ColourSwatch(const Theme& theme, std::optional<el::color> colour) : mTheme(theme), mColour(colour)
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{26.0f, 26.0f}, {26.0f, 26.0f}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(2.0f, 2.0f);

        if (mColour)
        {
            cnv.fill_style(*mColour);
            cnv.fill_round_rect(b, 4.0f);
        }
        else
        {
            cnv.stroke_style(mTheme.TextMuted());
            cnv.line_width(1.0f);
            cnv.begin_path();
            cnv.move_to({b.left + 4.0f, b.bottom - 4.0f});
            cnv.line_to({b.right - 4.0f, b.top + 4.0f});
            cnv.stroke();
        }

        cnv.stroke_style(mHover ? mTheme.Accent() : mTheme.BorderStrong());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, 4.0f);
    }

  private:
    const Theme& mTheme;
    std::optional<el::color> mColour;
};

/// Colours offered beside a colour field: the web designer's swatches.
constexpr const char* kSwatches[] = {"#ffffff", "#d8d8d8", "#8a8a8a", "#3a3a3a", "#000000", "#1a1a2e", "#2b3a55",
                                     "#c0392b", "#e67e22", "#f1c40f", "#27ae60", "#16a085", "#2980b9", "#8e44ad"};
} // namespace

void Shell::AddLayoutControls(bool all, const std::string& key)
{
    const auto st = mLayoutEditor;
    const auto* type = st ? mState.FindEffectType(st->effectType) : nullptr;

    if (!st || type == nullptr)
    {
        return;
    }

    std::vector<layout_edit::Box> taken;

    for (const auto& item : st->items)
    {
        taken.push_back(item.box);
    }

    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;
    const auto slots = layout_edit::ResourceCandidates(type, node != nullptr ? NodeExposedResources(mState, *node)
                                                                             : std::vector<ExposedResourceInfo>{});
    Ref last;

    EditLayoutDraft(
        {},
        [&](json& d) {
            const auto used = layout_edit::UsedControlKeys(d);
            const auto unused = [&used](const std::string& k) {
                return std::find(used.begin(), used.end(), k) == used.end();
            };
            bool added = false;

            for (const auto& slot : slots)
            {
                if ((all || slot.controlKey == key) && unused(slot.controlKey))
                {
                    const auto at = layout_edit::FreeSpot(d, 180.0, 26.0, taken);
                    last = layout_edit::AddResourceControl(d, slot, at);
                    taken.push_back({at.x, at.y, 180.0, 26.0});
                    added = true;
                }
            }

            for (const auto& param : type->parameters)
            {
                if ((all || param.key == key) && unused(param.key))
                {
                    // About a knob's size with its label and value; a switch is no bigger.
                    const auto at = layout_edit::FreeSpot(d, 80.0, 72.0, taken);
                    last = layout_edit::AddParamControl(d, param, at);
                    taken.push_back({at.x, at.y, 80.0, 72.0});
                    added = true;
                }
            }

            return added;
        },
        true);

    if (!last.Empty())
    {
        SelectLayoutElement(all ? Ref{} : last);
    }
}

void Shell::OpenLayoutAddMenu(el::rect anchor)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    const auto* type = mState.FindEffectType(st->effectType);
    const auto used = layout_edit::UsedControlKeys(st->draft);
    const auto unused = [&used](const std::string& k) { return std::find(used.begin(), used.end(), k) == used.end(); };
    std::vector<MenuItem> items;
    const auto heading = [&items](std::string label) {
        MenuItem item;
        item.label = std::move(label);
        item.heading = true;
        items.push_back(std::move(item));
    };
    const auto add = [&items](std::string label, std::function<void()> run, std::string detail = {}, bool off = false) {
        MenuItem item;
        item.label = std::move(label);
        item.onChoose = std::move(run);
        item.detail = std::move(detail);
        item.disabled = off;
        items.push_back(std::move(item));
    };

    if (!st->parsed.useDefaultControls && type != nullptr)
    {
        const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;
        const auto slots = layout_edit::ResourceCandidates(type, node != nullptr ? NodeExposedResources(mState, *node)
                                                                                 : std::vector<ExposedResourceInfo>{});
        int remaining = 0;
        heading("Controls");

        for (const auto& slot : slots)
        {
            if (unused(slot.controlKey))
            {
                ++remaining;
                add(slot.displayName, [this, key = slot.controlKey] { AddLayoutControls(false, key); }, "Slot");
            }
        }

        for (const auto& param : type->parameters)
        {
            if (unused(param.key))
            {
                ++remaining;
                add(
                    param.name.empty() ? param.key : param.name,
                    [this, key = param.key] { AddLayoutControls(false, key); },
                    param.unit == "toggle" ? "Switch" : (param.advanced ? "Advanced" : "Knob"));
            }
        }

        if (remaining == 0)
        {
            add("Every control is placed", {}, {}, true);
        }
        else if (remaining > 1)
        {
            add("All remaining controls (" + std::to_string(remaining) + ")", [this] { AddLayoutControls(true); });
        }
    }

    heading("Decoration");
    add("Text", [this] {
        const auto st = mLayoutEditor;

        if (!st)
        {
            return;
        }

        std::vector<layout_edit::Box> taken;

        for (const auto& item : st->items)
        {
            taken.push_back(item.box);
        }

        Ref added;
        EditLayoutDraft(
            {},
            [&](json& d) {
                added = layout_edit::AddLabel(d, layout_edit::FreeSpot(d, 80.0, 20.0, taken));
                return true;
            },
            true);
        SelectLayoutElement(added);
    });
    add(
        "Rectangle",
        [this] {
            const auto st = mLayoutEditor;

            if (!st || !mLayoutCanvas)
            {
                return;
            }

            const auto centre = mLayoutCanvas->ViewCentre();
            Ref added;
            EditLayoutDraft(
                {},
                [&](json& d) {
                    added = layout_edit::AddOverlay(d, {centre.x - 80.0, centre.y - 50.0});
                    return true;
                },
                true);
            SelectLayoutElement(added);
        },
        "Panel, light or footswitch");

    const auto free = layout_edit::NextFreeBackgroundLayer(st->draft);
    add(
        "Colour background",
        [this] {
            Ref added;
            EditLayoutDraft(
                {},
                [&](json& d) {
                    added = layout_edit::AddColourBackground(d);
                    return !added.Empty();
                },
                true);
            SelectLayoutElement(added);
        },
        free ? std::string() : "Both layers used", !free);
    add(
        "Gradient background",
        [this] {
            Ref added;
            EditLayoutDraft(
                {},
                [&](json& d) {
                    added = layout_edit::AddColourBackground(d);

                    if (auto* bg = layout_edit::Find(d, added))
                    {
                        (*bg)["type"] = "gradient";
                        (*bg)["value"] = "linear-gradient(180deg, #2a2a3a 0%, #1a1a2e 100%)";
                    }

                    return !added.Empty();
                },
                true);
            SelectLayoutElement(added);
        },
        free ? std::string() : "Both layers used", !free);
    add(
        "Image background\xE2\x80\xA6",
        [this, layer = free.value_or(0)] {
            OpenLayoutImagePicker(
                "Choose background image", "background", {},
                [this, layer](const std::string& imageId) {
                    if (imageId.empty())
                    {
                        return;
                    }

                    EditLayoutDraft(
                        {}, [&](json& d) { return !layout_edit::SetImageBackground(d, layer, imageId).Empty(); }, true);
                    SelectLayoutElement(Ref::Background(layer));
                },
                false);
        },
        free ? std::string() : "Both layers used", !free);

    OpenDropdown(anchor, std::move(items), 230.0f);
}

Ptr Shell::BuildLayoutEditorPanel()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    const auto* type = mState.FindEffectType(st->effectType);
    const auto& d = st->draft;
    const auto sel = st->selected;
    const std::string fieldKey = sel.id + "#" + std::to_string(sel.layer) + ":";
    const float inner = std::max(120.0f, st->panelWidth - 24.0f);

    std::vector<Ptr> rows;
    const auto heading = [&](const std::string& text, float top = 12.0f) {
        auto t = std::make_shared<Text>(mTheme, Upper(text), 9.5f, Weight::SemiBold);
        t->Colour(mTheme.ModalTextSecondary()).Tracking(0.1f).AccessHeading(3);
        rows.push_back(VGap(top));
        rows.push_back(FixedHeight(16, Middle(t)));
        rows.push_back(VGap(4));
    };
    const auto note = [&](const std::string& text) {
        auto p = std::make_shared<Paragraph>(mTheme, text, inner, 10.5f);
        p->Colour(mTheme.ModalTextMuted());
        rows.push_back(FixedHeight(std::max(p->Height(), 16.0f), p));
    };
    const auto line = [&](const std::string& label, Ptr control) {
        auto l = std::make_shared<Text>(mTheme, label, 11.0f);
        l->Colour(mTheme.ModalTextSecondary());
        rows.push_back(FixedHeight(kRow, Row({FixedWidth(kLabelWidth, Middle(l)), Stretch(Middle(control))})));
        rows.push_back(VGap(4));
    };
    const auto boxed = [this](Ptr field) {
        return FixedHeight(26,
                           Over(PadXY(8, 0, Middle(field)), el::share(Surface(mTheme.Input(), mTheme.Border(), 5.0f))));
    };

    // A text field; `apply` gets what it reads as typed, each field one undo step.
    const auto text = [&](const std::string& label, const std::string& value, const std::string& key,
                          std::function<bool(json&, const std::string&)> apply, const std::string& hint = {}) {
        auto [element, box] = el::input_box(hint, Font(Weight::Regular).size(12.0f), 1.0f);
        box->set_text(value);
        box->on_text = [this, key, apply](std::string_view typed) {
            EditLayoutDraft(key, [&](json& draft) { return apply(draft, std::string(typed)); });
        };
        box->on_enter = [this](std::string_view) {
            if (mLayoutEditor)
            {
                mLayoutEditor->panelDirty = true;
            }

            return true;
        };
        line(label, boxed(Labelled(label, el::share(std::move(element)))));
    };
    const auto number = [&](const std::string& label, std::optional<double> value, const std::string& key,
                            std::function<bool(json&, std::optional<double>)> apply, const std::string& hint = {}) {
        text(
            label, value ? NumberText(*value) : std::string(), key,
            [apply](json& draft, const std::string& typed) {
                const auto v = ParseNumber(typed);

                // Empty is "the default" where the field has one; anything else unreadable waits.
                if (!v && typed.find_first_not_of(" ") != std::string::npos)
                {
                    return false;
                }

                return apply(draft, v);
            },
            hint);
    };
    const auto choice = [&](const std::string& label, const std::vector<std::pair<std::string, std::string>>& options,
                            const std::string& current, std::function<bool(json&, const std::string&)> apply) {
        std::string shown = current;

        for (const auto& [value, name] : options)
        {
            if (value == current)
            {
                shown = name;
            }
        }

        auto field = std::make_shared<SelectField>(mTheme, mIcons, shown, false, false);
        field->AccessName(label);
        field->onClick = [this, options, current, apply, weak = std::weak_ptr<SelectField>(field)] {
            const auto self = weak.lock();

            if (!self)
            {
                return;
            }

            std::vector<MenuItem> items;

            for (const auto& [value, name] : options)
            {
                MenuItem item;
                item.label = name;
                item.selected = value == current;
                item.onChoose = [this, apply, value] {
                    EditLayoutDraft({}, [&](json& draft) { return apply(draft, value); }, true);
                };
                items.push_back(std::move(item));
            }

            OpenDropdown(self->Bounds(), std::move(items), std::max(180.0f, self->Bounds().width()));
        };
        line(label, FixedHeight(26, field));
    };
    const auto toggle = [&](const std::string& label, bool on, std::function<bool(json&, bool)> apply) {
        auto sw = std::make_shared<MiniSwitch>(mTheme, on);
        sw->AccessName(label);
        sw->onClick = [this, on, apply] { EditLayoutDraft({}, [&](json& draft) { return apply(draft, !on); }, true); };
        line(label, Row({Middle(sw), Stretch()}));
    };
    const auto colour = [&](const std::string& label, const std::string& value, const std::string& key,
                            std::function<bool(json&, const std::string&)> apply) {
        auto [element, box] = el::input_box("#rrggbb", Font(Weight::Regular).size(12.0f), 1.0f);
        box->set_text(value);
        box->on_text = [this, key, apply](std::string_view typed) {
            EditLayoutDraft(key, [&](json& draft) { return apply(draft, std::string(typed)); });
        };
        box->on_enter = [this](std::string_view) {
            if (mLayoutEditor)
            {
                mLayoutEditor->panelDirty = true;
            }

            return true;
        };
        const auto parsed = ParseLayoutColour(value);
        const auto ink =
            parsed
                ? std::optional<el::color>(el::rgba(parsed->r, parsed->g, parsed->b,
                                                    static_cast<std::uint8_t>(std::clamp(parsed->a, 0.0, 1.0) * 255.0)))
                : std::nullopt;
        auto swatch = std::make_shared<ColourSwatch>(mTheme, ink);
        swatch->AccessName(label + ": swatches");
        swatch->Tooltip("Pick a colour");
        swatch->onClick = [this, apply, weak = std::weak_ptr<ColourSwatch>(swatch)] {
            const auto self = weak.lock();

            if (!self)
            {
                return;
            }

            std::vector<MenuItem> items;

            for (const char* hex : kSwatches)
            {
                MenuItem item;
                item.label = hex;
                item.icon = "ui-swatch";
                const auto c = ParseLayoutColour(hex);
                item.tint = c ? (0xff000000u | static_cast<std::uint32_t>(c->r) << 16 |
                                 static_cast<std::uint32_t>(c->g) << 8 | static_cast<std::uint32_t>(c->b))
                              : 0u;
                item.onChoose = [this, apply, value = std::string(hex)] {
                    EditLayoutDraft({}, [&](json& draft) { return apply(draft, value); }, true);
                };
                items.push_back(std::move(item));
            }

            OpenDropdown(self->Bounds(), std::move(items), 150.0f);
        };
        line(label, Row({FixedWidth(26, FixedHeight(26, Middle(swatch))), HGap(6),
                         Stretch(boxed(Labelled(label, el::share(std::move(element)))))}));
    };
    const auto action = [&](const std::string& label, std::function<void()> run, bool danger = false) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        b->Size(inner, 28).Label(label, 11.5f);

        if (danger)
        {
            b->Ink(mTheme.Error());
        }

        b->onClick = std::move(run);
        rows.push_back(FixedHeight(28, b));
        rows.push_back(VGap(6));
    };
    const auto alignBar = [&]() {
        heading("Align to canvas");
        const std::pair<const char*, std::pair<const char*, layout_edit::AlignEdge>> buttons[] = {
            {"L", {"Align left", layout_edit::AlignEdge::Left}},
            {"C", {"Align centre horizontally", layout_edit::AlignEdge::Center}},
            {"R", {"Align right", layout_edit::AlignEdge::Right}},
            {"T", {"Align top", layout_edit::AlignEdge::Top}},
            {"M", {"Align middle vertically", layout_edit::AlignEdge::Middle}},
            {"B", {"Align bottom", layout_edit::AlignEdge::Bottom}},
        };
        std::vector<Ptr> cols;
        const float btnW = std::max(32.0f, (inner - 20.0f) / 6.0f);

        for (std::size_t i = 0; i < 6; ++i)
        {
            auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            b->Size(btnW, 26.0f).Label(buttons[i].first, 11.0f);
            b->AccessName(buttons[i].second.first);
            b->Tooltip(buttons[i].second.first);
            b->onClick = [this, edge = buttons[i].second.second] { AlignLayoutElement(edge); };

            if (i > 0)
            {
                cols.push_back(HGap(4));
            }

            cols.push_back(Stretch(Middle(b)));
        }

        rows.push_back(FixedHeight(28.0f, Row(std::move(cols))));
        rows.push_back(VGap(4));
    };

    // ── Add ──
    auto addButton = std::make_shared<IconButton>(mTheme, mIcons, "ui-plus", IconButton::Look::Primary);
    addButton->Size(inner, 30).IconSize(13).Label("Add", 12.0f).Caret(true);
    addButton->AccessName("Add to the layout");
    addButton->onClick = [this, weak = std::weak_ptr<IconButton>(addButton)] {
        if (const auto self = weak.lock())
        {
            OpenLayoutAddMenu(self->Bounds());
        }
    };
    rows.push_back(VGap(12));
    rows.push_back(FixedHeight(30, addButton));

    // ── Layers, bottom first as they stack; the canvas itself first of all ──
    heading("Layers");
    std::vector<Ptr> layerRows;
    auto canvasRow =
        std::make_shared<ListRow>(mTheme, "Canvas", "", sel.Empty(), false, [this] { SelectLayoutElement({}); });
    layerRows.push_back(FixedHeight(26, canvasRow));

    for (const auto& ref : layout_edit::Elements(d))
    {
        const auto name = layout_edit::NameOf(d, ref, type);
        auto row = std::make_shared<ListRow>(mTheme, name.name.empty() ? "(no text)" : name.name, name.kind, ref == sel,
                                             false, [this, ref] { SelectLayoutElement(ref); });
        layerRows.push_back(FixedHeight(26, row));
    }

    const float listHeight = std::min(26.0f * static_cast<float>(layerRows.size()), 26.0f * 7.5f);
    rows.push_back(FixedHeight(listHeight, VScroll(Col(layerRows))));

    // ── Properties ──
    auto* element = layout_edit::Find(const_cast<json&>(d), sel);

    if (sel.Empty() || element == nullptr)
    {
        heading("Canvas", 16);
        text(
            "Name", StringAt(d, "name"), "name",
            [](json& draft, const std::string& v) {
                draft["name"] = v;
                return true;
            },
            st->effectName);
        const auto& dims = d.contains("dimensions") ? d["dimensions"] : json::object();
        number("Width", NumberAt(dims, "width", 400), "width", [](json& draft, std::optional<double> v) {
            if (!v)
            {
                return false;
            }

            draft["dimensions"]["width"] = std::round(std::clamp(*v, layout_edit::kMinWidth, layout_edit::kMaxWidth));
            return true;
        });
        number("Height", NumberAt(dims, "height", 280), "height", [](json& draft, std::optional<double> v) {
            if (!v)
            {
                return false;
            }

            draft["dimensions"]["height"] =
                std::round(std::clamp(*v, layout_edit::kMinHeight, layout_edit::kMaxHeight));
            return true;
        });
        number("Grid", layout_edit::GridSize(d), "grid", [](json& draft, std::optional<double> v) {
            if (!v || *v < 1.0 || *v > 64.0)
            {
                return false;
            }

            draft["gridSize"] = static_cast<int>(std::round(*v));
            return true;
        });
        choice("Controls", {{"custom", "Placed on the layout"}, {"backdrop", "Standard, on a backdrop"}},
               d.value("useDefaultControls", false) ? "backdrop" : "custom", [](json& draft, const std::string& v) {
                   draft["useDefaultControls"] = v == "backdrop";
                   return true;
               });
        const auto& scaling = d.contains("scaling") && d["scaling"].is_object() ? d["scaling"] : json::object();
        const auto pruneScaling = [](json& draft) {
            if (draft.contains("scaling") && draft["scaling"].is_object() && draft["scaling"].empty())
            {
                draft.erase("scaling");
            }
        };
        choice("Size", {{"fit-width", "Fill the width"}, {"fit", "Fit the space"}, {"fixed", "Fixed size"}},
               StringAt(scaling, "mode", "fit-width"), [pruneScaling](json& draft, const std::string& v) {
                   if (v == "fit-width")
                   {
                       if (draft.contains("scaling") && draft["scaling"].is_object())
                       {
                           draft["scaling"].erase("mode");
                           pruneScaling(draft);
                       }
                   }
                   else
                   {
                       draft["scaling"]["mode"] = v;
                   }

                   return true;
               });
        number(
            "Max scale",
            scaling.contains("maxScale") && scaling["maxScale"].is_number()
                ? std::optional<double>(scaling["maxScale"].get<double>())
                : std::nullopt,
            "scale:max",
            [pruneScaling](json& draft, std::optional<double> v) {
                if (v)
                {
                    draft["scaling"]["maxScale"] = std::clamp(*v, 0.25, 8.0);
                }
                else if (draft.contains("scaling") && draft["scaling"].is_object())
                {
                    draft["scaling"].erase("maxScale");
                    pruneScaling(draft);
                }

                return true;
            },
            "1");
        number(
            "Min scale",
            scaling.contains("minScale") && scaling["minScale"].is_number()
                ? std::optional<double>(scaling["minScale"].get<double>())
                : std::nullopt,
            "scale:min",
            [pruneScaling](json& draft, std::optional<double> v) {
                if (v)
                {
                    draft["scaling"]["minScale"] = std::clamp(*v, 0.0, 8.0);
                }
                else if (draft.contains("scaling") && draft["scaling"].is_object())
                {
                    draft["scaling"].erase("minScale");
                    pruneScaling(draft);
                }

                return true;
            },
            "0");
        choice("Align", {{"center", "Centre"}, {"start", "Left"}}, StringAt(scaling, "align", "center"),
               [pruneScaling](json& draft, const std::string& v) {
                   if (v == "center")
                   {
                       if (draft.contains("scaling") && draft["scaling"].is_object())
                       {
                           draft["scaling"].erase("align");
                           pruneScaling(draft);
                       }
                   }
                   else
                   {
                       draft["scaling"]["align"] = v;
                   }

                   return true;
               });
        choice("Theme", {{"", "The app's"}, {"dark", "Dark"}, {"light", "Light"}, {"classic", "Classic"}},
               StringAt(d, "containerTheme"), [](json& draft, const std::string& v) {
                   if (v.empty())
                   {
                       draft.erase("containerTheme");
                   }
                   else
                   {
                       draft["containerTheme"] = v;
                   }

                   return true;
               });
        heading("Preview");
        action("Preview at panel size\xE2\x80\xA6", [this] { OpenLayoutSizePreview(); });

        if (d.value("useDefaultControls", false))
        {
            heading("Standard controls");
            note("Drawn by the effect page on this backdrop; pick their block on the canvas to move or size it.");
        }
        else
        {
            heading("Control text");
            const auto optionalNumber = [&](const std::string& label, const char* field, double minV, double maxV,
                                            const std::string& hint) {
                number(
                    label,
                    d.contains(field) && d[field].is_number() ? std::optional<double>(d[field].get<double>())
                                                              : std::nullopt,
                    field,
                    [field, minV, maxV](json& draft, std::optional<double> v) {
                        if (v)
                        {
                            draft[field] = std::clamp(*v, minV, maxV);
                        }
                        else
                        {
                            draft.erase(field);
                        }

                        return true;
                    },
                    hint);
            };
            optionalNumber("Label size", "controlLabelFontSize", 6.0, 96.0, "10");
            optionalNumber("Value size", "controlValueFontSize", 6.0, 96.0, "9");
            text(
                "Font", StringAt(d, "controlFontFamily"), "controlFontFamily",
                [](json& draft, const std::string& v) {
                    if (v.empty())
                    {
                        draft.erase("controlFontFamily");
                    }
                    else
                    {
                        draft["controlFontFamily"] = v;
                    }

                    return true;
                },
                "Theme font");
            optionalNumber("Label width", "controlLabelMaxWidth", 16.0, 2048.0, "80");
            const auto optionalColour = [&](const std::string& label, const char* field) {
                colour(label, StringAt(d, field), field, [field](json& draft, const std::string& v) {
                    if (v.empty())
                    {
                        draft.erase(field);
                    }
                    else
                    {
                        draft[field] = v;
                    }

                    return true;
                });
            };
            optionalColour("Label colour", "controlLabelColor");
            optionalColour("Value colour", "controlValueColor");
        }

        BuildLayoutCanvasMediaSections(rows);

        if (const auto needs = layout_edit::Requirements(d); !needs.empty())
        {
            std::string list;

            for (const auto& n : needs)
            {
                list += (list.empty() ? "" : ", ") + n;
            }

            heading("Compatibility");
            note("Uses features older versions of Soundshed cannot draw (" + list +
                 "); they show the standard controls instead.");
        }
    }
    else if (sel.kind == Kind::Background)
    {
        const auto& bg = *element;
        const int layer = sel.layer;
        heading("Background layer " + std::to_string(layer + 1), 16);
        const auto bgType = StringAt(bg, "type", "color");
        choice(
            "Fill", {{"color", "Colour"}, {"gradient", "Gradient"}, {"image", "Image"}}, bgType,
            [this, layer](json& draft, const std::string& v) {
                auto* target = layout_edit::Find(draft, Ref::Background(layer));

                if (target == nullptr || StringAt(*target, "type") == v)
                {
                    return false;
                }

                if (v == "image")
                {
                    OpenLayoutImagePicker(
                        "Choose background image", "background", {},
                        [this, layer](const std::string& imageId) {
                            if (imageId.empty())
                            {
                                return;
                            }

                            EditLayoutDraft(
                                {},
                                [&](json& d2) { return !layout_edit::SetImageBackground(d2, layer, imageId).Empty(); },
                                true);
                            SelectLayoutElement(Ref::Background(layer));
                        },
                        false);
                    return false;
                }

                (*target)["type"] = v;
                (*target)["value"] = v == "gradient" ? "linear-gradient(180deg, #2b3a55 0%, #101018 100%)" : "#1a1a2e";
                return true;
            });

        if (bgType == "image")
        {
            rows.push_back(BuildLayoutImagePickerRow(
                "Image", "background", StringAt(bg, "value"),
                [this, layer](const std::string& picked) {
                    if (picked.empty())
                    {
                        return;
                    }

                    EditLayoutDraft(
                        {},
                        [&](json& draft) {
                            auto* target = layout_edit::Find(draft, Ref::Background(layer));
                            return target != nullptr && ((*target)["value"] = picked, true);
                        },
                        true);
                },
                false));
            rows.push_back(VGap(4));
            const std::string bgSize = StringAt(bg, "size", "contain");
            choice("Image fit",
                   {{"cover", "Cover"},
                    {"contain", "Contain"},
                    {"stretch", "Stretch"},
                    {"tile", "Tile"},
                    {"custom", "Custom"}},
                   bgSize, [layer](json& draft, const std::string& v) {
                       auto* target = layout_edit::Find(draft, Ref::Background(layer));
                       return target != nullptr && ((*target)["size"] = v, true);
                   });

            if (bgSize == "custom")
            {
                number(
                    "Scale %", NumberAt(bg, "scale", 1.0) * 100.0, fieldKey + "scale",
                    [layer](json& draft, std::optional<double> v) {
                        auto* target = layout_edit::Find(draft, Ref::Background(layer));
                        return v && target != nullptr &&
                               ((*target)["scale"] = std::clamp(*v, 10.0, 300.0) / 100.0, true);
                    },
                    "100");
                number(
                    "Offset X", NumberAt(bg, "offsetX", 0.0), fieldKey + "offX",
                    [layer](json& draft, std::optional<double> v) {
                        auto* target = layout_edit::Find(draft, Ref::Background(layer));
                        return v && target != nullptr && ((*target)["offsetX"] = std::round(*v), true);
                    },
                    "0");
                number(
                    "Offset Y", NumberAt(bg, "offsetY", 0.0), fieldKey + "offY",
                    [layer](json& draft, std::optional<double> v) {
                        auto* target = layout_edit::Find(draft, Ref::Background(layer));
                        return v && target != nullptr && ((*target)["offsetY"] = std::round(*v), true);
                    },
                    "0");
            }
        }
        else if (bgType == "gradient")
        {
            text(
                "Gradient", StringAt(bg, "value"), fieldKey + "value",
                [layer](json& draft, const std::string& v) {
                    auto* target = layout_edit::Find(draft, Ref::Background(layer));
                    return target != nullptr && ((*target)["value"] = v, true);
                },
                "linear-gradient(...)");
        }
        else
        {
            colour("Colour", StringAt(bg, "value"), fieldKey + "value", [layer](json& draft, const std::string& v) {
                auto* target = layout_edit::Find(draft, Ref::Background(layer));
                return target != nullptr && ((*target)["value"] = v, true);
            });
        }

        number("Opacity %", NumberAt(bg, "opacity", 1.0) * 100.0, fieldKey + "opacity",
               [layer](json& draft, std::optional<double> v) {
                   auto* target = layout_edit::Find(draft, Ref::Background(layer));
                   return v && target != nullptr && ((*target)["opacity"] = std::clamp(*v, 0.0, 100.0) / 100.0, true);
               });
        rows.push_back(VGap(6));
        action("Delete layer", [this] { DeleteLayoutElement(); }, true);
    }
    else if (sel.kind == Kind::Control)
    {
        const auto& c = *element;
        const auto key = sel.id;
        const bool slot = StringAt(c, "bindingType") == "resource" || key.rfind("__resource__:", 0) == 0;
        const auto* param = type != nullptr ? type->FindParam(key) : nullptr;
        const auto name = layout_edit::NameOf(d, sel, type);
        heading(name.kind + ": " + (param != nullptr && !param->name.empty() ? param->name : name.name), 16);

        if (!slot && param == nullptr)
        {
            note("This effect has no such parameter any more; the control is left out where the layout is shown.");
        }

        const auto edit = [key](std::function<bool(json&)> change) {
            return [key, change](json& draft) {
                auto* target = layout_edit::Find(draft, Ref::Control(key));
                return target != nullptr && change(*target);
            };
        };
        const auto& at = c.contains("position") ? c["position"] : json::object();
        number("X", NumberAt(at, "x", 0), fieldKey + "x", [key](json& draft, std::optional<double> v) {
            const auto p = layout_edit::PositionOf(draft, Ref::Control(key));
            return v && p && layout_edit::SetPosition(draft, Ref::Control(key), *v, p->y);
        });
        number("Y", NumberAt(at, "y", 0), fieldKey + "y", [key](json& draft, std::optional<double> v) {
            const auto p = layout_edit::PositionOf(draft, Ref::Control(key));
            return v && p && layout_edit::SetPosition(draft, Ref::Control(key), p->x, *v);
        });

        if (slot)
        {
            number("Width", layout_edit::SizeOf(d, sel).value_or(LayoutSize{180, 36}).width, fieldKey + "w",
                   [key](json& draft, std::optional<double> v) {
                       return v && layout_edit::SetSize(draft, Ref::Control(key), *v, 36.0);
                   });
        }
        else
        {
            choice("Type", {{"knob", "Knob"}, {"toggle", "Switch"}, {"slider", "Slider"}}, StringAt(c, "type", "knob"),
                   [edit](json& draft, const std::string& v) {
                       return edit([&v](json& t) { return (t["type"] = v, true); })(draft);
                   });
        }

        text(
            "Label", StringAt(c, "labelOverride"), fieldKey + "label",
            [edit](json& draft, const std::string& v) {
                return edit([&v](json& t) {
                    if (v.empty())
                    {
                        t.erase("labelOverride");
                    }
                    else
                    {
                        t["labelOverride"] = v;
                    }

                    return true;
                })(draft);
            },
            param != nullptr ? param->name : std::string());

        const auto& style = c.contains("style") && c["style"].is_object() ? c["style"] : json::object();

        if (!slot)
        {
            toggle("Hide label", style.value("hideLabel", false), [edit](json& draft, bool on) {
                return edit([on](json& t) {
                    auto& s = StyleOf(t);

                    if (on)
                    {
                        s["hideLabel"] = true;
                    }
                    else
                    {
                        s.erase("hideLabel");
                    }

                    return true;
                })(draft);
            });
            choice("Label at",
                   {{"top", "Top"}, {"bottom", "Bottom"}, {"left", "Left"}, {"right", "Right"}, {"none", "Hidden"}},
                   StringAt(style, "labelPosition", "top"), [edit](json& draft, const std::string& v) {
                       return edit([&v](json& t) {
                           StyleOf(t)["labelPosition"] = v;
                           return true;
                       })(draft);
                   });
            toggle("Show value", style.value("showValue", true), [edit](json& draft, bool on) {
                return edit([on](json& t) { return (StyleOf(t)["showValue"] = on, true); })(draft);
            });

            if (StringAt(c, "type", "knob") == "knob")
            {
                choice("Knob style",
                       {{"default", "Standard"},
                        {"pedal", "Pedal"},
                        {"amp", "Amp"},
                        {"minimal", "Minimal"},
                        {"custom", "Custom face"}},
                       StringAt(style, "knobStyle", "default"), [edit](json& draft, const std::string& v) {
                           return edit([&v](json& t) { return (StyleOf(t)["knobStyle"] = v, true); })(draft);
                       });
            }

            const auto styleNumber = [&](const std::string& label, const char* field, const std::string& hint) {
                number(
                    label,
                    style.contains(field) && style[field].is_number()
                        ? std::optional<double>(style[field].get<double>())
                        : std::nullopt,
                    fieldKey + field,
                    [edit, field](json& draft, std::optional<double> v) {
                        return edit([v, field](json& t) {
                            auto& s = StyleOf(t);

                            if (v)
                            {
                                s[field] = std::round(std::clamp(*v, 6.0, 96.0));
                            }
                            else
                            {
                                s.erase(field);
                            }

                            return true;
                        })(draft);
                    },
                    hint);
            };
            styleNumber("Label size", "labelFontSize", "Default");
            styleNumber("Value size", "valueFontSize", "Default");

            const auto styleColour = [&](const std::string& label, const char* field) {
                colour(label, StringAt(style, field), fieldKey + field,
                       [edit, field](json& draft, const std::string& v) {
                           return edit([&v, field](json& t) {
                               auto& s = StyleOf(t);

                               if (v.empty())
                               {
                                   s.erase(field);
                               }
                               else
                               {
                                   s[field] = v;
                               }

                               return true;
                           })(draft);
                       });
            };
            styleColour("Label colour", "labelColor");
            styleColour("Value colour", "valueColor");
        }

        alignBar();
        BuildLayoutControlMediaSections(c, rows);

        rows.push_back(VGap(6));
        action("Delete control", [this] { DeleteLayoutElement(); }, true);
    }
    else if (sel.kind == Kind::Label)
    {
        const auto& l = *element;
        const auto id = sel.id;
        const auto edit = [id](std::function<bool(json&)> change) {
            return [id, change](json& draft) {
                auto* target = layout_edit::Find(draft, Ref::Label(id));
                return target != nullptr && change(*target);
            };
        };
        heading("Text", 16);
        text("Text", StringAt(l, "text"), fieldKey + "text", [edit](json& draft, const std::string& v) {
            return edit([&v](json& t) { return (t["text"] = v, true); })(draft);
        });
        const auto& at = l.contains("position") ? l["position"] : json::object();
        number("X", NumberAt(at, "x", 0), fieldKey + "x", [id](json& draft, std::optional<double> v) {
            const auto p = layout_edit::PositionOf(draft, Ref::Label(id));
            return v && p && layout_edit::SetPosition(draft, Ref::Label(id), *v, p->y);
        });
        number("Y", NumberAt(at, "y", 0), fieldKey + "y", [id](json& draft, std::optional<double> v) {
            const auto p = layout_edit::PositionOf(draft, Ref::Label(id));
            return v && p && layout_edit::SetPosition(draft, Ref::Label(id), p->x, *v);
        });
        number("Size", NumberAt(l, "fontSize", 14), fieldKey + "size", [edit](json& draft, std::optional<double> v) {
            return v && edit([v](json& t) { return (t["fontSize"] = std::clamp(*v, 4.0, 200.0), true); })(draft);
        });
        const auto weight = l.contains("fontWeight") && l["fontWeight"].is_string() ? l["fontWeight"].get<std::string>()
                            : NumberAt(l, "fontWeight", 400) >= 600                 ? std::string("bold")
                                                                                    : std::string("normal");
        choice("Weight", {{"normal", "Regular"}, {"600", "Semibold"}, {"bold", "Bold"}}, weight,
               [edit](json& draft, const std::string& v) {
                   return edit([&v](json& t) { return (t["fontWeight"] = v, true); })(draft);
               });
        choice("Align", {{"left", "Left"}, {"center", "Centre"}, {"right", "Right"}}, StringAt(l, "textAlign", "left"),
               [edit](json& draft, const std::string& v) {
                   return edit([&v](json& t) { return (t["textAlign"] = v, true); })(draft);
               });
        colour("Colour", StringAt(l, "color"), fieldKey + "color", [edit](json& draft, const std::string& v) {
            return edit([&v](json& t) { return (t["color"] = v, true); })(draft);
        });
        text(
            "Font", StringAt(l, "fontFamily"), fieldKey + "font",
            [edit](json& draft, const std::string& v) {
                return edit([&v](json& t) {
                    if (v.empty())
                    {
                        t.erase("fontFamily");
                    }
                    else
                    {
                        t["fontFamily"] = v;
                    }

                    return true;
                })(draft);
            },
            "The app's (Inter, Oswald, serif\xE2\x80\xA6)");
        alignBar();
        rows.push_back(VGap(6));
        action("Duplicate", [this] { DuplicateLayoutElement(); });
        action("Delete text", [this] { DeleteLayoutElement(); }, true);
    }
    else if (sel.kind == Kind::Overlay)
    {
        const auto& o = *element;
        const auto id = sel.id;
        const auto edit = [id](std::function<bool(json&)> change) {
            return [id, change](json& draft) {
                auto* target = layout_edit::Find(draft, Ref::Overlay(id));
                return target != nullptr && change(*target);
            };
        };
        const auto& style = o.contains("style") && o["style"].is_object() ? o["style"] : json::object();
        heading("Rectangle", 16);
        choice("Visible", {{"always", "Always"}, {"enabled", "When enabled"}, {"bypassed", "When bypassed"}},
               StringAt(style, "visibilityMode", "always"), [edit](json& draft, const std::string& v) {
                   return edit([&v](json& t) { return (StyleOf(t)["visibilityMode"] = v, true); })(draft);
               });
        toggle("Toggle bypass", style.value("toggleBypassOnClick", false), [edit](json& draft, bool on) {
            return edit([on](json& t) { return (StyleOf(t)["toggleBypassOnClick"] = on, true); })(draft);
        });
        const auto& at = o.contains("position") ? o["position"] : json::object();
        const auto size = layout_edit::SizeOf(d, sel).value_or(LayoutSize{160, 100});
        number("X", NumberAt(at, "x", 0), fieldKey + "x", [id](json& draft, std::optional<double> v) {
            const auto p = layout_edit::PositionOf(draft, Ref::Overlay(id));
            return v && p && layout_edit::SetPosition(draft, Ref::Overlay(id), *v, p->y);
        });
        number("Y", NumberAt(at, "y", 0), fieldKey + "y", [id](json& draft, std::optional<double> v) {
            const auto p = layout_edit::PositionOf(draft, Ref::Overlay(id));
            return v && p && layout_edit::SetPosition(draft, Ref::Overlay(id), p->x, *v);
        });
        number("Width", size.width, fieldKey + "w", [id](json& draft, std::optional<double> v) {
            const auto s = layout_edit::SizeOf(draft, Ref::Overlay(id));
            return v && s && layout_edit::SetSize(draft, Ref::Overlay(id), *v, s->height);
        });
        number("Height", size.height, fieldKey + "h", [id](json& draft, std::optional<double> v) {
            const auto s = layout_edit::SizeOf(draft, Ref::Overlay(id));
            return v && s && layout_edit::SetSize(draft, Ref::Overlay(id), s->width, *v);
        });
        colour("Fill", StringAt(style, "backgroundColor", "#000000"), fieldKey + "fill",
               [edit](json& draft, const std::string& v) {
                   return edit([&v](json& t) { return (StyleOf(t)["backgroundColor"] = v, true); })(draft);
               });
        number("Fill opacity %", NumberAt(style, "backgroundOpacity", 0.25) * 100.0, fieldKey + "fillOpacity",
               [edit](json& draft, std::optional<double> v) {
                   return v && edit([v](json& t) {
                              return (StyleOf(t)["backgroundOpacity"] = std::clamp(*v, 0.0, 100.0) / 100.0, true);
                          })(draft);
               });
        colour("Border", StringAt(style, "borderColor", "#ffffff"), fieldKey + "border",
               [edit](json& draft, const std::string& v) {
                   return edit([&v](json& t) { return (StyleOf(t)["borderColor"] = v, true); })(draft);
               });
        number("Border width", NumberAt(style, "borderWidth", 1), fieldKey + "borderWidth",
               [edit](json& draft, std::optional<double> v) {
                   return v && edit([v](json& t) {
                              return (StyleOf(t)["borderWidth"] = std::clamp(*v, 0.0, 40.0), true);
                          })(draft);
               });
        number("Corner radius", NumberAt(style, "borderRadius", 0), fieldKey + "radius",
               [edit](json& draft, std::optional<double> v) {
                   return v && edit([v](json& t) {
                              return (StyleOf(t)["borderRadius"] = std::clamp(*v, 0.0, 500.0), true);
                          })(draft);
               });

        alignBar();
        heading("Image");
        const std::string curImg = StringAt(style, "imageId");
        rows.push_back(
            BuildLayoutImagePickerRow("Image", "background", curImg, [this, edit](const std::string& picked) {
                EditLayoutDraft({}, edit([&picked](json& t) {
                                    auto& s = StyleOf(t);

                                    if (picked.empty())
                                    {
                                        s.erase("imageId");
                                        s.erase("imageFit");
                                    }
                                    else
                                    {
                                        if (StringAt(s, "imageId").empty())
                                        {
                                            s["backgroundOpacity"] = 0.0;
                                            s["borderWidth"] = 0.0;
                                        }

                                        s["imageId"] = picked;
                                    }

                                    return true;
                                }),
                                true);
            }));
        rows.push_back(VGap(4));

        if (!curImg.empty())
        {
            choice("Image fit", {{"contain", "Contain"}, {"cover", "Cover"}, {"stretch", "Stretch"}},
                   StringAt(style, "imageFit", "contain"), [edit](json& draft, const std::string& v) {
                       return edit([&v](json& t) {
                           auto& s = StyleOf(t);

                           if (v == "contain")
                           {
                               s.erase("imageFit");
                           }
                           else
                           {
                               s["imageFit"] = v;
                           }

                           return true;
                       })(draft);
                   });
        }

        rows.push_back(VGap(6));
        action("Duplicate", [this] { DuplicateLayoutElement(); });
        action("Delete rectangle", [this] { DeleteLayoutElement(); }, true);
    }
    else if (sel.kind == Kind::DefaultControls)
    {
        heading("Standard controls", 16);
        note("The effect's own controls, drawn on the backdrop by the effect page. Drag them on the canvas; the corner "
             "handles give them an area to wrap and shrink into.");
        const auto& at = d.contains("defaultControlsOffset") ? d["defaultControlsOffset"] : json::object();
        const double ox = NumberAt(at, "x", 0);
        const double oy = NumberAt(at, "y", 0);
        number("X", ox, "dc:x", [](json& draft, std::optional<double> v) {
            const auto p = layout_edit::PositionOf(draft, Ref::Controls());
            return v && p && layout_edit::SetPosition(draft, Ref::Controls(), *v, p->y);
        });
        number("Y", oy, "dc:y", [](json& draft, std::optional<double> v) {
            const auto p = layout_edit::PositionOf(draft, Ref::Controls());
            return v && p && layout_edit::SetPosition(draft, Ref::Controls(), p->x, *v);
        });
        const auto curArea = layout_edit::SizeOf(d, sel);
        number(
            "Area width", curArea ? std::optional<double>(curArea->width) : std::nullopt, "dc:aw",
            [](json& draft, std::optional<double> v) {
                if (!v)
                {
                    return draft.erase("defaultControlsArea") > 0;
                }

                const auto existing = layout_edit::SizeOf(draft, Ref::Controls());
                const double ch = draft.contains("dimensions") ? NumberAt(draft["dimensions"], "height", 280.0) : 280.0;
                const double py = layout_edit::PositionOf(draft, Ref::Controls()).value_or(LayoutPoint{}).y;
                return layout_edit::SetSize(draft, Ref::Controls(), *v,
                                            existing ? existing->height : std::max(1.0, ch - py));
            },
            "Canvas");
        number(
            "Area height", curArea ? std::optional<double>(curArea->height) : std::nullopt, "dc:ah",
            [](json& draft, std::optional<double> v) {
                if (!v)
                {
                    return draft.erase("defaultControlsArea") > 0;
                }

                const auto existing = layout_edit::SizeOf(draft, Ref::Controls());
                const double cw = draft.contains("dimensions") ? NumberAt(draft["dimensions"], "width", 400.0) : 400.0;
                const double px = layout_edit::PositionOf(draft, Ref::Controls()).value_or(LayoutPoint{}).x;
                return layout_edit::SetSize(draft, Ref::Controls(), existing ? existing->width : std::max(1.0, cw - px),
                                            *v);
            },
            "Any");
        action("Fit area to canvas", [this] {
            EditLayoutDraft(
                {},
                [](json& draft) {
                    const double cw =
                        draft.contains("dimensions") ? NumberAt(draft["dimensions"], "width", 400.0) : 400.0;
                    const double ch =
                        draft.contains("dimensions") ? NumberAt(draft["dimensions"], "height", 280.0) : 280.0;
                    const auto p = layout_edit::PositionOf(draft, Ref::Controls()).value_or(LayoutPoint{});
                    return layout_edit::SetSize(draft, Ref::Controls(), std::max(1.0, cw - 2.0 * p.x),
                                                std::max(1.0, ch - 2.0 * p.y));
                },
                true);
        });
        const auto& scale = d.contains("defaultControlsScale") ? d["defaultControlsScale"] : json::object();
        number("Scale X %", NumberAt(scale, "x", 1.0) * 100.0, "dc:sx", [](json& draft, std::optional<double> v) {
            if (!v || *v < 10.0)
            {
                return false;
            }

            const double curY =
                draft.contains("defaultControlsScale") ? NumberAt(draft["defaultControlsScale"], "y", 1.0) : 1.0;
            draft["defaultControlsScale"] = {{"x", std::clamp(*v, 10.0, 300.0) / 100.0}, {"y", curY}};
            return true;
        });
        number("Scale Y %", NumberAt(scale, "y", 1.0) * 100.0, "dc:sy", [](json& draft, std::optional<double> v) {
            if (!v || *v < 10.0)
            {
                return false;
            }

            const double curX =
                draft.contains("defaultControlsScale") ? NumberAt(draft["defaultControlsScale"], "x", 1.0) : 1.0;
            draft["defaultControlsScale"] = {{"x", curX}, {"y", std::clamp(*v, 10.0, 300.0) / 100.0}};
            return true;
        });
        action("Reset scale to 1:1", [this] {
            EditLayoutDraft(
                {},
                [](json& draft) {
                    draft["defaultControlsScale"] = {{"x", 1.0}, {"y", 1.0}};
                    return true;
                },
                true);
        });
        toggle("Main tab only", d.value("defaultControlsMainOnly", false), [](json& draft, bool on) {
            if (on)
            {
                draft["defaultControlsMainOnly"] = true;
            }
            else
            {
                draft.erase("defaultControlsMainOnly");
            }

            return true;
        });
        toggle("Group panels", d.value("defaultControlsPanels", true), [](json& draft, bool on) {
            if (on)
            {
                draft.erase("defaultControlsPanels");
            }
            else
            {
                draft["defaultControlsPanels"] = false;
            }

            return true;
        });

        if (curArea)
        {
            rows.push_back(VGap(6));
            action("Clear area", [this] {
                EditLayoutDraft({}, [](json& draft) { return draft.erase("defaultControlsArea") > 0; }, true);
            });
        }
    }

    rows.push_back(VGap(16));
    return VScroll(Pad(12, 0, 12, 0, Col(rows)));
}
} // namespace nanoq::ui
