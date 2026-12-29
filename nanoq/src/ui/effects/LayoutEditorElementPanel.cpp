// The layout designer's properties of a control, a text and a rectangle (LayoutEditor.h), as the
// web UI's layoutDesigner/elementProperties.ts. Their pictures and shadows are
// LayoutEditorMediaPanel.cpp's, and the rows they are made of LayoutEditorForm.h's.

#include "ui/effects/LayoutEditorForm.h"

#include "ui/UiText.h"

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;
using json = nlohmann::json;

namespace
{
constexpr LayoutNumberRange kTextSize{6.0, 96.0, std::nullopt, 1.0, true};

LayoutNumberRange Percentage(double fallback)
{
    return {0.0, 100.0, fallback * 100.0, 100.0, true};
}
} // namespace

void Shell::AddLayoutPositionRows(LayoutForm& form, const Ref& ref)
{
    const bool standard = ref.kind == Kind::DefaultControls;
    // Typed, it is where it says, kept on the layout by the size it is drawn at.
    const auto side = [&](bool isX) {
        LayoutForm::NumberField field;
        field.label = !standard ? (isX ? "X" : "Y") : isX ? Tr("layouts.leftPx") : Tr("layouts.topPx");
        field.key = LayoutFieldOwner{ref, {}}.Key(isX ? "x" : "y");
        field.read = [ref, isX](const json& d) -> std::optional<double> {
            const auto at = layout_edit::PositionOf(d, ref);
            return at ? std::optional<double>(isX ? at->x : at->y) : std::nullopt;
        };
        field.write = [this, ref, isX](json& d, std::optional<double> v) {
            const auto at = layout_edit::PositionOf(d, ref);
            return v && at &&
                   layout_edit::SetPosition(d, ref, isX ? *v : at->x, isX ? at->y : *v, DrawnLayoutSize(ref));
        };
        return field;
    };

    if (standard)
    {
        form.Number(side(true));
        form.Number(side(false));
        return;
    }

    form.Numbers(side(true), side(false));
}

void Shell::BuildLayoutControlProperties(LayoutForm& form, const json& control)
{
    const auto st = mLayoutEditor;
    const auto ref = st->selected;
    const auto& d = st->draft;
    const auto* type = mState.FindEffectType(st->effectType);
    const auto* param = type != nullptr ? type->FindParam(ref.id) : nullptr;
    const auto slots = LayoutEditorSlots();
    const auto slot = std::find_if(slots.begin(), slots.end(), [&](const auto& s) { return s.controlKey == ref.id; });
    const bool selector = JsonText(control, "bindingType") == "resource" || ref.id.rfind("__resource__:", 0) == 0;
    const LayoutFieldOwner owner{ref, {}};
    const auto style = owner.Inner("style");
    const auto& now = style.In(d);
    const auto kind = JsonText(control, "type", "knob");
    const std::string binding = selector ? (slot != slots.end() ? slot->displayName : ref.id)
                                : param != nullptr && !param->name.empty() ? param->name
                                                                           : ref.id;

    if (form.Group(Tr("common.control")))
    {
        form.Fact(Tr("layouts.binding"), binding);

        if (layout_edit::IsMissingControl(d, ref, type, slots))
        {
            form.Note(Tr("layouts.thisEffectHasNoSuch"), true);
        }

        if (selector)
        {
            form.Fact(Tr("layouts.type"), Tr("common.dropdown"));
        }
        else
        {
            form.Choice(Tr("layouts.type"),
                        {{"knob", Tr("common.knob")}, {"toggle", Tr("common.toggle")}, {"slider", Tr("common.slider")}},
                        kind, PutTextOf(owner, "type"));
        }

        AddLayoutPositionRows(form, ref);

        if (selector)
        {
            LayoutForm::NumberField width;
            width.label = Tr("layouts.width");
            width.key = owner.Key("width");
            width.hint = Tr("layouts.fitName");
            width.tooltip = Tr("layouts.theRoomTheBackgroundLeaves");
            width.read = [ref](const json& draft) -> std::optional<double> {
                const auto size = layout_edit::SizeOf(draft, ref);
                return size ? std::optional<double>(size->width) : std::nullopt;
            };
            width.write = [ref](json& draft, std::optional<double> v) {
                if (!v)
                {
                    layout_edit::ClearSize(draft, ref);
                    return true;
                }

                return layout_edit::SetSize(draft, ref, *v, 36.0);
            };
            form.Number(width);
        }
    }

    if (form.Group(Tr("common.label")))
    {
        form.Toggle(Tr("layouts.hideLabel"), JsonFlag(now, "hideLabel", false), SetFlagOf(style, "hideLabel", false));
        LayoutForm::TextField name;
        name.label = Tr("layouts.override");
        name.key = owner.Key("labelOverride");
        name.read = TextOf(owner, "labelOverride");
        name.write = SetTextOf(owner, "labelOverride");
        name.hint = binding;
        form.TextRow(name);
        form.Choice(Tr("common.position"),
                    {{"top", Tr("layouts.top")},
                     {"bottom", Tr("layouts.bottom")},
                     {"left", Tr("common.left")},
                     {"right", Tr("common.right")},
                     {"none", Tr("layouts.hidden")}},
                    JsonText(now, "labelPosition", "top"), PutTextOf(style, "labelPosition"));
        form.Colour(Tr("layouts.color"), style.Key("labelColor"), TextOf(style, "labelColor"),
                    SetTextOf(style, "labelColor"), Tr("common.default"), Tr("layouts.useTheLayoutsDefaultLabel"));
        form.Number(NumberFieldOf(Tr("common.size"), style, "labelFontSize", kTextSize,
                                  NumberText(JsonNumber(d, "controlLabelFontSize", 10.0)),
                                  Tr("layouts.labelTextSizePxEmpty")));

        if (!selector)
        {
            form.Number(NumberFieldOf(Tr("layouts.valueSize"), style, "valueFontSize", kTextSize,
                                      NumberText(JsonNumber(d, "controlValueFontSize", 9.0)),
                                      Tr("layouts.valueTextSizePxEmpty")));
            form.Toggle(Tr("layouts.showValue"), JsonFlag(now, "showValue", true), PutFlagOf(style, "showValue"));
            form.Colour(Tr("layouts.valueColor"), style.Key("valueColor"), TextOf(style, "valueColor"),
                        SetTextOf(style, "valueColor"), Tr("common.default"), Tr("layouts.useTheLayoutsDefaultValue"));
        }
    }

    form.AlignBar([this](layout_edit::AlignEdge edge) { AlignLayoutElement(edge); });

    if (!selector)
    {
        BuildLayoutControlMediaSections(form, ref, kind);
    }

    form.EndGroup();
    form.Action(Tr("layouts.removeFromLayout"), [this] { DeleteLayoutElement(); }, true);
}

void Shell::BuildLayoutLabelProperties(LayoutForm& form, const json& label)
{
    const auto ref = mLayoutEditor->selected;
    const LayoutFieldOwner owner{ref, {}};

    if (form.Group(Tr("common.textLabel")))
    {
        LayoutForm::TextField text;
        text.label = Tr("layouts.text");
        text.key = owner.Key("text");
        text.read = TextOf(owner, "text");
        text.write = SetTextOf(owner, "text");
        text.blank = Tr("common.label");
        form.TextRow(text);
        AddLayoutPositionRows(form, ref);
    }

    form.AlignBar([this](layout_edit::AlignEdge edge) { AlignLayoutElement(edge); });

    if (form.Group(Tr("common.style")))
    {
        form.FontRow(Tr("layouts.font"), owner.Key("fontFamily"), TextOf(owner, "fontFamily"),
                     SetTextOf(owner, "fontFamily"), Tr("common.default"), Tr("layouts.cssFontFamilyForControl"));
        form.Number(NumberFieldOf(Tr("layouts.fontSize"), owner, "fontSize", {4.0, 200.0, 14.0, 1.0, false}));

        // Older layouts store the weight as a number.
        const double heavy = JsonNumber(label, "fontWeight", 400.0);
        const auto weight = JsonText(label, "fontWeight", heavy >= 700.0 ? "bold" : heavy >= 600.0 ? "600" : "normal");
        form.Choice(Tr("layouts.weight"),
                    {{"normal", Tr("layouts.normal")}, {"600", Tr("layouts.semibold")}, {"bold", Tr("layouts.bold")}},
                    weight, PutTextOf(owner, "fontWeight"));
        form.Colour(Tr("layouts.color"), owner.Key("color"), TextOf(owner, "color", "#ffffff"),
                    SetTextOf(owner, "color"));
        form.Choice(Tr("layouts.align"),
                    {{"left", Tr("common.left")}, {"center", Tr("layouts.center")}, {"right", Tr("common.right")}},
                    JsonText(label, "textAlign", "left"), PutTextOf(owner, "textAlign"));
    }

    form.EndGroup();
    form.Action(Tr("layouts.deleteLabel"), [this] { DeleteLayoutElement(); }, true);
}

void Shell::BuildLayoutOverlayProperties(LayoutForm& form, const json& overlay)
{
    const auto ref = mLayoutEditor->selected;
    const LayoutFieldOwner owner{ref, {}};
    const auto style = owner.Inner("style");
    const auto& now = JsonObject(overlay, "style");

    if (form.Group(Tr("layouts.rectangle2")))
    {
        form.Choice(Tr("layouts.visible"),
                    {{"always", Tr("layouts.always")},
                     {"enabled", Tr("layouts.whenEnabled")},
                     {"bypassed", Tr("layouts.whenBypassed")}},
                    JsonText(now, "visibilityMode", "always"), PutTextOf(style, "visibilityMode"));
        form.Toggle(Tr("layouts.onClick"), JsonFlag(now, "toggleBypassOnClick", false),
                    PutFlagOf(style, "toggleBypassOnClick"), {}, Tr("layouts.toggleBypass"));
        AddLayoutPositionRows(form, ref);
        const auto side = [ref, owner](bool isWidth) {
            LayoutForm::NumberField field;
            field.label = isWidth ? "W" : "H";
            field.key = owner.Key(isWidth ? "width" : "height");
            field.read = [ref, isWidth](const json& d) -> std::optional<double> {
                const auto size = layout_edit::SizeOf(d, ref);
                return size ? std::optional<double>(isWidth ? size->width : size->height) : std::nullopt;
            };
            field.write = [ref, isWidth](json& d, std::optional<double> v) {
                const auto size = layout_edit::SizeOf(d, ref);
                return v && size &&
                       layout_edit::SetSize(d, ref, isWidth ? *v : size->width, isWidth ? size->height : *v);
            };
            return field;
        };
        form.Numbers(side(true), side(false));
    }

    form.AlignBar([this](layout_edit::AlignEdge edge) { AlignLayoutElement(edge); });

    if (form.Group(Tr("layouts.appearance")))
    {
        form.Colour(Tr("layouts.fill"), style.Key("backgroundColor"), TextOf(style, "backgroundColor", "#000000"),
                    SetTextOf(style, "backgroundColor"));
        form.Percent(NumberFieldOf(Tr("layouts.fillOpacity"), style, "backgroundOpacity", Percentage(0.25)), 0.0,
                     100.0);
        form.Colour(Tr("layouts.border"), style.Key("borderColor"), TextOf(style, "borderColor", "#ffffff"),
                    SetTextOf(style, "borderColor"));
        form.Number(NumberFieldOf(Tr("layouts.borderWidth"), style, "borderWidth", {0.0, 40.0, 1.0, 1.0, false}));
        form.Number(NumberFieldOf(Tr("layouts.radius"), style, "borderRadius", {0.0, 500.0, 0.0, 1.0, false}));
    }

    if (form.Group(Tr("common.image")))
    {
        const auto image = JsonText(now, "imageId");
        form.Image(Tr("common.image"), "background", image, [style](json& draft, const std::string& picked) {
            auto* s = style.Edit(draft);

            if (s == nullptr)
            {
                return false;
            }

            if (picked.empty())
            {
                s->erase("imageId");
                s->erase("imageFit");
                return true;
            }

            // The first picture takes the place of the fill and the border.
            if (JsonText(*s, "imageId").empty())
            {
                (*s)["backgroundOpacity"] = 0.0;
                (*s)["borderWidth"] = 0.0;
            }

            (*s)["imageId"] = picked;
            return true;
        });

        if (!image.empty())
        {
            form.Choice(Tr("layouts.fit"),
                        {{"contain", Tr("layouts.contain")},
                         {"cover", Tr("layouts.cover")},
                         {"stretch", Tr("layouts.stretch")}},
                        JsonText(now, "imageFit", "contain"), SetTextOf(style, "imageFit", "contain"));
        }
    }

    form.EndGroup();
    form.Action(Tr("layouts.deleteRectangle"), [this] { DeleteLayoutElement(); }, true);
}
} // namespace nanoq::ui
