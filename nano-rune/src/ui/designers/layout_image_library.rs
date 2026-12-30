//! The image library over the layout designer, to choose a picture in (`imagePicker.ts`).

use super::layout_images::{CATEGORIES, image_refs};
use super::*;
use crate::app_state::{DropdownItem, LayoutImagePick, LayoutTextCommit};
use crate::model_ext::LayoutImageRef;
use crate::ui::dialog::{Centred, close_button};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::dropdown;
use rune::{Key, SurfaceFit};
use std::collections::HashMap;

/// One of the user's pictures dragged to a category's tab, by its id.
#[derive(Clone)]
struct ImageDrag(String);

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
fn opening_category(s: &AppState, current: &str, wanted: &str) -> String {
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

/// Opens the library to choose a picture for a `wanted` place, on the one that is there.
pub(super) fn open_library(s: &mut AppState, current: &str, wanted: &str, apply: LayoutTextCommit) {
    s.layout_designer.image_category = opening_category(s, current, wanted);
    s.layout_designer.image_pick = Some(LayoutImagePick {
        current: current.to_string(),
        apply,
        focused: current.to_string(),
    });
    s.layout_designer.reveal = true;
    s.proto.request_layout_images();
}

/// The pictures of the open category in the order they are listed: the user's own first.
fn listed(s: &AppState) -> Vec<&LayoutImageRef> {
    let usage = usage(s);
    let open = s.layout_designer.image_category.as_str();
    let mut out: Vec<&LayoutImageRef> = s
        .client
        .ext
        .layout_images
        .iter()
        .filter(|im| open == "all" || category_of(im, &usage) == open)
        .collect();
    out.sort_by_key(|im| im.factory);
    out
}

/// The library's own keys: up and down the list, and Enter to use the picture they are on.
pub(super) fn image_picker_key(s: &mut AppState, key: &Key) -> bool {
    let Some(on) = s.layout_designer.image_pick.as_ref().map(|p| p.focused.clone()) else {
        return false;
    };
    let ids: Vec<String> = listed(s).iter().map(|im| im.id.clone()).collect();
    let at = ids.iter().position(|id| *id == on);

    let next = match key {
        Key::Down => at.map_or(0, |i| i + 1),
        Key::Up => at.map_or(0, |i| i.saturating_sub(1)),
        Key::Enter => {
            if at.is_some() {
                choose(s, &on);
            }

            return true;
        }
        _ => return true,
    };

    if let (Some(id), Some(pick)) = (
        ids.get(next.min(ids.len().saturating_sub(1))),
        &mut s.layout_designer.image_pick,
    ) {
        pick.focused = id.clone();
        s.layout_designer.reveal = true;
    }

    true
}

/// Files one of the user's own pictures under a category.
fn file_image(s: &mut AppState, id: &str, category: &str) {
    if let Some(im) = s
        .client
        .ext
        .layout_images
        .iter_mut()
        .find(|im| im.id == id && !im.factory)
    {
        im.category = category.to_string();
        s.proto.set_layout_image_category(id, category);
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
        let (to, filed) = (id.to_string(), id.to_string());
        let button = skinned_button(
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
        );

        if id == "all" {
            return button;
        }

        button
            .accepts_payload(|_: &AppState, payload| payload.is::<ImageDrag>())
            .on_payload_drop_as::<AppState, ImageDrag>(move |s, drag, _, _| file_image(s, &drag.0, &filed))
    };
    let tabs = row()
        .w_full()
        .gap(4.0)
        .flex_wrap()
        .child(tab("all", tr("common.all")))
        .children(CATEGORIES.iter().map(|(id, words)| tab(id, tr(words))));
    let shown = listed(s);
    let (own, factory): (Vec<&LayoutImageRef>, Vec<&LayoutImageRef>) = shown.iter().partition(|im| !im.factory);
    let heading = |words: &str| {
        text(words.to_uppercase())
            .font(theme.ui_font(11.0, 700.0).tracking(0.6))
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
            col()
                .w_full()
                .gap(4.0)
                .children(part.iter().map(|im| line(s, theme, im, pick, category_of(im, &usage)))),
        );
    }

    if shown.is_empty() {
        let what = CATEGORIES
            .iter()
            .find(|c| c.0 == open)
            .map(|c| format!("{} ", tr(c.1).to_lowercase()))
            .unwrap_or_default();
        // Only the tab with every picture has one to drag to another.
        let how = tr(if open == "all" || images.is_empty() {
            "layouts.useBrowseToAddOne"
        } else {
            "layouts.dragOneOntoThisTab"
        });
        list = list.child(
            text(tr_args("layouts.noImagesYet", &[("what", &what), ("filter", &how)]))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted()),
        );
    }

    let card = col()
        .key("ld/library")
        .w(s.fit_w(560.0))
        .h(s.fit_h(600.0))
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
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(close_button(s, theme, "ld/ic-x", close_picker)),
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
            .center_in_reach(s)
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

/// A picture in the list: what it looks like, its name, category and size.
fn line(s: &AppState, theme: &Theme, im: &LayoutImageRef, pick: &LayoutImagePick, category: &str) -> El {
    let id = im.id.clone();
    let on = im.id == pick.current;
    let focused = im.id == pick.focused;
    let name = if im.file_name.is_empty() {
        im.id.as_str()
    } else {
        im.file_name.as_str()
    };
    let picture = el()
        .size(68.0, 44.0)
        .radius(4.0)
        .clip_rounded(4.0)
        .fill(argb(0x22808080));

    let picture = match image_thumb(s, &im.id) {
        Some(px) => picture.pixels_fit(&px, SurfaceFit::Fit),
        None => picture,
    };

    let filed = CATEGORIES.iter().find(|c| c.0 == category).map_or("", |c| tr(c.1));
    let mut facts: Vec<String> = Vec::new();

    if im.factory {
        facts.push(filed.to_string());
    }

    if im.width > 0 && im.height > 0 {
        facts.push(format!("{} × {}", im.width, im.height));
    }

    let small = |words: &str, weight: f32, ink: Color| {
        text(words)
            .font(theme.ui_font(11.0, weight))
            .color(ink)
            .w_full()
            .truncate()
    };
    let out = row()
        .key(image_key(&im.id))
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .w_full()
        .padding(5.0)
        .gap(9.0)
        .center_y()
        .radius(6.0)
        .fill(if on { theme.accent_tint() } else { theme.input() })
        .border(
            1.0,
            if on || focused {
                theme.accent()
            } else {
                theme.modal_border()
            },
        )
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| choose(s, &id))
        .child(picture)
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(3.0)
                .child(small(name, 600.0, theme.modal_text()))
                .child(small(&facts.join(" · "), 400.0, theme.modal_text_muted())),
        );

    if im.factory {
        return out;
    }

    let items = CATEGORIES
        .iter()
        .map(|(c, words)| DropdownItem::new(tr(words), *c == category))
        .collect();
    let id = im.id.clone();
    out.drag_payload(ImageDrag(im.id.clone()))
        .drag_preview_label(name.to_string())
        .child(
            dropdown(
                &format!("ld/imgcat/{}", im.id),
                s,
                theme,
                filed,
                Some(110.0),
                24.0,
                items,
                move |s, i| file_image(s, &id, CATEGORIES[i.min(3)].0),
            )
            .help(tr("common.category")),
        )
}

/// The key of a picture's line, which the list scrolls to.
pub(super) fn image_key(id: &str) -> String {
    format!("ld/img/{id}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn library() -> AppState {
        let mut s = AppState::for_tests();
        let image = |id: &str, category: &str, factory: bool| LayoutImageRef {
            id: id.into(),
            category: category.into(),
            factory,
            ..Default::default()
        };
        s.client.ext.layout_images = vec![
            image("f", "knob", true),
            image("a", "knob", false),
            image("b", "background", false),
        ];
        s
    }

    fn open(s: &mut AppState, current: &str, wanted: &str) {
        let apply: LayoutTextCommit = Rc::new(|s, id| s.layout_designer.fallback_name = id.to_string());
        open_library(s, current, wanted, apply);
    }

    #[test]
    fn it_opens_on_the_pictures_own_category_or_the_one_it_is_for() {
        let mut s = library();
        open(&mut s, "b", "knob");
        assert_eq!(s.layout_designer.image_category, "background");
        open(&mut s, "", "knob");
        assert_eq!(s.layout_designer.image_category, "knob");
        open(&mut s, "", "switch");
        assert_eq!(s.layout_designer.image_category, "all");
    }

    #[test]
    fn the_arrows_go_through_the_list_and_enter_takes_one() {
        let mut s = library();
        open(&mut s, "", "switch");
        let on = |s: &AppState| s.layout_designer.image_pick.as_ref().unwrap().focused.clone();
        let mut seen = Vec::new();

        for key in [Key::Down, Key::Down, Key::Down, Key::Down, Key::Up] {
            image_picker_key(&mut s, &key);
            seen.push(on(&s));
        }

        assert_eq!(seen, ["a", "b", "f", "f", "b"]);
        image_picker_key(&mut s, &Key::Enter);
        assert!(s.layout_designer.image_pick.is_none());
        assert_eq!(s.layout_designer.fallback_name, "b");
    }

    #[test]
    fn only_the_users_own_pictures_are_filed() {
        let mut s = library();
        file_image(&mut s, "a", "switch");
        file_image(&mut s, "f", "switch");
        let filed: Vec<&str> = s
            .client
            .ext
            .layout_images
            .iter()
            .map(|im| im.category.as_str())
            .collect();
        assert_eq!(filed, ["knob", "switch", "background"]);
    }
}
