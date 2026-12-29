// The layout designer's properties (LayoutEditor.h) of whatever is selected: here the whole layout
// (nothing selected), a background and the standard controls, as the web UI's
// layoutDesigner/canvasProperties.ts and defaultControlsProperties.ts. A field changes the layout
// where it stands; the panel is built again only when its rows change, so a field keeps its focus
// while it is used.

#include "ui/effects/LayoutEditorForm.h"

#include "ui/UiText.h"
#include "uiclient/EffectLayouts.h"

#include <cctype>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;
using json = nlohmann::json;

namespace
{
constexpr const char* kFoldedSetting = "layoutDesignerCollapsedGroups";
/// What a new background of each kind starts with (canvasProperties.ts NEW_BACKGROUND).
constexpr const char* kNewColour = "#1a1a2e";
constexpr const char* kNewGradient = "linear-gradient(180deg, #2a2a3a 0%, #1a1a2e 100%)";

/// What a group is remembered under: its title without a number at the end, so folding one
/// background's group folds the other's.
std::string FoldKey(const std::string& title)
{
    std::string key = title;

    while (!key.empty() && (std::isdigit(static_cast<unsigned char>(key.back())) != 0 || key.back() == ' '))
    {
        key.pop_back();
    }

    std::transform(key.begin(), key.end(), key.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return key;
}

std::vector<std::string> FoldedGroups(const ClientState& state)
{
    std::vector<std::string> folded;

    if (const auto it = state.uiSettings.find(kFoldedSetting); it != state.uiSettings.end() && it->is_array())
    {
        for (const auto& key : *it)
        {
            if (key.is_string())
            {
                folded.push_back(key.get<std::string>());
            }
        }
    }

    return folded;
}

/// `write`, and the layout's scaling gone again once nothing is left in it: a layout that asks
/// for nothing special has none.
template <typename Write> auto Pruned(Write write)
{
    return [write](json& layout, const auto& value) {
        const bool changed = write(layout, value);

        if (layout.contains("scaling") && layout["scaling"].is_object() && layout["scaling"].empty())
        {
            layout.erase("scaling");
        }

        return changed;
    };
}
} // namespace

LayoutFormHost Shell::LayoutEditorFormHost()
{
    LayoutFormHost host;
    host.layout = [this]() -> const json& {
        static const json kNone = json::object();
        return mLayoutEditor ? mLayoutEditor->draft : kNone;
    };
    host.edit = [this](const std::string& key, const std::function<bool(json&)>& edit, bool structural) {
        EditLayoutDraft(key, edit, structural);
    };
    host.typing = [this](LayoutTyping typing) {
        if (mLayoutEditor)
        {
            mLayoutEditor->typing = std::move(typing);
        }
    };
    host.hold = [this](const std::string& key) {
        if (!mLayoutEditor)
        {
            return;
        }

        if (key.empty())
        {
            mLayoutEditor->history.Release();
        }
        else
        {
            CommitLayoutField();
            mLayoutEditor->history.Hold(key);
        }
    };
    host.dropdown = [this](el::rect anchor, std::vector<MenuItem> items, float width) {
        OpenDropdown(anchor, std::move(items), width);
    };
    host.colours = [this](el::rect anchor, const std::string& label, const std::string& key, ReadText read,
                          WriteText write) { OpenLayoutColours(anchor, label, key, read, write); };
    host.imageRow = [this](const std::string& label, const std::string& purpose, const std::string& imageId,
                           std::function<void(const std::string&)> pick, bool allowClear) {
        return BuildLayoutImagePickerRow(label, purpose, imageId, std::move(pick), allowClear);
    };
    host.folded = [this](const std::string& title) {
        const auto folded = FoldedGroups(mState);
        return std::find(folded.begin(), folded.end(), FoldKey(title)) != folded.end();
    };
    host.fold = [this](const std::string& title) {
        CommitLayoutField();
        auto folded = FoldedGroups(mState);
        const auto key = FoldKey(title);
        const auto it = std::find(folded.begin(), folded.end(), key);

        if (it != folded.end())
        {
            folded.erase(it);
        }
        else
        {
            folded.push_back(key);
        }

        mSession.Commands().PatchUiSettings({{kFoldedSetting, folded}});
        mState.uiSettings[kFoldedSetting] = folded; // the panel is drawn before the engine answers

        if (mLayoutEditor)
        {
            mLayoutEditor->panelDirty = true;
        }
    };
    return host;
}

void Shell::CommitLayoutField()
{
    if (mLayoutEditor)
    {
        if (const auto typing = std::exchange(mLayoutEditor->typing, {}); typing.keep)
        {
            typing.keep();
        }
    }

    if (mLayoutCanvas)
    {
        mLayoutCanvas->CommitLabel();
    }
}

Ptr Shell::BuildLayoutEditorPanel()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    LayoutForm form(mTheme, mIcons, LayoutEditorFormHost(), std::max(120.0f, st->panelWidth - 28.0f));
    const auto* element = layout_edit::Find(st->draft, st->selected);

    switch (element != nullptr ? st->selected.kind : Kind::None)
    {
    case Kind::Background:
        BuildLayoutBackgroundProperties(form, *element);
        break;
    case Kind::Control:
        BuildLayoutControlProperties(form, *element);
        break;
    case Kind::Label:
        BuildLayoutLabelProperties(form, *element);
        break;
    case Kind::Overlay:
        BuildLayoutOverlayProperties(form, *element);
        break;
    case Kind::DefaultControls:
        BuildLayoutStandardControlsProperties(form);
        break;
    default:
        BuildLayoutCanvasProperties(form);
        break;
    }

    auto rows = form.TakeRows();
    rows.push_back(VGap(16));
    return AnchoredVScroll(Pad(12, 0, 16, 0, Col(rows)), st->panelScroll);
}

void Shell::BuildLayoutCanvasProperties(LayoutForm& form)
{
    const auto& d = mLayoutEditor->draft;
    const LayoutFieldOwner whole;

    if (form.Group(Tr("layouts.canvas")))
    {
        const auto size = whole.Inner("dimensions");
        form.Number(
            NumberFieldOf(Tr("layouts.width"), size, "width", {layout_edit::kMinWidth, layout_edit::kMaxWidth, 400.0}));
        form.Number(NumberFieldOf(Tr("layouts.height"), size, "height",
                                  {layout_edit::kMinHeight, layout_edit::kMaxHeight, 280.0}));
        form.Number(NumberFieldOf(Tr("layouts.snapPx"), whole, "gridSize", {1.0, 64.0, std::nullopt},
                                  std::to_string(layout_edit::kDefaultGridSize), Tr("layouts.snapStepForDraggingAnd")));
        form.Choice(Tr("common.controls"),
                    {{"placed", Tr("layouts.placedOnTheLayout")}, {"standard", Tr("layouts.standardOnABackdrop")}},
                    JsonFlag(d, "useDefaultControls", false) ? "standard" : "placed",
                    [](json& layout, const std::string& v) {
                        layout["useDefaultControls"] = v == "standard";
                        return true;
                    });
        form.Action(
            Tr("layouts.previewAtPanelSize"), [this] { OpenLayoutSizePreview(); }, false,
            Tr("layouts.seeTheLayoutAsThe"));
    }

    if (form.Group(Tr("layouts.container")))
    {
        form.Choice(Tr("common.theme"),
                    {{"", Tr("layouts.inheritAppTheme")},
                     {"dark", Tr("layouts.dark")},
                     {"light", Tr("layouts.light")},
                     {"classic", Tr("layouts.classic")}},
                    JsonText(d, "containerTheme"), SetTextOf(whole, "containerTheme"),
                    Tr("layouts.overrideCssColourVariablesInside"));
    }

    if (form.Group(Tr("layouts.controlText")))
    {
        const auto colour = [&](const char* label, const char* field, const char* reset) {
            form.Colour(Tr(label), whole.Key(field), TextOf(whole, field), SetTextOf(whole, field), Tr("common.theme"),
                        Tr(reset));
        };
        colour("layouts.labelColor", "controlLabelColor", "layouts.useTheThemesLabelColour");
        colour("layouts.valueColor", "controlValueColor", "layouts.useTheThemesValueColour");
        form.Number(NumberFieldOf(Tr("layouts.labelSize"), whole, "controlLabelFontSize", {6.0, 96.0, std::nullopt},
                                  "10", Tr("layouts.labelTextSizePxFor")));
        form.Number(NumberFieldOf(Tr("layouts.valueSize"), whole, "controlValueFontSize", {6.0, 96.0, std::nullopt},
                                  "9", Tr("layouts.valueTextSizePxFor")));
        form.FontRow(Tr("layouts.font"), whole.Key("controlFontFamily"), TextOf(whole, "controlFontFamily"),
                     SetTextOf(whole, "controlFontFamily"), Tr("layouts.themeFont"),
                     Tr("layouts.cssFontFamilyForControl"));
        form.Number(NumberFieldOf(Tr("layouts.labelWidth"), whole, "controlLabelMaxWidth", {16.0, 2048.0, std::nullopt},
                                  "80", Tr("layouts.widestAControlLabelMay")));
    }

    BuildLayoutCanvasMediaSections(form);

    if (form.Group(Tr("layouts.fitToPanel")))
    {
        const auto scaling = whole.Inner("scaling");
        const auto& now = scaling.In(d);
        form.Choice(Tr("common.mode"),
                    {{"fit-width", Tr("layouts.fitWidth")},
                     {"fit", Tr("layouts.fitWidthAndHeight")},
                     {"fixed", Tr("layouts.fixedSize")}},
                    JsonText(now, "mode", "fit-width"), Pruned(SetTextOf(scaling, "mode", "fit-width")),
                    Tr("layouts.howTheLayoutIsSized"));
        auto most = NumberFieldOf(Tr("layouts.maxScale"), scaling, "maxScale", {0.25, 8.0, std::nullopt, 1.0, false},
                                  "1", Tr("layouts.largestTheLayoutIsDrawn"));
        most.write = Pruned(most.write);
        form.Number(most);
        auto least = NumberFieldOf(Tr("layouts.minScale"), scaling, "minScale", {0.0, 8.0, std::nullopt, 1.0, false},
                                   "0", Tr("layouts.smallestTheLayoutIsDrawn"));
        least.write = Pruned(least.write);
        form.Number(least);
        form.Choice(Tr("layouts.align"), {{"center", Tr("layouts.centre")}, {"start", Tr("common.left")}},
                    JsonText(now, "align", "center"), Pruned(SetTextOf(scaling, "align", "center")));
    }

    if (const auto needs = layout_edit::Requirements(d); !needs.empty() && form.Group(Tr("layouts.compatibility")))
    {
        std::string list;

        for (const auto& need : needs)
        {
            list += (list.empty() ? "" : ", ") + need;
        }

        std::replace(list.begin(), list.end(), '-', ' ');
        form.Note(Tr("layouts.usesFeaturesOlderVersionsOf", {{"list", list}}));
    }

    BuildLayoutAssetsSection(form);
}

void Shell::ChangeLayoutBackgroundType(int layer, const std::string& type)
{
    const auto st = mLayoutEditor;
    const auto* now = st ? layout_edit::Find(st->draft, Ref::Background(layer)) : nullptr;

    if (now == nullptr || JsonText(*now, "type", "color") == type)
    {
        return;
    }

    // What it was is kept, to have back when the type is changed back.
    st->backgroundsBefore[{layer, JsonText(*now, "type", "color")}] = JsonText(*now, "value");
    const auto kept = st->backgroundsBefore.find({layer, type});
    const auto before = kept != st->backgroundsBefore.end() ? kept->second : std::string();
    const auto set = [this, layer, type](const std::string& value) {
        EditLayoutDraft(
            {},
            [&](json& d) {
                auto* background = layout_edit::Find(d, Ref::Background(layer));

                if (background == nullptr)
                {
                    return false;
                }

                (*background)["type"] = type;
                (*background)["value"] = value;
                return true;
            },
            true);
    };

    if (type == "image" && before.empty())
    {
        OpenLayoutImagePicker(
            Tr("layouts.chooseBackgroundImage"), "background", {},
            [set](const std::string& imageId) {
                if (!imageId.empty())
                {
                    set(imageId);
                }
            },
            false);
        return;
    }

    set(!before.empty() ? before : type == "gradient" ? kNewGradient : kNewColour);
}

void Shell::BuildLayoutBackgroundProperties(LayoutForm& form, const json& background)
{
    const auto ref = mLayoutEditor->selected;
    const LayoutFieldOwner owner{ref, {}};
    const auto type = JsonText(background, "type", "color");

    if (form.Group(Tr("layouts.backgroundLayer", {{"layerIndex", ref.layer + 1}})))
    {
        form.Choice(
            Tr("layouts.type"),
            {{"color", Tr("layouts.solidColor")}, {"gradient", Tr("common.gradient")}, {"image", Tr("common.image")}},
            type, [this, layer = ref.layer](json&, const std::string& v) {
                // An edit of its own: it may have a picture to ask for first.
                mSession.View().post([this, layer, v] { ChangeLayoutBackgroundType(layer, v); });
                return false;
            });

        if (type == "image")
        {
            form.Image(Tr("common.image"), "background", JsonText(background, "value"), PutTextOf(owner, "value"),
                       false);
        }
        else if (type == "gradient")
        {
            LayoutForm::TextField gradient;
            gradient.label = Tr("common.gradient");
            gradient.key = owner.Key("value");
            gradient.read = TextOf(owner, "value");
            gradient.write = PutTextOf(owner, "value");
            gradient.hint = Tr("layouts.linearGradient");
            gradient.blank = kNewGradient;
            form.TextRow(gradient);
        }
        else
        {
            form.Colour(Tr("layouts.color"), owner.Key("value"), TextOf(owner, "value", kNewColour),
                        PutTextOf(owner, "value"));
        }
    }

    if (type == "image" && form.Group(Tr("layouts.sizePosition")))
    {
        const auto mode = JsonText(background, "size", "contain");
        form.Choice(Tr("layouts.sizeMode"),
                    {{"contain", Tr("layouts.contain")},
                     {"cover", Tr("layouts.cover")},
                     {"stretch", Tr("layouts.stretch")},
                     {"tile", Tr("layouts.tile")},
                     {"custom", Tr("layouts.customScale")}},
                    mode, PutTextOf(owner, "size"));

        if (mode == "custom")
        {
            form.Percent(NumberFieldOf(Tr("common.scale"), owner, "scale", {10.0, 300.0, 100.0, 100.0}), 10.0, 300.0);
        }

        constexpr LayoutNumberRange kOffset{-4096.0, 4096.0, 0.0};
        form.Number(NumberFieldOf(Tr("layouts.offsetX"), owner, "offsetX", kOffset));
        form.Number(NumberFieldOf(Tr("layouts.offsetY"), owner, "offsetY", kOffset));
    }

    if (form.Group(Tr("layouts.appearance")))
    {
        form.Percent(NumberFieldOf(Tr("layouts.opacity"), owner, "opacity", {0.0, 100.0, 100.0, 100.0}), 0.0, 100.0);
    }

    form.EndGroup();
    form.Action(Tr("layouts.removeBackground"), [this] { DeleteLayoutElement(); }, true);
}

void Shell::BuildLayoutStandardControlsProperties(LayoutForm& form)
{
    const auto& d = mLayoutEditor->draft;
    const auto ref = Ref::Controls();
    const LayoutFieldOwner whole;
    const bool boxed = layout_edit::SizeOf(d, ref).has_value();

    if (form.Group(Tr("common.standardControls")))
    {
        form.Note(Tr("layouts.drawnByTheEffectPage"));
        form.Toggle(Tr("layouts.mainTabOnly"), JsonFlag(d, "defaultControlsMainOnly", false),
                    SetFlagOf(whole, "defaultControlsMainOnly", false), Tr("layouts.showOnlyTheMainTabs"));
        form.Toggle(Tr("layouts.groupPanels"), JsonFlag(d, "defaultControlsPanels", true),
                    SetFlagOf(whole, "defaultControlsPanels", true), Tr("layouts.drawEachGroupsHeadingAnd"));
    }

    if (form.Group(Tr("common.position")))
    {
        AddLayoutPositionRows(form, ref);
        const auto side = [&](bool isWidth, const char* hint, const char* tooltip) {
            LayoutForm::NumberField field;
            field.label = isWidth ? Tr("layouts.widthPx") : Tr("layouts.heightPx");
            field.key = isWidth ? "controls/width" : "controls/height";
            field.hint = Tr(hint);
            field.tooltip = Tr(tooltip);
            field.structural = true; // the other side is set with it, and Clear comes and goes
            field.read = [ref, isWidth](const json& layout) -> std::optional<double> {
                const auto size = layout_edit::SizeOf(layout, ref);
                return size ? std::optional<double>(isWidth ? size->width : size->height) : std::nullopt;
            };
            field.write = [isWidth](json& layout, std::optional<double> v) {
                layout_edit::SetControlsAreaSide(layout, isWidth, v);
                return true;
            };
            form.Number(field);
        };
        side(true, "layouts.canvas", "layouts.widthOfTheBoxThe");
        side(false, "common.any", "layouts.heightTheControlsShrinkTo");
        form.Action(
            Tr("layouts.fitToCanvas"),
            [this] {
                EditLayoutDraft(
                    {},
                    [](json& layout) {
                        layout_edit::FitControlsArea(layout);
                        return true;
                    },
                    true);
            },
            false, Tr("layouts.sizeTheBoxToThe"));

        if (boxed)
        {
            form.Action(
                Tr("common.clear"),
                [this] {
                    EditLayoutDraft({}, [](json& layout) { return layout.erase("defaultControlsArea") > 0; }, true);
                },
                false, Tr("layouts.letTheControlsWrapAt"));
        }

        form.Note(Tr("layouts.theBoxTheControlsStay"));
    }

    form.AlignBar([this](layout_edit::AlignEdge edge) { AlignLayoutElement(edge); });

    if (form.Group(Tr("common.scale")))
    {
        const auto scale = whole.Inner("defaultControlsScale");
        const auto axis = [&](const char* label, const char* field) {
            auto number = NumberFieldOf(Tr(label), scale, field, {0.1, 3.0, 1.0, 1.0, false});
            number.write = [write = number.write, scale](json& layout, std::optional<double> v) {
                const bool changed = write(layout, v);

                // Both ways are written, as every layout with one has them.
                if (auto* both = changed ? scale.Edit(layout) : nullptr)
                {
                    (*both)["x"] = JsonNumber(*both, "x", 1.0);
                    (*both)["y"] = JsonNumber(*both, "y", 1.0);
                }

                return changed;
            };
            form.Number(number);
        };
        axis("layouts.scaleX", "x");
        axis("layouts.scaleY", "y");
        form.Action(Tr("layouts.resetTo11"), [this] {
            EditLayoutDraft(
                {},
                [](json& layout) {
                    layout["defaultControlsScale"] = {{"x", 1.0}, {"y", 1.0}};
                    return true;
                },
                true);
        });
    }
}
} // namespace nanoq::ui
