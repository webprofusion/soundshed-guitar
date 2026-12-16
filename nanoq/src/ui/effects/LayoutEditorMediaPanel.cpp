// The layout designer's media and shadow property sections (core/ui/ts/layoutDesigner/:
// controlImageProperties.ts, switchProperties.ts, shadowProperties.ts, layoutAssets.ts).

#include "config/AppConfig.generated.h"
#include "ui/effects/LayoutEditor.h"

#include "ui/UiText.h"
#include "ui/shell/Shell.h"
#include "uiclient/EffectLayouts.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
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

std::string StringAt(const json& obj, const char* key, const std::string& fallback = {})
{
    return obj.is_object() && obj.contains(key) && obj[key].is_string() ? obj[key].get<std::string>() : fallback;
}

std::optional<double> OptNumberAt(const json& obj, const char* key)
{
    return obj.is_object() && obj.contains(key) && obj[key].is_number() ? std::optional<double>(obj[key].get<double>())
                                                                        : std::nullopt;
}

json& StyleOf(json& control)
{
    auto& style = control["style"];

    if (!style.is_object())
    {
        style = json::object();
    }

    return style;
}

/// Shared panel row builders wired through Shell callbacks (keeps Shell's internals private).
struct MediaForm
{
    const Theme& theme;
    Icons& icons;
    std::vector<Ptr>& rows;
    float innerWidth;
    std::function<void(const std::string& key, const std::function<bool(json&)>& edit, bool structural)> editDraft;
    std::function<void(el::rect anchor, std::vector<MenuItem> items, float width)> openDropdown;
    std::function<Ptr(const std::string& label, const std::string& purpose, const std::string& currentId,
                      std::function<void(const std::string&)> onPick, bool allowClear)>
        buildImageRow;

    void Heading(const std::string& title, float top = 12.0f)
    {
        auto t = std::make_shared<Text>(theme, Upper(title), 9.5f, Weight::SemiBold);
        t->Colour(theme.ModalTextSecondary()).Tracking(0.1f).AccessHeading(3);
        rows.push_back(VGap(top));
        rows.push_back(FixedHeight(16, Middle(t)));
        rows.push_back(VGap(4));
    }

    void Line(const std::string& label, Ptr control)
    {
        auto l = std::make_shared<Text>(theme, label, 11.0f);
        l->Colour(theme.ModalTextSecondary());
        rows.push_back(FixedHeight(kRow, Row({FixedWidth(kLabelWidth, Middle(l)), Stretch(Middle(control))})));
        rows.push_back(VGap(4));
    }

    Ptr Boxed(Ptr field)
    {
        return FixedHeight(26,
                           Over(PadXY(8, 0, Middle(field)), el::share(Surface(theme.Input(), theme.Border(), 5.0f))));
    }

    void Number(const std::string& label, std::optional<double> value, const std::string& key,
                std::function<bool(json&, std::optional<double>)> apply, const std::string& hint = {})
    {
        auto [element, box] = el::input_box(hint, Font(Weight::Regular).size(12.0f), 1.0f);
        box->set_text(value ? NumberText(*value) : std::string());
        box->on_text = [editDraft = editDraft, key, apply](std::string_view typed) {
            const std::string s(typed);
            const auto v = ParseNumber(s);

            if (!v && s.find_first_not_of(" ") != std::string::npos)
            {
                return;
            }

            editDraft(key, [&](json& draft) { return apply(draft, v); }, false);
        };
        Line(label, Boxed(Labelled(label, el::share(std::move(element)))));
    }

    void Choice(const std::string& label, const std::vector<std::pair<std::string, std::string>>& options,
                const std::string& current, std::function<bool(json&, const std::string&)> apply)
    {
        std::string shown = current;

        for (const auto& [val, name] : options)
        {
            if (val == current)
            {
                shown = name;
            }
        }

        auto field = std::make_shared<SelectField>(theme, icons, shown, false, false);
        field->AccessName(label);
        field->onClick = [editDraft = editDraft, openDropdown = openDropdown, options, current, apply,
                          weak = std::weak_ptr<SelectField>(field)] {
            const auto self = weak.lock();

            if (!self)
            {
                return;
            }

            std::vector<MenuItem> items;

            for (const auto& [val, name] : options)
            {
                MenuItem item;
                item.label = name;
                item.selected = (val == current);
                item.onChoose = [editDraft, apply, val] {
                    editDraft({}, [&](json& draft) { return apply(draft, val); }, true);
                };
                items.push_back(std::move(item));
            }

            openDropdown(self->Bounds(), std::move(items), std::max(180.0f, self->Bounds().width()));
        };
        Line(label, FixedHeight(26, field));
    }

    void Toggle(const std::string& label, bool on, std::function<bool(json&, bool)> apply)
    {
        auto sw = std::make_shared<MiniSwitch>(theme, on);
        sw->AccessName(label);
        sw->onClick = [editDraft = editDraft, on, apply] {
            editDraft({}, [&](json& draft) { return apply(draft, !on); }, true);
        };
        Line(label, Row({Middle(sw), Stretch()}));
    }

    void ImageRow(const std::string& label, const std::string& purpose, const std::string& currentId,
                  std::function<void(const std::string&)> onPick, bool allowClear = true)
    {
        rows.push_back(buildImageRow(label, purpose, currentId, std::move(onPick), allowClear));
        rows.push_back(VGap(4));
    }
};

/// Renders the shared knobImage rows for either layout.knobImage or control.style.knobImage.
void AppendKnobImageRows(MediaForm& form, const json& owner, const std::string& keyPrefix, const std::string& noneLabel,
                         const std::map<std::string, LayoutImageRef>& images, std::function<json*(json&)> resolveOwner)
{
    const bool hasKnob = owner.is_object() && owner.contains("knobImage") && owner["knobImage"].is_object();
    const json& ki = hasKnob ? owner["knobImage"] : json::object();
    const std::string mode = hasKnob ? StringAt(ki, "mode") : std::string();

    form.Choice(Tr("layouts.imageKnob"),
                {{"", noneLabel}, {"rotate", Tr("layouts.turningFace")}, {"filmstrip", Tr("layouts.filmstrip")}}, mode,
                [resolveOwner, &images](json& draft, const std::string& v) {
                    auto* target = resolveOwner(draft);

                    if (target == nullptr)
                    {
                        return false;
                    }

                    layout_edit::SetKnobImageMode(*target, v, images);
                    return true;
                });

    if (!hasKnob)
    {
        return;
    }

    form.ImageRow(mode == "filmstrip" ? Tr("layouts.framesImage") : Tr("layouts.faceImage"), "knob",
                  StringAt(ki, "imageId"),
                  [editDraft = form.editDraft, resolveOwner, &images](const std::string& picked) {
                      editDraft(
                          {},
                          [&](json& draft) {
                              auto* target = resolveOwner(draft);

                              if (target == nullptr)
                              {
                                  return false;
                              }

                              layout_edit::SetKnobImageId(*target, picked, images);
                              return true;
                          },
                          true);
                  });

    const auto setKnobInt = [resolveOwner](const char* field, double minV, double maxV) {
        return [resolveOwner, field, minV, maxV](json& draft, std::optional<double> v) {
            auto* target = resolveOwner(draft);

            if (target == nullptr || !target->contains("knobImage") || !(*target)["knobImage"].is_object())
            {
                return false;
            }

            auto& k = (*target)["knobImage"];

            if (v)
            {
                k[field] = static_cast<int>(std::round(std::clamp(*v, minV, maxV)));
            }
            else
            {
                k.erase(field);
            }

            return true;
        };
    };

    if (mode == "filmstrip")
    {
        form.Number(Tr("layouts.frames"), OptNumberAt(ki, "frames"), keyPrefix + "frames",
                    setKnobInt("frames", 2.0, 1024.0), "64");
        form.Number(Tr("layouts.columns"), OptNumberAt(ki, "columns"), keyPrefix + "cols",
                    setKnobInt("columns", 1.0, 1024.0), "1");
    }
    else
    {
        form.Number(Tr("layouts.minAngle"), OptNumberAt(ki, "minAngle"), keyPrefix + "minA",
                    setKnobInt("minAngle", -360.0, 360.0), "-135");
        form.Number(Tr("layouts.maxAngle"), OptNumberAt(ki, "maxAngle"), keyPrefix + "maxA",
                    setKnobInt("maxAngle", -360.0, 360.0), "135");
        form.Toggle(Tr("layouts.clipCircle"), ki.value("clip", true), [resolveOwner](json& draft, bool on) {
            auto* target = resolveOwner(draft);

            if (target == nullptr || !target->contains("knobImage") || !(*target)["knobImage"].is_object())
            {
                return false;
            }

            if (on)
            {
                (*target)["knobImage"].erase("clip");
            }
            else
            {
                (*target)["knobImage"]["clip"] = false;
            }

            return true;
        });
    }

    const auto setExtraImage = [editDraft = form.editDraft, resolveOwner](const char* field) {
        return [editDraft, resolveOwner, field](const std::string& picked) {
            editDraft(
                {},
                [&](json& draft) {
                    auto* target = resolveOwner(draft);

                    if (target == nullptr || !target->contains("knobImage") || !(*target)["knobImage"].is_object())
                    {
                        return false;
                    }

                    if (picked.empty())
                    {
                        (*target)["knobImage"].erase(field);
                    }
                    else
                    {
                        (*target)["knobImage"][field] = picked;
                    }

                    return true;
                },
                true);
        };
    };

    form.ImageRow(Tr("layouts.baseImage"), "knob", StringAt(ki, "baseImageId"), setExtraImage("baseImageId"));
    form.ImageRow(Tr("layouts.glareImage"), "knob", StringAt(ki, "glareImageId"), setExtraImage("glareImageId"));
}
} // namespace

void Shell::BuildLayoutCanvasMediaSections(std::vector<Ptr>& rows)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    const auto& d = st->draft;
    const float inner = std::max(120.0f, st->panelWidth - 24.0f);
    MediaForm form{mTheme,
                   mIcons,
                   rows,
                   inner,
                   [this](const std::string& key, const std::function<bool(json&)>& edit, bool structural) {
                       EditLayoutDraft(key, edit, structural);
                   },
                   [this](el::rect anchor, std::vector<MenuItem> items, float width) {
                       OpenDropdown(anchor, std::move(items), width);
                   },
                   [this](const std::string& label, const std::string& purpose, const std::string& currentId,
                          std::function<void(const std::string&)> onPick, bool allowClear) {
                       return BuildLayoutImagePickerRow(label, purpose, currentId, std::move(onPick), allowClear);
                   }};
    const auto& images = mState.layouts.images;

    // ── Knobs (layout-wide default knobImage) ──
    form.Heading(Tr("layouts.knobs"));
    AppendKnobImageRows(form, d, "layout:knob:", Tr("common.standard"), images, [](json& draft) { return &draft; });

    // ── Switches (layout-wide switchImage) ──
    form.Heading(Tr("layouts.switches"));
    const bool hasSw = d.contains("switchImage") && d["switchImage"].is_object();
    const json& sw = hasSw ? d["switchImage"] : json::object();
    const bool hasSwStrip = sw.contains("strip") && sw["strip"].is_object();
    const json& swStrip = hasSwStrip ? sw["strip"] : json::object();

    const auto pickSwitchField = [this](const std::string& field) {
        return [this, field](const std::string& picked) {
            EditLayoutDraft(
                {},
                [&](json& draft) {
                    layout_edit::SetSwitchImageField(draft, "switchImage", field, picked, mState.layouts.images, 2);
                    return true;
                },
                true);
        };
    };

    form.ImageRow(Tr("layouts.offImage"), "switch", StringAt(sw, "offImageId"), pickSwitchField("offImageId"));
    form.ImageRow(Tr("layouts.onImage"), "switch", StringAt(sw, "onImageId"), pickSwitchField("onImageId"));
    form.ImageRow(Tr("layouts.switchStrip"), "switch", StringAt(swStrip, "imageId"), pickSwitchField("strip"));

    if (hasSwStrip)
    {
        form.Number(
            Tr("layouts.stripFrames"), OptNumberAt(swStrip, "frames"), "layout:sw:frames",
            [this](json& draft, std::optional<double> v) {
                layout_edit::SetSwitchStripFrames(draft, "switchImage", v ? static_cast<int>(std::round(*v)) : 2,
                                                  mState.layouts.images);
                return true;
            },
            "2");
    }

    if (hasSw)
    {
        const auto setSwDim = [](const char* field) {
            return [field](json& draft, std::optional<double> v) {
                if (!draft.contains("switchImage") || !draft["switchImage"].is_object())
                {
                    return false;
                }

                if (v)
                {
                    draft["switchImage"][field] = std::round(std::clamp(*v, 8.0, 512.0));
                }
                else
                {
                    draft["switchImage"].erase(field);
                }

                return true;
            };
        };
        form.Number(Tr("layouts.width"), OptNumberAt(sw, "width"), "layout:sw:w", setSwDim("width"), "36");
        form.Number(Tr("layouts.height"), OptNumberAt(sw, "height"), "layout:sw:h", setSwDim("height"),
                    Tr("common.auto"));
    }

    // ── Shadows (layout.controlShadow) ──
    form.Heading(Tr("layouts.shadows"));
    const bool hasShadow = d.contains("controlShadow") && d["controlShadow"].is_object();
    form.Toggle(Tr("layouts.castShadows"), hasShadow, [](json& draft, bool on) {
        layout_edit::SetControlShadowEnabled(draft, on);
        return true;
    });

    if (hasShadow)
    {
        const json& sh = d["controlShadow"];
        const int angle = static_cast<int>(std::round(sh.value("angle", 315.0)));
        std::vector<std::pair<std::string, std::string>> directions = {
            {"0", Tr("layouts.top")},           {"45", Tr("layouts.topRight")}, {"90", Tr("common.right")},
            {"135", Tr("layouts.bottomRight")}, {"180", Tr("layouts.bottom")},  {"225", Tr("layouts.bottomLeft")},
            {"270", Tr("common.left")},         {"315", Tr("layouts.topLeft")},
        };
        const std::string angleKey = std::to_string(((angle % 360) + 360) % 360);
        const bool knownAngle =
            std::any_of(directions.begin(), directions.end(), [&](const auto& p) { return p.first == angleKey; });

        if (!knownAngle)
        {
            directions.push_back({angleKey, angleKey + "\xC2\xB0"});
        }

        form.Choice(Tr("layouts.lightFrom"), directions, angleKey, [](json& draft, const std::string& v) {
            if (const auto n = ParseNumber(v))
            {
                layout_edit::SetControlShadowField(draft, "angle", *n);
                return true;
            }

            return false;
        });
        form.Number(
            Tr("layouts.lightHeight2"), sh.value("elevation", 45.0), "layout:sh:elev",
            [](json& draft, std::optional<double> v) {
                if (!v)
                {
                    return false;
                }

                layout_edit::SetControlShadowField(draft, "elevation", *v);
                return true;
            },
            "45");
        form.Number(
            Tr("layouts.softness2"), sh.value("softness", 0.4) * 100.0, "layout:sh:soft",
            [](json& draft, std::optional<double> v) {
                if (!v)
                {
                    return false;
                }

                layout_edit::SetControlShadowField(draft, "softness", *v / 100.0);
                return true;
            },
            "40");
        form.Number(
            Tr("layouts.darkness2"), sh.value("opacity", 0.5) * 100.0, "layout:sh:opac",
            [](json& draft, std::optional<double> v) {
                if (!v)
                {
                    return false;
                }

                layout_edit::SetControlShadowField(draft, "opacity", *v / 100.0);
                return true;
            },
            "50");
    }

    // ── Images in this Layout (layoutAssets.ts) ──
    const auto assets = layout_edit::CollectLayoutAssets(d, images);

    if (!assets.empty())
    {
        form.Heading(Tr("layouts.imagesInThisLayout"));

        for (const auto& asset : assets)
        {
            const auto imgIt = images.find(asset.imageId);
            const LayoutImageRef* img = imgIt != images.end() ? &imgIt->second : nullptr;
            const std::string title = (img != nullptr && !img->fileName.empty()) ? img->fileName : asset.imageId;

            auto nameLbl = std::make_shared<Text>(mTheme, title, 11.5f, Weight::Medium);
            rows.push_back(FixedHeight(18.0f, Middle(nameLbl)));

            if (img != nullptr)
            {
                std::string facts;

                if (img->width > 0 && img->height > 0)
                {
                    char dims[32];
                    std::snprintf(dims, sizeof(dims), "%d\xC3\x97%d", img->width, img->height);
                    facts = dims;
                }

                if (img->bytes > 0)
                {
                    facts += (facts.empty() ? "" : " \xC2\xB7 ") + layout_edit::FormatByteSize(img->bytes);
                }

                if (asset.decodedBytes > 0)
                {
                    facts += (facts.empty() ? "" : " \xC2\xB7 ") + layout_edit::FormatByteSize(asset.decodedBytes) +
                             " decoded";
                }

                if (!img->renditions.empty())
                {
                    facts += " \xC2\xB7 " + std::to_string(img->renditions.size()) +
                             (img->renditions.size() == 1 ? " copy" : " copies");
                }

                if (!facts.empty())
                {
                    auto fl = std::make_shared<Text>(mTheme, facts, 10.0f);
                    fl->Colour(mTheme.ModalTextMuted());
                    rows.push_back(FixedHeight(15.0f, Middle(fl)));
                }
            }

            std::string usesLine;

            for (std::size_t i = 0; i < asset.uses.size(); ++i)
            {
                if (i > 0)
                {
                    usesLine += ", ";
                }

                usesLine += asset.uses[i];
            }

            if (!usesLine.empty())
            {
                auto ul = std::make_shared<Paragraph>(mTheme, usesLine, inner, 10.0f);
                ul->Colour(mTheme.ModalTextSecondary());
                rows.push_back(FixedHeight(std::max(14.0f, ul->Height()), ul));
            }

            for (const auto& warn : asset.warnings)
            {
                auto wl = std::make_shared<Paragraph>(mTheme, warn, inner, 10.0f);
                wl->Colour(mTheme.Warning());
                rows.push_back(VGap(2));
                rows.push_back(FixedHeight(std::max(14.0f, wl->Height()), wl));
            }

            rows.push_back(VGap(4));
            form.ImageRow(
                Tr("common.replace2"), "background", asset.imageId,
                [this, fromId = asset.imageId](const std::string& toId) {
                    if (toId.empty() || toId == fromId)
                    {
                        return;
                    }

                    EditLayoutDraft(
                        {}, [&](json& draft) { return layout_edit::ReplaceImageId(draft, fromId, toId) > 0; }, true);
                },
                false);

            if (img != nullptr && !img->factory)
            {
                std::vector<std::pair<std::string, std::string>> licOptions = {{"", Tr("layouts.notSet")}};

                for (const auto& opt : guitarfx::licences::kImageLicences)
                {
                    licOptions.emplace_back(opt.id, opt.label);
                }

                std::string licShown = Tr("layouts.notSet");

                for (const auto& [id, lbl] : licOptions)
                {
                    if (id == img->license)
                    {
                        licShown = lbl;
                    }
                }

                auto licField = std::make_shared<SelectField>(mTheme, mIcons, licShown, false, false);
                licField->AccessName(Tr("layouts.licenceFor", {{"title", title}}));
                licField->onClick = [this, imageId = asset.imageId, licOptions, currentLic = img->license,
                                     weak = std::weak_ptr<SelectField>(licField)] {
                    const auto self = weak.lock();

                    if (!self)
                    {
                        return;
                    }

                    std::vector<MenuItem> items;

                    for (const auto& [val, name] : licOptions)
                    {
                        MenuItem mi;
                        mi.label = name;
                        mi.selected = (val == currentLic);
                        mi.onChoose = [this, imageId, val] {
                            const auto it = mState.layouts.images.find(imageId);
                            const std::string curCredit = it != mState.layouts.images.end() ? it->second.credit : "";
                            mSession.Commands().SetLayoutImageCredit(imageId, val, curCredit);

                            if (mLayoutEditor)
                            {
                                mLayoutEditor->panelDirty = true;
                            }
                        };
                        items.push_back(std::move(mi));
                    }

                    OpenDropdown(self->Bounds(), std::move(items), std::max(180.0f, self->Bounds().width()));
                };
                form.Line(Tr("layouts.licence"), FixedHeight(26, licField));

                auto [creditEl, creditBox] =
                    el::input_box(Tr("layouts.authorSource"), Font(Weight::Regular).size(12.0f), 1.0f);
                creditBox->set_text(img->credit);
                creditBox->on_enter = [this, imageId = asset.imageId](std::string_view typed) {
                    const auto it = mState.layouts.images.find(imageId);
                    const std::string curLic = it != mState.layouts.images.end() ? it->second.license : "";
                    mSession.Commands().SetLayoutImageCredit(imageId, curLic,
                                                             layout_edit::CleanCredit(std::string(typed)));
                    return true;
                };
                creditBox->on_text = [this, imageId = asset.imageId](std::string_view typed) {
                    const auto it = mState.layouts.images.find(imageId);
                    const std::string curLic = it != mState.layouts.images.end() ? it->second.license : "";
                    mSession.Commands().SetLayoutImageCredit(imageId, curLic,
                                                             layout_edit::CleanCredit(std::string(typed)));
                };
                form.Line(Tr("layouts.credit"),
                          form.Boxed(Labelled(Tr("layouts.credit"), el::share(std::move(creditEl)))));
            }

            rows.push_back(VGap(6));
        }
    }
}

void Shell::BuildLayoutControlMediaSections(const json& control, std::vector<Ptr>& rows)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    const std::string key = StringAt(control, "paramKey");
    const bool slot = StringAt(control, "bindingType") == "resource" || key.rfind("__resource__:", 0) == 0;

    if (slot)
    {
        return;
    }

    const auto& style = control.contains("style") && control["style"].is_object() ? control["style"] : json::object();
    const std::string type = StringAt(control, "type", "knob");
    const std::string fieldKey = "ctrl:" + key + ":";
    const float inner = std::max(120.0f, st->panelWidth - 24.0f);
    MediaForm form{mTheme,
                   mIcons,
                   rows,
                   inner,
                   [this](const std::string& k, const std::function<bool(json&)>& edit, bool structural) {
                       EditLayoutDraft(k, edit, structural);
                   },
                   [this](el::rect anchor, std::vector<MenuItem> items, float width) {
                       OpenDropdown(anchor, std::move(items), width);
                   },
                   [this](const std::string& label, const std::string& purpose, const std::string& currentId,
                          std::function<void(const std::string&)> onPick, bool allowClear) {
                       return BuildLayoutImagePickerRow(label, purpose, currentId, std::move(onPick), allowClear);
                   }};
    const auto& images = mState.layouts.images;

    const auto resolveStyle = [key](json& draft) -> json* {
        auto* target = layout_edit::Find(draft, Ref::Control(key));
        return target != nullptr ? &StyleOf(*target) : nullptr;
    };

    form.Heading(Tr("layouts.imageSize"));

    if (type == "toggle")
    {
        const auto setToggleDim = [resolveStyle](const char* field) {
            return [resolveStyle, field](json& draft, std::optional<double> v) {
                auto* s = resolveStyle(draft);

                if (s == nullptr)
                {
                    return false;
                }

                if (v)
                {
                    (*s)[field] = std::round(std::clamp(*v, 8.0, 512.0));
                }
                else
                {
                    s->erase(field);
                }

                return true;
            };
        };
        form.Number(Tr("layouts.width"), OptNumberAt(style, "toggleWidth"), fieldKey + "tw",
                    setToggleDim("toggleWidth"), "36");
        form.Number(Tr("layouts.height"), OptNumberAt(style, "toggleHeight"), fieldKey + "th",
                    setToggleDim("toggleHeight"), "20");

        const json& ti =
            style.contains("toggleImage") && style["toggleImage"].is_object() ? style["toggleImage"] : json::object();
        const bool hasStrip = ti.contains("strip") && ti["strip"].is_object();
        const json& strip = hasStrip ? ti["strip"] : json::object();

        const auto pickToggleField = [this, resolveStyle](const std::string& field) {
            return [this, resolveStyle, field](const std::string& picked) {
                EditLayoutDraft(
                    {},
                    [&](json& draft) {
                        auto* s = resolveStyle(draft);

                        if (s == nullptr)
                        {
                            return false;
                        }

                        layout_edit::SetSwitchImageField(*s, "toggleImage", field, picked, mState.layouts.images, 2);
                        return true;
                    },
                    true);
            };
        };

        form.ImageRow(Tr("layouts.offImage"), "switch", StringAt(ti, "offImageId"), pickToggleField("offImageId"));
        form.ImageRow(Tr("layouts.onImage"), "switch", StringAt(ti, "onImageId"), pickToggleField("onImageId"));
        form.ImageRow(Tr("layouts.switchStrip"), "switch", StringAt(strip, "imageId"), pickToggleField("strip"));

        if (hasStrip)
        {
            form.Number(
                Tr("layouts.stripFrames"), OptNumberAt(strip, "frames"), fieldKey + "tframes",
                [this, resolveStyle](json& draft, std::optional<double> v) {
                    auto* s = resolveStyle(draft);

                    if (s == nullptr)
                    {
                        return false;
                    }

                    layout_edit::SetSwitchStripFrames(*s, "toggleImage", v ? static_cast<int>(std::round(*v)) : 2,
                                                      mState.layouts.images);
                    return true;
                },
                "2");
        }
    }
    else if (type == "slider")
    {
        form.Number(
            Tr("common.length"), OptNumberAt(style, "sliderLength"), fieldKey + "slen",
            [resolveStyle](json& draft, std::optional<double> v) {
                auto* s = resolveStyle(draft);

                if (s == nullptr)
                {
                    return false;
                }

                if (v)
                {
                    (*s)["sliderLength"] = std::round(std::clamp(*v, 24.0, 2048.0));
                }
                else
                {
                    s->erase("sliderLength");
                }

                return true;
            },
            "80");

        const json& si =
            style.contains("sliderImage") && style["sliderImage"].is_object() ? style["sliderImage"] : json::object();
        const bool hasStrip = si.contains("strip") && si["strip"].is_object();
        const json& strip = hasStrip ? si["strip"] : json::object();

        const auto pickSliderField = [this, resolveStyle](const std::string& field) {
            return [this, resolveStyle, field](const std::string& picked) {
                EditLayoutDraft(
                    {},
                    [&](json& draft) {
                        auto* s = resolveStyle(draft);

                        if (s == nullptr)
                        {
                            return false;
                        }

                        layout_edit::SetSliderImageField(*s, field, picked, mState.layouts.images, 64);
                        return true;
                    },
                    true);
            };
        };

        form.ImageRow(Tr("layouts.trackImage"), "general", StringAt(si, "trackImageId"),
                      pickSliderField("trackImageId"));
        form.ImageRow(Tr("layouts.thumbImage"), "general", StringAt(si, "thumbImageId"),
                      pickSliderField("thumbImageId"));
        form.ImageRow(Tr("layouts.sliderStrip"), "general", StringAt(strip, "imageId"), pickSliderField("strip"));

        if (hasStrip)
        {
            form.Number(
                Tr("layouts.stripFrames"), OptNumberAt(strip, "frames"), fieldKey + "sframes",
                [this, resolveStyle](json& draft, std::optional<double> v) {
                    auto* s = resolveStyle(draft);

                    if (s == nullptr)
                    {
                        return false;
                    }

                    layout_edit::SetSliderStripFrames(*s, v ? static_cast<int>(std::round(*v)) : 64,
                                                      mState.layouts.images);
                    return true;
                },
                "64");
        }
    }
    else
    {
        form.Number(
            Tr("layouts.diameter"), OptNumberAt(style, "knobDiameter"), fieldKey + "diam",
            [resolveStyle](json& draft, std::optional<double> v) {
                auto* s = resolveStyle(draft);

                if (s == nullptr)
                {
                    return false;
                }

                if (v)
                {
                    (*s)["knobDiameter"] = std::round(std::clamp(*v, 16.0, 512.0));
                }
                else
                {
                    s->erase("knobDiameter");
                }

                return true;
            },
            "38");

        if (StringAt(style, "knobStyle") == "custom")
        {
            form.ImageRow(Tr("layouts.customFace"), "knob", StringAt(style, "knobImageId"),
                          [this, resolveStyle](const std::string& picked) {
                              EditLayoutDraft(
                                  {},
                                  [&](json& draft) {
                                      auto* s = resolveStyle(draft);

                                      if (s == nullptr)
                                      {
                                          return false;
                                      }

                                      if (picked.empty())
                                      {
                                          s->erase("knobImageId");
                                      }
                                      else
                                      {
                                          (*s)["knobImageId"] = picked;
                                      }

                                      return true;
                                  },
                                  true);
                          });
        }

        const bool layoutHasKnob = st->draft.contains("knobImage") && st->draft["knobImage"].is_object();
        AppendKnobImageRows(form, style,
                            fieldKey + "ki:", layoutHasKnob ? Tr("layouts.layoutsKnob") : Tr("common.none"), images,
                            resolveStyle);
    }

    // ── Per-control shadow opt-out (knobs & toggles when layout.controlShadow is enabled) ──
    if ((type == "knob" || type == "toggle") && st->draft.contains("controlShadow") &&
        st->draft["controlShadow"].is_object())
    {
        form.Heading(Tr("common.shadow"));
        form.Toggle(Tr("layouts.castShadow"), style.value("castShadow", true), [key](json& draft, bool on) {
            layout_edit::SetControlCastShadow(draft, key, on);
            return true;
        });
    }
}
} // namespace nanoq::ui
