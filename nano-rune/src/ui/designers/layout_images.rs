//! The pictures a layout is drawn from: the library to choose one in (`imagePicker.ts`), and the
//! list of those the layout uses, with their size, licence and a way to swap one (`layoutAssets.ts`).

use super::*;
use crate::app_state::{DropdownItem, LayoutImagePick, LayoutTextCommit};
use crate::model_ext::LayoutImageRef;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::dropdown;
use rune::SurfaceFit;
use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;

/// The tallest strip most GPUs draw as one texture, and a decode worth knowing about.
const MAX_TEXTURE_EDGE: u32 = 16384;
const LARGE_DECODE_BYTES: u64 = 64 * 1024 * 1024;
/// The credit the engine keeps, in bytes.
const MAX_CREDIT: usize = 300;

const CATEGORIES: [(&str, &str); 4] = [
    ("knob", "common.knob"),
    ("background", "layouts.background"),
    ("switch", "layouts.switch"),
    ("general", "layouts.misc"),
];

const LICENCES: [(&str, &str); 9] = [
    ("cc0", "data.licences.cc0"),
    ("cc-by", "data.licences.ccBy"),
    ("cc-by-sa", "data.licences.ccBySa"),
    ("cc-by-nd", "data.licences.ccByNd"),
    ("cc-by-nc", "data.licences.ccByNc"),
    ("cc-by-nc-sa", "data.licences.ccByNcSa"),
    ("cc-by-nc-nd", "data.licences.ccByNcNd"),
    ("own", "data.licences.own"),
    ("other", "data.licences.other"),
];

// ── Strips ──────────────────────────────────────────────────────────────────────

/// An image's width and height, when the library knows them.
pub(super) fn image_shape(images: &[LayoutImageRef], id: &str) -> Option<[f64; 2]> {
    images
        .iter()
        .find(|i| i.id == id && i.width > 0 && i.height > 0)
        .map(|i| [f64::from(i.width), f64::from(i.height)])
}

/// The frames and columns of a strip of square frames, as most knob renderers export one.
fn square_frames([w, h]: [f64; 2]) -> Option<(u64, u64)> {
    let (w, h) = (w as u64, h as u64);
    let (long, short) = (w.max(h), w.min(h));

    if w == h || short == 0 || long % short != 0 {
        return None;
    }

    let frames = long / short;
    (2..=1024)
        .contains(&frames)
        .then_some((frames, if w > h { frames } else { 1 }))
}

/// Gives the knob image at `ptr` the frames and columns of its picture, when that is a strip of
/// square frames.
pub(super) fn fit_frames(doc: &mut Value, ptr: &str, images: &[LayoutImageRef]) {
    let shape = image_shape(images, str_at(doc, &format!("{ptr}/imageId")));

    if str_at(doc, &format!("{ptr}/mode")) == "filmstrip"
        && let Some((frames, columns)) = shape.and_then(square_frames)
    {
        put(doc, &format!("{ptr}/frames"), Some(json!(frames)));
        put(doc, &format!("{ptr}/columns"), (columns > 1).then(|| json!(columns)));
    }
}

/// A switch's or slider's strip: one column when its picture is tall, one row when it is wide
/// (`stripFor`).
pub(super) fn strip_for(id: &str, shape: Option<[f64; 2]>, frames: u64) -> Value {
    let count = if (2..=1024).contains(&frames) { frames } else { 2 };
    let wide = shape.is_some_and(|[w, h]| w > h);
    let mut strip = json!({ "imageId": id, "frames": count });

    if wide {
        strip["columns"] = json!(count);
    }

    if let Some([w, h]) = shape {
        let (columns, rows) = if wide { (count, 1) } else { (1, count) };
        strip["aspect"] = super::layout_serialization::num((h / rows as f64) / (w / columns as f64));
    }

    strip
}

// ── Where a layout uses its pictures ────────────────────────────────────────────

/// Every place the layout names a picture, with what it is there, in the WebView's order.
pub(super) fn image_refs(doc: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut add = |ptr: String, what: String| {
        if !str_at(doc, &ptr).is_empty() {
            out.push((ptr, what));
        }
    };
    let mode_name = |ptr: &str| {
        tr(if str_at(doc, &format!("{ptr}/mode")) == "filmstrip" {
            "layouts.filmstripLower"
        } else {
            "layouts.turningFace"
        })
    };

    for i in 0..list_len(doc, "backgrounds") {
        let at = format!("/backgrounds/{i}");

        if str_at(doc, &format!("{at}/type")) == "image" {
            let layer = num_at(doc, &format!("{at}/layerIndex")).unwrap_or(0.0) as i64 + 1;
            add(
                format!("{at}/value"),
                tr_args("layouts.background2", &[("layerIndex", &layer)]),
            );
        }
    }

    add(
        "/knobImage/imageId".into(),
        tr_args("layouts.layoutKnob", &[("mode", &mode_name("/knobImage"))]),
    );

    for (ptr, what) in [
        ("/knobImage/baseImageId", "layouts.layoutKnobBase"),
        ("/knobImage/glareImageId", "layouts.layoutKnobGlare"),
        ("/switchImage/offImageId", "layouts.layoutSwitchOff"),
        ("/switchImage/onImageId", "layouts.layoutSwitchOn"),
        ("/switchImage/strip/imageId", "layouts.layoutSwitchStrip"),
    ] {
        add(ptr.into(), tr(what).to_string());
    }

    for i in 0..list_len(doc, "controls") {
        let at = format!("/controls/{i}");

        let name = match str_at(doc, &format!("{at}/labelOverride")) {
            "" => str_at(doc, &format!("{at}/paramKey")),
            own => own,
        };

        let style = format!("{at}/style");
        let named = |key: &str| tr_args(key, &[("name", &name)]);
        add(format!("{style}/knobImageId"), named("layouts.knobFace"));
        add(
            format!("{style}/knobImage/imageId"),
            format!("{name}: {}", mode_name(&format!("{style}/knobImage"))),
        );

        for (key, what) in [
            ("knobImage/baseImageId", "layouts.knobBase"),
            ("knobImage/glareImageId", "layouts.knobGlare"),
            ("toggleImage/onImageId", "layouts.on"),
            ("toggleImage/offImageId", "layouts.off"),
            ("sliderImage/trackImageId", "layouts.track"),
            ("sliderImage/thumbImageId", "layouts.thumb"),
            ("toggleImage/strip/imageId", "layouts.switchStrip2"),
            ("sliderImage/strip/imageId", "layouts.sliderStrip2"),
        ] {
            add(format!("{style}/{key}"), named(what));
        }
    }

    for i in 0..list_len(doc, "overlays") {
        add(
            format!("/overlays/{i}/style/imageId"),
            tr("layouts.rectangleImage").to_string(),
        );
    }

    out
}

/// Points every use of one picture at another.
fn replace_image(doc: &mut Value, from: &str, to: &str) {
    for (ptr, _) in image_refs(doc) {
        if str_at(doc, &ptr) == from {
            put(doc, &ptr, Some(json!(to)));
        }
    }
}

fn megabytes(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);

    if mb >= 1.0 {
        tr_args("common.mb", &[("bytes", &format!("{mb:.1}"))])
    } else {
        tr_args("common.kb", &[("bytes", &(bytes / 1024).max(1))])
    }
}

impl Props<'_> {
    /// "Images in this layout", or nothing for one that uses none.
    pub(super) fn images_in_layout(&self) -> Option<El> {
        let mut used: Vec<(String, Vec<String>)> = Vec::new();
        let mut strips: Vec<String> = Vec::new();

        for (ptr, what) in image_refs(self.doc) {
            let id = str_at(self.doc, &ptr).to_string();

            if ptr.ends_with("knobImage/imageId") && str_at(self.doc, &ptr.replace("/imageId", "/mode")) == "filmstrip"
            {
                strips.push(id.clone());
            }

            match used.iter_mut().find(|u| u.0 == id) {
                Some((_, uses)) if !uses.contains(&what) => uses.push(what),
                Some(_) => {}
                None => used.push((id, vec![what])),
            }
        }

        if used.is_empty() {
            return None;
        }

        let rows = used
            .iter()
            .enumerate()
            .map(|(i, (id, uses))| self.used_image(i, id, uses, strips.contains(id)));
        Some(self.group(tr("layouts.imagesInThisLayout"), rows))
    }

    fn used_image(&self, i: usize, id: &str, uses: &[String], is_strip: bool) -> El {
        let (s, theme) = (self.s, self.theme);
        let image = s.client.ext.layout_images.iter().find(|im| im.id == id);
        let small = |words: String, ink: Color| text(words).font(theme.ui_font(9.0, 400.0)).color(ink).w_full();
        let mut facts = Vec::new();
        let mut warnings = Vec::new();

        match image {
            Some(im) => {
                if im.width > 0 && im.height > 0 {
                    let decoded = u64::from(im.width) * u64::from(im.height) * 4;
                    facts.push(format!("{} × {}", im.width, im.height));
                    facts.extend((im.bytes > 0).then(|| megabytes(im.bytes)));
                    facts.push(tr_args("layouts.decoded", &[("size", &megabytes(decoded))]));

                    if decoded > LARGE_DECODE_BYTES {
                        warnings.push(tr_args(
                            "layouts.decodesToAtFullSize2",
                            &[("decodedBytes", &megabytes(decoded))],
                        ));
                    }
                }

                if is_strip && im.height > MAX_TEXTURE_EDGE {
                    warnings.push(tr("layouts.tallerThan16384Px").to_string());
                }
            }
            None => warnings.push(tr("layouts.notInTheImageLibrary").to_string()),
        }

        let thumb = el().size(40.0, 32.0).radius(4.0).clip_rounded(4.0).fill(theme.input());

        let thumb = match image_thumb(s, id) {
            Some(px) => thumb.pixels_fit(&px, SurfaceFit::Fit),
            None => thumb,
        };

        let words = col()
            .grow(1.0)
            .w(0.0)
            .min_w(0.0)
            .child(
                text(image_name(s, id))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.modal_text())
                    .w_full()
                    .truncate(),
            )
            .children((!facts.is_empty()).then(|| small(facts.join(" · "), theme.modal_text_muted())))
            .child(small(uses.join(", "), theme.modal_text_muted()));
        let from = id.to_string();
        let replace: LayoutTextCommit = Rc::new(move |s, to| {
            if !to.is_empty() && to != from {
                edit(s, "", |doc| replace_image(doc, &from, to));
            }
        });
        let mut out = col()
            .w_full()
            .padding(6.0)
            .gap(4.0)
            .radius(6.0)
            .border(1.0, theme.modal_border())
            .child(row().w_full().gap(7.0).center_y().child(thumb).child(words))
            .children(warnings.into_iter().map(|w| small(w, theme.warning())))
            .child(
                self.image(tr("common.replace2"), &format!("used/{i}"), id, "general", replace)
                    .help(tr("layouts.useAnotherLibraryImageEverywhere")),
            );

        if let Some(im) = image.filter(|im| !im.factory) {
            out = out.child(self.licence(i, im)).child(self.credit(i, im));
        }

        out
    }

    /// An image's licence is the image's, not the layout's: kept at once, and no undo step.
    fn licence(&self, i: usize, im: &LayoutImageRef) -> El {
        let mut items = vec![DropdownItem::new(tr("layouts.notSet"), im.license.is_empty())];
        items.extend(
            LICENCES
                .iter()
                .map(|(id, words)| DropdownItem::new(tr(words), *id == im.license)),
        );
        let shown = LICENCES
            .iter()
            .find(|l| l.0 == im.license)
            .map_or(tr("layouts.notSet"), |l| tr(l.1));
        let id = im.id.clone();
        self.row(
            tr("layouts.licence"),
            dropdown(
                &format!("ld/p/licence/{i}"),
                self.s,
                self.theme,
                shown,
                None,
                26.0,
                items,
                move |s, pick| {
                    commit_fields(s);
                    let licence = pick.checked_sub(1).and_then(|p| LICENCES.get(p)).map_or("", |l| l.0);
                    set_credit(s, &id, Some(licence), None);
                },
            )
            .grow(1.0)
            .w(0.0)
            .min_w(0.0),
        )
        .help(tr("layouts.theLicenceTheImageWas"))
    }

    fn credit(&self, i: usize, im: &LayoutImageRef) -> El {
        let id = im.id.clone();
        self.row(
            tr("layouts.credit"),
            self.field(
                &format!("ld/p/credit/{i}"),
                tr("layouts.credit"),
                &im.credit,
                tr("layouts.authorSource"),
                Rc::new(move |s, typed| set_credit(s, &id, None, Some(typed))),
            ),
        )
        .help(tr("layouts.theCreditTheImagesLicence"))
    }
}

/// Keeps an image's licence or credit here and in the engine, with the other as it is.
fn set_credit(s: &mut AppState, id: &str, licence: Option<&str>, credit: Option<&str>) {
    let Some(im) = s
        .client
        .ext
        .layout_images
        .iter_mut()
        .find(|im| im.id == id && !im.factory)
    else {
        return;
    };

    if let Some(l) = licence {
        im.license = l.to_string();
    }

    if let Some(c) = credit {
        im.credit = clean_credit(c);
    }

    let (licence, credit) = (im.license.clone(), im.credit.clone());
    s.proto.set_layout_image_credit(id, &licence, &credit);
}

/// One line, no longer than the engine keeps.
fn clean_credit(typed: &str) -> String {
    let mut line = typed.split_whitespace().collect::<Vec<_>>().join(" ");

    while line.len() > MAX_CREDIT {
        line.pop();
    }

    line.trim_end().to_string()
}

// ── The library ─────────────────────────────────────────────────────────────────

/// What each picture is used as in the library's layouts, for those never filed.
fn usage(s: &AppState) -> HashMap<String, &'static str> {
    let mut out = HashMap::new();
    let entries = s.client.ext.layout_library.by_effect_type.values().flatten();
    let docs = entries.map(|e| &e.layout.raw_json).chain([&s.layout_designer.doc]);

    for doc in docs {
        for (ptr, _) in image_refs(doc) {
            let category = if ptr.starts_with("/backgrounds") || ptr.starts_with("/overlays") {
                "background"
            } else if ptr.contains("knobImage") {
                "knob"
            } else if ptr.contains("switchImage") || ptr.contains("toggleImage") {
                "switch"
            } else {
                "general"
            };
            out.entry(str_at(doc, &ptr).to_string()).or_insert(category);
        }
    }

    out
}

fn category_of<'a>(im: &'a LayoutImageRef, usage: &HashMap<String, &'static str>) -> &'a str {
    match CATEGORIES.iter().find(|c| c.0 == im.category) {
        Some(c) => c.0,
        None => usage.get(&im.id).copied().unwrap_or("general"),
    }
}

/// The category the library opens on: the chosen picture's, else the one it is wanted for, else all
/// when that one is empty.
pub(super) fn opening_category(s: &AppState, current: &str, wanted: &str) -> String {
    let usage = usage(s);
    let images = &s.client.ext.layout_images;

    if let Some(im) = images.iter().find(|im| im.id == current) {
        return category_of(im, &usage).to_string();
    }

    if images.iter().any(|im| category_of(im, &usage) == wanted) {
        wanted.to_string()
    } else {
        "all".to_string()
    }
}

fn close_picker(s: &mut AppState) {
    s.layout_designer.image_pick = None;
}

/// Asks for an image file for whatever the library is open for, and closes the library.
fn browse_image(s: &mut AppState) {
    let Some(pick) = s.layout_designer.image_pick.take() else {
        return;
    };

    let category = match s.layout_designer.image_category.as_str() {
        "all" => "general",
        c => c,
    }

    .to_string();
    let picker = crate::layout_rules::new_id("picker");
    let layout = str_at(&s.layout_designer.doc, "/layoutId").to_string();
    s.proto.browse_layout_image(&layout, &category, &picker);
    s.layout_designer.image_browse = Some((picker, pick.apply));
}

/// The engine added the image a Browse asked for: it goes where it was asked from.
pub fn take_browsed_layout_image(s: &mut AppState) {
    let Some((picker, id)) = s.client.ext.picked_layout_image.take() else {
        return;
    };

    if s.layout_designer.open
        && let Some((_, apply)) = s.layout_designer.image_browse.take_if(|b| b.0 == picker)
    {
        apply(s, &id);
    }
}

/// The image library over the designer, when it is open.
pub(super) fn build_image_library(s: &AppState, theme: &Theme) -> Option<El> {
    let pick = s.layout_designer.image_pick.as_ref()?;
    let usage = usage(s);
    let images = &s.client.ext.layout_images;
    let open = s.layout_designer.image_category.as_str();
    let count = |c: &str| {
        images
            .iter()
            .filter(|im| c == "all" || category_of(im, &usage) == c)
            .count()
    };
    let tab = |id: &str, words: &str| {
        let to = id.to_string();
        skinned_button(
            &format!("ld/ic/{id}"),
            theme,
            &s.assets,
            if open == id {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            None,
            Some(&format!("{words}  {}", count(id))),
            None,
            24.0,
            10.0,
            false,
            move |s| s.layout_designer.image_category = to.clone(),
        )
    };
    let tabs = row()
        .w_full()
        .gap(4.0)
        .flex_wrap()
        .child(tab("all", tr("common.all")))
        .children(CATEGORIES.iter().map(|(id, words)| tab(id, tr(words))));
    let shown: Vec<&LayoutImageRef> = images
        .iter()
        .filter(|im| open == "all" || category_of(im, &usage) == open)
        .collect();
    let (own, factory): (Vec<&LayoutImageRef>, Vec<&LayoutImageRef>) = shown.iter().partition(|im| !im.factory);
    let heading = |words: &str| {
        text(words.to_uppercase())
            .font(theme.ui_font(9.0, 700.0).tracking(0.6))
            .color(theme.modal_text_muted())
            .w_full()
    };
    let mut list = col().w_full().gap(8.0);

    if !pick.current.is_empty() {
        list = list.child(skinned_button(
            "ld/ic-clr",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-close"),
            Some(tr("layouts.noImage")),
            None,
            26.0,
            10.0,
            false,
            |s| choose(s, ""),
        ));
    }

    for (words, part) in [(tr("layouts.yourImages"), &own), (tr("common.factory"), &factory)] {
        if part.is_empty() {
            continue;
        }

        if !own.is_empty() && !factory.is_empty() {
            list = list.child(heading(words));
        }

        list = list.child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .children(part.iter().map(|im| tile(s, theme, im, pick, category_of(im, &usage)))),
        );
    }

    if shown.is_empty() {
        let what = CATEGORIES
            .iter()
            .find(|c| c.0 == open)
            .map(|c| format!("{} ", tr(c.1).to_lowercase()))
            .unwrap_or_default();
        list = list.child(
            text(tr_args(
                "layouts.noImagesYet",
                &[("what", &what), ("filter", &tr("layouts.useBrowseToAddOne"))],
            ))
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.modal_text_muted()),
        );
    }

    let card = col()
        .key("ld/library")
        .w(s.fit_w(640.0))
        .h(s.fit_h(520.0))
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("app.imageLibrary"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "ld/ic-x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    close_picker,
                )),
        )
        .child(tabs)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pr(SCROLL_BAR_W)
                .key("ld/images-scroll")
                .scroll_with_bar(theme)
                .child(list),
        )
        .child(
            row().w_full().child(spacer()).child(
                skinned_button(
                    "ld/ic-up",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-folder"),
                    Some(tr("common.browse3")),
                    None,
                    28.0,
                    11.0,
                    false,
                    browse_image,
                )
                .help(tr("layouts.addAnImageFileTo")),
            ),
        );
    Some(
        el().key("ld/library-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(argb(0x99000000))
            .on_press(close_picker)
            .child(card),
    )
}

fn choose(s: &mut AppState, id: &str) {
    if let Some(LayoutImagePick { apply, .. }) = s.layout_designer.image_pick.take() {
        apply(s, id);
    }
}

fn tile(s: &AppState, theme: &Theme, im: &LayoutImageRef, pick: &LayoutImagePick, category: &str) -> El {
    let id = im.id.clone();
    let on = im.id == pick.current;
    let name = if im.file_name.is_empty() {
        im.id.as_str()
    } else {
        im.file_name.as_str()
    };
    let picture = el()
        .w(100.0)
        .h(64.0)
        .radius(4.0)
        .clip_rounded(4.0)
        .fill(argb(0x22808080));

    let picture = match image_thumb(s, &im.id) {
        Some(px) => picture.pixels_fit(&px, SurfaceFit::Fit),
        None => picture,
    };

    let size = if im.width > 0 && im.height > 0 {
        format!("{}×{}", im.width, im.height)
    } else {
        String::new()
    };
    let out = col()
        .key(format!("ld/img/{}", im.id))
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .w(112.0)
        .padding(6.0)
        .gap(3.0)
        .radius(6.0)
        .fill(if on { theme.accent_tint() } else { theme.input() })
        .border(1.0, if on { theme.accent() } else { theme.modal_border() })
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| choose(s, &id))
        .child(picture)
        .child(
            text(name)
                .font(theme.ui_font(9.5, 500.0))
                .color(theme.modal_text())
                .w_full()
                .truncate(),
        )
        .child(
            text(size)
                .font(theme.ui_font(8.5, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .truncate(),
        );

    if im.factory {
        return out;
    }

    // The WebView files an image by dragging it to a category; here its category is a list.
    let items = CATEGORIES
        .iter()
        .map(|(c, words)| DropdownItem::new(tr(words), *c == category))
        .collect();
    let shown = CATEGORIES.iter().find(|c| c.0 == category).map_or("", |c| tr(c.1));
    let id = im.id.clone();
    out.child(dropdown(
        &format!("ld/imgcat/{}", im.id),
        s,
        theme,
        shown,
        Some(100.0),
        20.0,
        items,
        move |s, i| {
            if let Some(im) = s.client.ext.layout_images.iter_mut().find(|im| im.id == id) {
                im.category = CATEGORIES[i.min(3)].0.to_string();
                s.proto.set_layout_image_category(&id, CATEGORIES[i.min(3)].0);
            }
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_takes_its_frames_and_shape_from_its_picture() {
        assert_eq!(square_frames([64.0, 640.0]), Some((10, 1)));
        assert_eq!(square_frames([640.0, 64.0]), Some((10, 10)));
        assert_eq!(square_frames([64.0, 100.0]), None);
        assert_eq!(square_frames([64.0, 64.0]), None);
        assert_eq!(
            strip_for("s", Some([40.0, 120.0]), 2),
            json!({ "imageId": "s", "frames": 2, "aspect": 1.5 })
        );
        assert_eq!(
            strip_for("s", Some([80.0, 30.0]), 2),
            json!({ "imageId": "s", "frames": 2, "columns": 2, "aspect": 0.75 })
        );
        assert_eq!(strip_for("s", None, 9999), json!({ "imageId": "s", "frames": 2 }));
    }

    #[test]
    fn a_picture_is_replaced_everywhere_it_is_used() {
        let mut doc = json!({
            "backgrounds": [{ "type": "image", "value": "a" }, { "type": "color", "value": "a" }],
            "knobImage": { "mode": "rotate", "imageId": "a", "baseImageId": "b" },
            "controls": [{ "paramKey": "gain", "style": { "toggleImage": { "strip": { "imageId": "a", "frames": 2 } } } }],
            "overlays": [{ "style": { "imageId": "a" } }]
        });
        assert_eq!(image_refs(&doc).len(), 5);
        replace_image(&mut doc, "a", "z");
        assert_eq!(doc["backgrounds"][0]["value"], "z");
        assert_eq!(doc["backgrounds"][1]["value"], "a");
        assert_eq!(
            doc["knobImage"],
            json!({ "mode": "rotate", "imageId": "z", "baseImageId": "b" })
        );
        assert_eq!(doc["controls"][0]["style"]["toggleImage"]["strip"]["imageId"], "z");
        assert_eq!(doc["overlays"][0]["style"]["imageId"], "z");
    }

    #[test]
    fn a_credit_is_one_short_line() {
        assert_eq!(clean_credit("  a \n b\t"), "a b");
        assert!(clean_credit(&"é".repeat(400)).len() <= MAX_CREDIT);
    }
}
