//! Shared WebView-parity resource rows, thumbnails, pack headers, and inline effect resource slots.
//!
//! Used by both Tones → Library (`tones.rs`) and the Effect Resource Picker modal (`effect_panel.rs`),
//! matching `core/ui/ts/resourceBrowser/resourceRow.ts` and `core/ui/ts/resourcePickerLabel.ts`.

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::model::ResourcePickerState;
use crate::theme::{Theme, set_alpha};
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button};
use rune::{Color, Cursor, El, SurfaceFit, col, el, row, text};

/// Writes plain UTF-8 text to the OS clipboard via Rune's shared clipboard worker.
pub fn copy_text_to_clipboard(value: &str) -> bool {
    rune::clipboard::clipboard_write_formats(rune::ClipboardOffer::new().text(value.to_string())).is_ok()
}

/// What a pack's model names start with in common, cut back to a whole word (`packTitleFromNames`).
pub fn pack_title_from_names(names: &[&str]) -> String {
    let Some(first) = names.first() else {
        return String::new();
    };
    let sep = |c: char| c.is_whitespace() || "-_|:,([".contains(c);
    let fc: Vec<char> = first.chars().collect();
    let mut common = fc.len();

    for n in names {
        let nc: Vec<char> = n.chars().collect();
        let mut i = 0;

        while i < common && i < nc.len() && nc[i].to_lowercase().eq(fc[i].to_lowercase()) {
            i += 1;
        }

        common = i;
    }

    let whole = names.iter().all(|n| {
        let nc: Vec<char> = n.chars().collect();
        nc.len() == common || nc.get(common).is_some_and(|c| sep(*c))
    });

    if !whole {
        while common > 0 && !sep(fc[common - 1]) {
            common -= 1;
        }
    }

    while common > 0 && sep(fc[common - 1]) {
        common -= 1;
    }

    if common >= 3 {
        return fc[..common].iter().collect();
    }

    let head = first
        .split(" - ")
        .next()
        .unwrap_or(first)
        .split(" | ")
        .next()
        .unwrap_or(first)
        .trim();

    if head.chars().count() >= 3 && head.len() < first.len() {
        return head.to_string();
    }

    if names.len() > 1 {
        tr_args("common.more", &[("value", &first), ("count", &(names.len() - 1))])
    } else {
        first.to_string()
    }
}

pub fn format_size_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }

    let kb = (bytes as f64) / 1024.0;

    if kb >= 1024.0 {
        tr_args("common.mb", &[("bytes", &format!("{:.1}", kb / 1024.0))])
    } else {
        tr_args("common.kb", &[("bytes", &format!("{:.0}", kb.max(1.0)))])
    }
}

/// Strip a shared pack title prefix from a pack member's name (`libraryPacks.ts::nameWithinPack`).
pub fn name_within_pack(name: &str, pack_title: &str) -> String {
    let n = name.trim();
    let p = pack_title.trim();

    if p.is_empty() || n.len() <= p.len() {
        return n.to_string();
    }

    // Lower case can change a character's length, so the title's length may not be a boundary in the name.
    if n.to_lowercase().starts_with(&p.to_lowercase())
        && let Some(tail) = n.get(p.len()..)
    {
        let rest = tail.trim_start_matches([' ', '-', '–', '—', ':', '_', '/', '|']);

        if !rest.is_empty() {
            return rest.to_string();
        }
    }

    n.to_string()
}

/// 36×36 resource thumbnail (remote or bundled artwork, or NAM/IR badge placeholder).
pub fn build_resource_thumbnail(s: &AppState, theme: &Theme, resource_type: &str, image_url: &str) -> El {
    let url = image_url.trim();
    let px = if url.is_empty() {
        None
    } else if url.starts_with("http://") || url.starts_with("https://") {
        s.assets.remote_image(url, 72.0)
    } else {
        s.assets.image(url)
    };

    if let Some(img) = px {
        el().size(36.0, 36.0)
            .radius(5.0)
            .clip_rounded(5.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .child(el().size(36.0, 36.0).pixels_fit(&img, SurfaceFit::Fill))
    } else {
        let badge = if resource_type.eq_ignore_ascii_case("ir") {
            tr("common.ir")
        } else {
            "NAM"
        };
        el().size(36.0, 36.0)
            .center()
            .radius(5.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .child(text(badge).font(theme.ui_font(11.0, 800.0)).color(theme.accent()))
    }
}

/// WebView-parity inline resource slot control (`resourcePickerLabel.ts` + `resource-picker.css`):
/// - Empty required slot: dashed accent CTA box (`+ Choose a model / Choose an IR` + solid `Browse` pill)
/// - Empty optional slot (e.g. IR B): quiet single-line dashed box (`+ Add a second IR`)
/// - Loaded slot: `[Prev ◀] [Accent-tinted Label + Caret ▾] [Next ▶] [Clear ×]` + subtle path line for raw files
#[allow(clippy::too_many_arguments)]
pub fn build_inline_resource_slot(
    s: &AppState,
    theme: &Theme,
    node_id: &str,
    resource_type: &str,
    slot_index: i32,
    slot_category: String,
    cur_id: String,
    cur_file_path: String,
    is_optional: bool,
    with_arrows: bool,
    prev_id: Option<String>,
    next_id: Option<String>,
) -> El {
    let has_resource = !cur_id.is_empty() || !cur_file_path.is_empty();
    let lib_entry = if !cur_id.is_empty() {
        s.client.find_library_resource(resource_type, &cur_id)
    } else {
        None
    };
    let is_missing =
        !cur_id.is_empty() && cur_file_path.is_empty() && lib_entry.map(|lr| lr.file_missing).unwrap_or(true);

    let display_name = if let Some(lr) = lib_entry {
        lr.name.clone()
    } else if !cur_file_path.is_empty() {
        std::path::Path::new(&cur_file_path)
            .file_stem()
            .and_then(|st| st.to_str())
            .map(|st| st.to_string())
            .unwrap_or_else(|| cur_file_path.clone())
    } else {
        cur_id.clone()
    };

    // Where a file from outside the library is, for whoever points at its name.
    let place = (lib_entry.is_none() && !cur_file_path.is_empty() && !s.client.is_preview_file(&cur_file_path))
        .then(|| cur_file_path.clone());

    let nid_open = node_id.to_string();
    let rt_open = resource_type.to_string();
    let cid_open = cur_id.clone();
    let fp_open = cur_file_path.clone();
    let cat_open = slot_category;

    let open_picker = move |s: &mut AppState| {
        let slot = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&nid_open))
            .and_then(|n| n.resource_at(slot_index.max(0) as usize));
        let original_source = slot.map(|r| r.source.clone()).unwrap_or_default();
        s.close_all_popovers();
        s.resource_search = crate::text_field::TextEdit::new("");
        s.resource_picker_for_cab_match = false;
        s.resource_picker = Some(ResourcePickerState {
            node_id: nid_open.clone(),
            resource_type: rt_open.clone(),
            resource_index: slot_index,
            search: String::new(),
            category: cat_open.clone(),
            original_resource_id: cid_open.clone(),
            original_file_path: fp_open.clone(),
            original_source,
        });
    };

    if !has_resource {
        let prompt = if resource_type.eq_ignore_ascii_case("ir") {
            if is_optional {
                tr("library.addASecondIr")
            } else {
                tr("library.chooseAnIr")
            }
        } else if resource_type.eq_ignore_ascii_case("nam") {
            tr("library.chooseAModel")
        } else {
            tr("library.chooseAResource")
        };
        let drop_hint = if resource_type.eq_ignore_ascii_case("ir") {
            "or drop a .wav file here"
        } else if resource_type.eq_ignore_ascii_case("nam") {
            "or drop a .nam file here"
        } else {
            tr("library.chooseANamModelOr")
        };
        let nid_prev = node_id.to_string();
        let rt_prev = resource_type.to_string();
        let nid_next = node_id.to_string();
        let rt_next = resource_type.to_string();
        let prev_btn = skinned_button(
            &format!("res/prev/{node_id}/{slot_index}"),
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-prev"),
            None,
            Some(28.0),
            28.0,
            13.0,
            prev_id.is_none(),
            move |s| {
                if let Some(new_id) = &prev_id {
                    s.proto
                        .set_node_resource(&mut s.client, &nid_prev, &rt_prev, new_id, slot_index);
                    s.request_response_if_needed();
                }
            },
        )
        .help(tr("common.previous"));
        let next_btn = skinned_button(
            &format!("res/next/{node_id}/{slot_index}"),
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-next"),
            None,
            Some(28.0),
            28.0,
            13.0,
            next_id.is_none(),
            move |s| {
                if let Some(new_id) = &next_id {
                    s.proto
                        .set_node_resource(&mut s.client, &nid_next, &rt_next, new_id, slot_index);
                    s.request_response_if_needed();
                }
            },
        )
        .help(tr("common.next"));
        let clear_btn = skinned_button(
            &format!("res/clear/{node_id}/{slot_index}"),
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-close"),
            None,
            Some(28.0),
            28.0,
            11.5,
            true,
            |_| {},
        )
        .help(tr("common.clear"));

        if is_optional {
            return row()
                .w_full()
                .gap(5.0)
                .center_y()
                .children(with_arrows.then_some(prev_btn))
                .child(
                    row()
                        .key(format!("res/empty/{node_id}/{slot_index}"))
                        .role("button")
                        .focusable(true)
                        .grow(1.0)
                        .min_w(0.0)
                        .h(30.0)
                        .px(10.0)
                        .gap(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(Color::TRANSPARENT)
                        .border(1.0, theme.border_medium())
                        .hover_border(theme.accent())
                        .hover_fill(set_alpha(theme.accent(), 0.06))
                        .cursor(Cursor::Pointer)
                        .on_press(open_picker)
                        .child(icon_el(&s.assets, "ui-plus", 12.0, theme.text_muted()))
                        .child(
                            text(prompt)
                                .font(theme.ui_font(11.5, 500.0))
                                .color(theme.text_muted())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                )
                .children(with_arrows.then_some(next_btn))
                .child(clear_btn);
        }

        // Required empty CTA with prev/next arrows (matching WebView resourcePickerLabel.ts)
        return row()
            .w_full()
            .gap(5.0)
            .center_y()
            .children(with_arrows.then_some(prev_btn))
            .child(
                row()
                    .key(format!("res/empty/{node_id}/{slot_index}"))
                    .role("button")
                    .focusable(true)
                    .grow(1.0)
                    .min_w(0.0)
                    .min_h(44.0)
                    .px(12.0)
                    .py(8.0)
                    .gap(10.0)
                    .center_y()
                    .radius(8.0)
                    .fill(set_alpha(theme.accent(), 0.08))
                    .border(1.5, set_alpha(theme.accent(), 0.55))
                    .hover_border(theme.accent())
                    .hover_fill(set_alpha(theme.accent(), 0.14))
                    .cursor(Cursor::Pointer)
                    .on_press(open_picker)
                    .child(icon_el(&s.assets, "ui-plus", 15.0, theme.accent()))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(prompt)
                                    .font(theme.ui_font(12.5, 600.0))
                                    .color(theme.text())
                                    .truncate(),
                            )
                            .child(
                                text(drop_hint)
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted())
                                    .truncate(),
                            ),
                    )
                    .child(
                        el().px(10.0).py(5.0).radius(5.0).fill(theme.accent()).child(
                            text(tr("common.browse"))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.on_accent()),
                        ),
                    ),
            )
            .children(with_arrows.then_some(next_btn));
    }

    // Loaded state: [◀] [Label + ▾] [▶] [×] (+ quiet path readout when loaded from disk path)
    let nid_prev = node_id.to_string();
    let rt_prev = resource_type.to_string();
    let nid_next = node_id.to_string();
    let rt_next = resource_type.to_string();
    let nid_clear = node_id.to_string();
    let rt_clear = resource_type.to_string();

    row()
        .w_full()
        .gap(5.0)
        .center_y()
        .children(with_arrows.then(|| {
            skinned_button(
                &format!("res/prev/{node_id}/{slot_index}"),
                theme,
                &s.assets,
                ButtonLook::Soft,
                Some("ui-prev"),
                None,
                Some(28.0),
                28.0,
                13.0,
                prev_id.is_none(),
                move |s| {
                    if let Some(new_id) = &prev_id {
                        s.proto
                            .set_node_resource(&mut s.client, &nid_prev, &rt_prev, new_id, slot_index);
                        s.request_response_if_needed();
                    }
                },
            )
            .help(tr("common.previous"))
        }))
        .child(
            row()
                .key(format!("res/field/{node_id}/{slot_index}"))
                .role("button")
                .focusable(true)
                .grow(1.0)
                .min_w(0.0)
                .h(28.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(if is_missing {
                    set_alpha(theme.warning(), 0.14)
                } else {
                    set_alpha(theme.accent(), 0.10)
                })
                .border(
                    1.0,
                    if is_missing {
                        theme.warning()
                    } else {
                        set_alpha(theme.accent(), 0.45)
                    },
                )
                .hover_border(if is_missing { theme.warning() } else { theme.accent() })
                .cursor(Cursor::Pointer)
                .on_press(open_picker)
                .help(place.unwrap_or_default())
                .child(
                    text(if is_missing {
                        tr_args("effects.fileMissing", &[("name", &display_name)])
                    } else {
                        display_name
                    })
                    .font(theme.ui_font(12.0, 500.0))
                    .color(if is_missing { theme.warning() } else { theme.text() })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(icon_el(&s.assets, "ui-chevron-down", 10.5, theme.text_muted())),
        )
        .children(with_arrows.then(|| {
            skinned_button(
                &format!("res/next/{node_id}/{slot_index}"),
                theme,
                &s.assets,
                ButtonLook::Soft,
                Some("ui-next"),
                None,
                Some(28.0),
                28.0,
                13.0,
                next_id.is_none(),
                move |s| {
                    if let Some(new_id) = &next_id {
                        s.proto
                            .set_node_resource(&mut s.client, &nid_next, &rt_next, new_id, slot_index);
                        s.request_response_if_needed();
                    }
                },
            )
            .help(tr("common.next"))
        }))
        .child(
            skinned_button(
                &format!("res/clear/{node_id}/{slot_index}"),
                theme,
                &s.assets,
                ButtonLook::Soft,
                Some("ui-close"),
                None,
                Some(28.0),
                28.0,
                11.5,
                false,
                move |s| {
                    s.proto
                        .set_node_resource(&mut s.client, &nid_clear, &rt_clear, "", slot_index);
                    s.request_response_if_needed();
                },
            )
            .help(tr("common.clear")),
        )
}

#[cfg(test)]
mod tests {
    use super::name_within_pack;

    #[test]
    fn a_pack_title_is_taken_off_whatever_letters_it_has() {
        assert_eq!(name_within_pack("Plexi Pack - Bright", "plexi pack"), "Bright");
        assert_eq!(name_within_pack("Clean", "Plexi Pack"), "Clean");
        // The Kelvin sign is three bytes and lower-cases to a one-byte k: byte 1 is inside it.
        assert_eq!(name_within_pack("\u{212A} amp", "k"), "\u{212A} amp");
    }
}
