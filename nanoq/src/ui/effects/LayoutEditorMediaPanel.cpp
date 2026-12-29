// The layout designer's pictures and shadows (LayoutEditor.h): the ones every knob, switch and
// slider of the layout is drawn from, the ones a control sets for itself, and the list of every
// image the layout uses, as the web UI's layoutDesigner/controlImageProperties.ts,
// switchProperties.ts, shadowProperties.ts and layoutAssets.ts.

#include "ui/effects/LayoutEditorForm.h"

#include "config/AppConfig.generated.h"
#include "ui/UiText.h"
#include "uiclient/EffectLayouts.h"

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Ref;
using json = nlohmann::json;
using LibraryImages = std::map<std::string, LayoutImageRef>;

namespace
{
/// Edits `owner`'s object with one of the shared client's functions for pictures.
WriteText EditImages(const LayoutFieldOwner& owner, std::function<void(json& object, const std::string& value)> edit)
{
    return [owner, edit = std::move(edit)](json& layout, const std::string& value) {
        auto* object = owner.Edit(layout);

        if (object != nullptr)
        {
            edit(*object, value);
        }

        return object != nullptr;
    };
}

/// How many pictures a strip holds; `unset` when the layout does not say.
LayoutForm::NumberField StripFrames(const LayoutFieldOwner& strip, int unset, const std::string& tooltip,
                                    std::function<void(json& layout, int frames)> set)
{
    auto field = NumberFieldOf(Tr("layouts.stripFrames"), strip, "frames", {2.0, 1024.0, std::nullopt},
                               std::to_string(unset), tooltip);
    field.write = [set = std::move(set), unset](json& layout, std::optional<double> v) {
        set(layout, v ? static_cast<int>(std::clamp(std::round(*v), 2.0, 1024.0)) : unset);
        return true;
    };
    return field;
}

/// The rows of a `knobImage`, the whole layout's or one knob's.
void AddKnobImageRows(LayoutForm& form, const LayoutFieldOwner& owner, const std::string& none,
                      const LibraryImages& images)
{
    const auto& layout = form.Host().layout();
    const auto knob = owner.Inner("knobImage");
    const auto& now = knob.In(layout);
    const auto mode = JsonText(now, "mode");
    form.Choice(
        Tr("layouts.imageKnob"),
        {{"", none}, {"rotate", Tr("layouts.turningFace")}, {"filmstrip", Tr("layouts.filmstrip")}}, mode,
        EditImages(owner, [&images](json& o, const std::string& v) { layout_edit::SetKnobImageMode(o, v, images); }),
        Tr("layouts.drawTheKnobFromImages"));

    if (mode.empty())
    {
        return;
    }

    const bool strip = mode == "filmstrip";
    form.Image(
        strip ? Tr("layouts.framesImage") : Tr("layouts.faceImage"), "knob", JsonText(now, "imageId"),
        EditImages(owner, [&images](json& o, const std::string& v) { layout_edit::SetKnobImageId(o, v, images); }));

    if (strip)
    {
        form.Number(NumberFieldOf(Tr("layouts.frames"), knob, "frames", {2.0, 1024.0, std::nullopt}, "64"));
        form.Number(NumberFieldOf(Tr("layouts.columns"), knob, "columns", {1.0, 1024.0, std::nullopt}, "1"));
    }
    else
    {
        form.Number(NumberFieldOf(Tr("layouts.minAngle"), knob, "minAngle", {-360.0, 360.0, std::nullopt}, "-135"));
        form.Number(NumberFieldOf(Tr("layouts.maxAngle"), knob, "maxAngle", {-360.0, 360.0, std::nullopt}, "135"));
        form.Toggle(Tr("layouts.clipCircle"), JsonFlag(now, "clip", true), SetFlagOf(knob, "clip", true));
    }

    form.Image(Tr("layouts.baseImage"), "knob", JsonText(now, "baseImageId"), SetTextOf(knob, "baseImageId"));
    form.Image(Tr("layouts.glareImage"), "knob", JsonText(now, "glareImageId"), SetTextOf(knob, "glareImageId"));
}

/// The off and on pictures of a switch and its strip: the layout's `switchImage`, or a toggle's own
/// `toggleImage`.
void AddSwitchImageRows(LayoutForm& form, const LayoutFieldOwner& owner, const char* key, const LibraryImages& images)
{
    const auto image = owner.Inner(key);
    const auto strip = image.Inner("strip");
    const auto& layout = form.Host().layout();
    const auto pick = [&](const char* field) {
        return EditImages(owner, [&images, key, field](json& o, const std::string& v) {
            layout_edit::SetSwitchImageField(o, key, field, v, images, 2);
        });
    };
    form.Image(Tr("layouts.offImage"), "switch", JsonText(image.In(layout), "offImageId"), pick("offImageId"));
    form.Image(Tr("layouts.onImage"), "switch", JsonText(image.In(layout), "onImageId"), pick("onImageId"));
    form.Image(Tr("layouts.switchStrip"), "switch", JsonText(strip.In(layout), "imageId"), pick("strip"));

    if (!strip.In(layout).empty())
    {
        form.Number(
            StripFrames(strip, 2, Tr("layouts.framesInTheStripOff"), [&images, owner, key](json& d, int frames) {
                if (auto* o = owner.Edit(d))
                {
                    layout_edit::SetSwitchStripFrames(*o, key, frames, images);
                }
            }));
    }
}

void AddSliderImageRows(LayoutForm& form, const LayoutFieldOwner& style, const LibraryImages& images)
{
    const auto image = style.Inner("sliderImage");
    const auto strip = image.Inner("strip");
    const auto& layout = form.Host().layout();
    const auto pick = [&](const char* field) {
        return EditImages(style, [&images, field](json& o, const std::string& v) {
            layout_edit::SetSliderImageField(o, field, v, images, 64);
        });
    };
    form.Image(Tr("layouts.trackImage"), "general", JsonText(image.In(layout), "trackImageId"), pick("trackImageId"));
    form.Image(Tr("layouts.thumbImage"), "general", JsonText(image.In(layout), "thumbImageId"), pick("thumbImageId"));
    form.Image(Tr("layouts.sliderStrip"), "general", JsonText(strip.In(layout), "imageId"), pick("strip"));

    if (!strip.In(layout).empty())
    {
        form.Number(StripFrames(strip, 64, Tr("layouts.framesInTheStripFirst"), [&images, style](json& d, int frames) {
            if (auto* o = style.Edit(d))
            {
                layout_edit::SetSliderStripFrames(*o, frames, images);
            }
        }));
    }
}

/// Where the shadows' light comes from: the eight ways round, and the layout's own if it is none.
LayoutForm::Options LightDirections(const std::string& now)
{
    LayoutForm::Options ways = {{"0", Tr("layouts.top")},      {"45", Tr("layouts.topRight")},
                                {"90", Tr("common.right")},    {"135", Tr("layouts.bottomRight")},
                                {"180", Tr("layouts.bottom")}, {"225", Tr("layouts.bottomLeft")},
                                {"270", Tr("common.left")},    {"315", Tr("layouts.topLeft")}};

    if (std::none_of(ways.begin(), ways.end(), [&](const auto& way) { return way.first == now; }))
    {
        ways.push_back({now, now + "\xC2\xB0"});
    }

    return ways;
}

void AddShadowRows(LayoutForm& form)
{
    const auto& layout = form.Host().layout();
    const LayoutFieldOwner light{{}, {"controlShadow"}};
    const auto& now = JsonObject(layout, "controlShadow");
    form.Toggle(
        Tr("layouts.castShadows"), !now.empty(),
        [](json& d, bool on) {
            layout_edit::SetControlShadowEnabled(d, on);
            return true;
        },
        Tr("layouts.knobsAndTogglesCastShadows"));

    if (now.empty())
    {
        return;
    }

    const int angle = static_cast<int>(std::round(JsonNumber(now, "angle", 315.0)));
    const auto direction = std::to_string(((angle % 360) + 360) % 360);
    form.Choice(
        Tr("layouts.lightFrom"), LightDirections(direction), direction,
        [](json& d, const std::string& v) {
            layout_edit::SetControlShadowField(d, "angle", std::atof(v.c_str()));
            return true;
        },
        Tr("layouts.whereTheLightComesFrom"));
    form.Number(NumberFieldOf(Tr("layouts.lightHeight"), light, "elevation", {15.0, 80.0, 45.0}, {},
                              Tr("layouts.howHighTheLightIs")));
    form.Number(NumberFieldOf(Tr("layouts.softness"), light, "softness", {0.0, 100.0, 40.0, 100.0}, {},
                              Tr("layouts.howBlurredTheShadowsAre")));
    form.Number(NumberFieldOf(Tr("layouts.darkness"), light, "opacity", {0.0, 100.0, 50.0, 100.0}, {},
                              Tr("layouts.howDarkTheShadowsAre")));
    form.Note(Tr("layouts.eachKnobAndToggleStands"));
}

/// What an image is: its size in pixels, on disk and in memory, and its smaller copies.
std::string ImageFacts(const LayoutImageRef& image, std::int64_t decodedBytes)
{
    std::string facts;
    const auto add = [&facts](const std::string& fact) { facts += (facts.empty() ? "" : " \xC2\xB7 ") + fact; };

    if (image.width > 0 && image.height > 0)
    {
        add(std::to_string(image.width) + "\xC3\x97" + std::to_string(image.height));
    }

    if (image.bytes > 0)
    {
        add(layout_edit::FormatByteSize(image.bytes));
    }

    if (decodedBytes > 0)
    {
        add(Tr("layouts.decoded", {{"size", layout_edit::FormatByteSize(decodedBytes)}}));
    }

    if (!image.renditions.empty())
    {
        facts += Tr("layouts.copies2", {{"count", image.renditions.size()}});
    }

    return facts;
}
} // namespace

void Shell::BuildLayoutCanvasMediaSections(LayoutForm& form)
{
    const auto& images = mState.layouts.images;
    const LayoutFieldOwner whole;
    const auto standard = JsonFlag(form.Host().layout(), "useDefaultControls", false)
                              ? std::string(Tr("layouts.theStandardControlsIncluded"))
                              : std::string();

    if (form.Group(Tr("layouts.knobs")))
    {
        form.Note(Tr("layouts.theImageEveryKnobIs", {{"isBackdrop", standard}}));
        AddKnobImageRows(form, whole, Tr("common.standard"), images);
    }

    if (form.Group(Tr("layouts.switches")))
    {
        form.Note(Tr("layouts.theSwitchEveryToggleIs", {{"isBackdrop", standard}}));
        AddSwitchImageRows(form, whole, "switchImage", images);

        if (const auto image = whole.Inner("switchImage"); !image.In(form.Host().layout()).empty())
        {
            form.Number(NumberFieldOf(Tr("layouts.width"), image, "width", {8.0, 512.0, std::nullopt}, "36",
                                      Tr("layouts.theSwitchsDrawnWidthPx")));
            form.Number(NumberFieldOf(Tr("layouts.height"), image, "height", {8.0, 512.0, std::nullopt},
                                      Tr("common.auto"), Tr("layouts.theSwitchsDrawnHeightPx")));
        }
    }

    if (form.Group(Tr("layouts.shadows")))
    {
        AddShadowRows(form);
    }
}

void Shell::BuildLayoutAssetsSection(LayoutForm& form)
{
    const auto& images = mState.layouts.images;
    const auto assets = layout_edit::CollectLayoutAssets(form.Host().layout(), images);

    if (assets.empty() || !form.Group(Tr("layouts.imagesInThisLayout")))
    {
        return;
    }

    constexpr float kThumb = 40.0f;

    for (const auto& asset : assets)
    {
        const auto found = images.find(asset.imageId);
        const auto* image = found != images.end() ? &found->second : nullptr;
        const auto title = image != nullptr && !image->fileName.empty() ? image->fileName : asset.imageId;
        auto name = std::make_shared<Text>(mTheme, title, 11.5f, Weight::Medium);
        name->Colour(mTheme.ModalText());
        auto facts = std::make_shared<Text>(
            mTheme, image != nullptr ? ImageFacts(*image, asset.decodedBytes) : std::string(), 10.5f);
        facts->Colour(mTheme.ModalTextMuted());
        form.Gap(4);
        form.Add(Row({Middle(LayoutImageThumb(asset.imageId, kThumb)), HGap(8),
                      Stretch(Middle(Col({FixedHeight(18, Middle(name)), FixedHeight(16, Middle(facts))})))}),
                 kThumb);
        form.Gap(4);

        std::string uses;

        for (const auto& use : asset.uses)
        {
            uses += (uses.empty() ? "" : ", ") + use;
        }

        form.Note(uses);

        for (const auto& warning : asset.warnings)
        {
            form.Note(warning, true);
        }

        form.Action(
            Tr("common.replace2"),
            [this, from = asset.imageId] {
                OpenLayoutImagePicker(
                    Tr("common.choose", {{"label", Tr("common.image")}}), "background", from,
                    [this, from](const std::string& to) {
                        if (!to.empty() && to != from)
                        {
                            EditLayoutDraft(
                                {}, [&](json& d) { return layout_edit::ReplaceImageId(d, from, to) > 0; }, true);
                        }
                    },
                    false);
            },
            false, Tr("layouts.useAnotherLibraryImageEverywhere"));

        if (image == nullptr || image->factory)
        {
            continue;
        }

        AddLayoutCreditRows(form, *image, title);
    }
}

/// The licence and credit of an image of the user's own, which are the library's, not the layout's.
void Shell::AddLayoutCreditRows(LayoutForm& form, const LayoutImageRef& image, const std::string& title)
{
    const auto set = [this, id = image.imageId](const std::string* licence, const std::string* credit) {
        const auto it = mState.layouts.images.find(id);

        if (it != mState.layouts.images.end())
        {
            mSession.Commands().SetLayoutImageCredit(id, licence != nullptr ? *licence : it->second.license,
                                                     credit != nullptr ? *credit : it->second.credit);
        }
    };
    std::string shown = Tr("layouts.notSet");

    for (const auto& licence : guitarfx::licences::kImageLicences)
    {
        if (licence.id == image.license)
        {
            shown = TrText(licence.label);
        }
    }

    auto field = std::make_shared<SelectField>(mTheme, mIcons, shown, false, false);
    field->AccessName(Tr("layouts.licenceFor", {{"title", title}}));
    field->Tooltip(Tr("layouts.theLicenceTheImageWas"));
    field->onClick = [this, set, now = image.license, weak = std::weak_ptr<SelectField>(field)] {
        const auto self = weak.lock();

        if (!self)
        {
            return;
        }

        std::vector<MenuItem> items;
        const auto add = [&](const std::string& id, const std::string& name) {
            MenuItem item;
            item.label = name;
            item.selected = id == now;
            item.onChoose = [this, set, id] {
                set(&id, nullptr);

                if (mLayoutEditor)
                {
                    mLayoutEditor->panelDirty = true;
                }
            };
            items.push_back(std::move(item));
        };
        add({}, Tr("layouts.notSet"));

        for (const auto& licence : guitarfx::licences::kImageLicences)
        {
            add(licence.id, TrText(licence.label));
        }

        OpenDropdown(self->Bounds(), std::move(items), std::max(180.0f, self->Bounds().width()));
    };
    form.Line(Tr("layouts.licence"), field);

    LayoutForm::Typed credit;
    credit.label = Tr("layouts.credit");
    credit.hint = Tr("layouts.authorSource");
    credit.shown = [this, id = image.imageId] {
        const auto it = mState.layouts.images.find(id);
        return it != mState.layouts.images.end() ? it->second.credit : std::string();
    };
    credit.enter = [this, set, id = image.imageId](const std::string& text) {
        const auto clean = layout_edit::CleanCredit(text);
        set(nullptr, &clean);

        // Shown at once; the library says the same when the engine has it.
        if (const auto it = mState.layouts.images.find(id); it != mState.layouts.images.end())
        {
            it->second.credit = clean;
        }
    };
    form.Line(Tr("layouts.credit"), form.TypedBox(std::move(credit), nullptr, Tr("layouts.theCreditTheImagesLicence")));
}

void Shell::BuildLayoutControlMediaSections(LayoutForm& form, const Ref& ref, const std::string& kind)
{
    const auto& images = mState.layouts.images;
    const auto& layout = form.Host().layout();
    const auto style = LayoutFieldOwner{ref, {}}.Inner("style");
    const auto& now = style.In(layout);
    const bool toggle = kind == "toggle", slider = kind == "slider", knob = !toggle && !slider;

    if (knob && form.Group(Tr("common.style")))
    {
        const auto look = JsonText(now, "knobStyle", "default");
        form.Choice(Tr("layouts.knobStyle"),
                    {{"default", Tr("common.default")},
                     {"pedal", Tr("common.pedal")},
                     {"amp", Tr("common.amp")},
                     {"minimal", Tr("layouts.minimal")},
                     {"custom", Tr("layouts.customImage")}},
                    look, PutTextOf(style, "knobStyle"));

        if (look == "custom")
        {
            form.Image(Tr("common.image"), "knob", JsonText(now, "knobImageId"), SetTextOf(style, "knobImageId"));
        }
    }

    if (form.Group(Tr("layouts.imageSize")))
    {
        const auto size = [&](const char* label, const char* field, double lo, double hi, const char* unset) {
            form.Number(NumberFieldOf(Tr(label), style, field, {lo, hi, std::nullopt}, unset));
        };

        if (toggle)
        {
            size("layouts.width", "toggleWidth", 8.0, 512.0, "36");
            size("layouts.height", "toggleHeight", 8.0, 512.0, "20");
            AddSwitchImageRows(form, style, "toggleImage", images);
        }
        else if (slider)
        {
            size("common.length", "sliderLength", 24.0, 2048.0, "80");
            AddSliderImageRows(form, style, images);
        }
        else
        {
            form.Number(NumberFieldOf(Tr("layouts.diameter"), style, "knobDiameter", {16.0, 512.0, std::nullopt}, "38",
                                      Tr("layouts.knobSizeInPxEmpty")));
            const bool layoutHasOne = !JsonObject(layout, "knobImage").empty();
            AddKnobImageRows(form, style, layoutHasOne ? Tr("layouts.layoutsKnob") : Tr("common.none"), images);
        }
    }

    // Only where the layout has a light to cast one from.
    if (!slider && !JsonObject(layout, "controlShadow").empty() && form.Group(Tr("common.shadow")))
    {
        form.Toggle(
            Tr("layouts.castShadow"), JsonFlag(now, "castShadow", true),
            [key = ref.id](json& d, bool on) {
                layout_edit::SetControlCastShadow(d, key, on);
                return true;
            },
            Tr("layouts.castAShadowFromThe"));
    }
}
} // namespace nanoq::ui
