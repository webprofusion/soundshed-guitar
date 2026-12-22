//! Shared WebView-parity resource rows, thumbnails, pack headers, and inline effect resource slots.
//!
//! Used by both Tones → Library (`tones.rs`) and the Effect Resource Picker modal (`effect_panel.rs`),
//! matching `core/ui/ts/resourceBrowser/resourceRow.ts` and `core/ui/ts/resourcePickerLabel.ts`.

use crate::app_state::{AppState, ConfirmAction, DropdownItem};
use crate::i18n::{tr, tr_args};
use crate::model::{LibraryResource, ResourcePickerState};
use crate::model_ext::LocalIndexEntry;
use crate::theme::{Theme, set_alpha};
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button};
use rune::{Color, Cursor, El, SurfaceFit, col, el, row, text, text_input};
use serde_json::json;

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

/// Normalised display name for a resource category (matches `resourceRow.ts::kindName`).
pub fn format_kind_name(category: &str) -> String {
    let trimmed = category.trim();
    let norm = trimmed.to_lowercase().replace('_', " ");

    match norm.as_str() {
        "full-rig" | "full rig" | "full-rigs" | "full rigs" => tr("library.fullRigs").to_string(),
        "preamp" | "preamps" | "pre-amp" | "pre-amps" => tr("common.preamps").to_string(),
        "amp" | "amps" | "amplifier" | "amplifiers" => tr("common.amps").to_string(),
        "pedal" | "pedals" => tr("common.pedals").to_string(),
        "cab" | "cabs" | "cabinet" | "cabinets" | "cab ir" | "cab irs" => tr("library.cabs").to_string(),
        "reverb" | "reverbs" | "reverb ir" | "reverb irs" => tr("library.reverbs").to_string(),
        _ => trimmed.to_string(),
    }
}

/// Normalised kind label ("Model" or "IR") matching `resourceRow.ts::kindLabel`.
pub fn format_type_label(resource_type: &str) -> &'static str {
    if resource_type.eq_ignore_ascii_case("ir") {
        tr("common.ir")
    } else {
        tr("common.model")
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

    if n.to_lowercase().starts_with(&p.to_lowercase()) {
        let rest = n[p.len()..].trim_start_matches([' ', '-', '–', '—', ':', '_', '/', '|']);

        if !rest.is_empty() {
            return rest.to_string();
        }
    }

    n.to_string()
}

/// Shared data model for one row in either Tones → Library or the Effect Resource Picker modal.
#[derive(Clone, Debug)]
pub struct ResourceRowData {
    pub key: String,
    pub origin_is_library: bool,
    pub name: String,
    pub resource_type: String,
    pub category: String,
    pub creator: String,
    pub gear: String,
    pub tone_type: String,
    pub architecture_version: String,
    pub file_path: String,
    pub library_id: String,
    pub index_entry_id: String,
    pub index_status: String,
    pub tags: Vec<String>,
    pub input_level_dbu: Option<f64>,
    pub esr: Option<f64>,
    pub modified_ms: i64,
    pub is_indexed_only: bool,
    pub size_bytes: u64,
    pub pack_key: String,
    pub pack_title: String,
    pub image_url: String,
    pub in_use: bool,
    pub file_missing: bool,
    pub built_in: bool,
    pub origin: String,
    pub copies: usize,
    pub folder_label: String,
}

impl ResourceRowData {
    pub fn from_library(r: &LibraryResource, copies: usize) -> Self {
        let built_in = matches!(
            r.provider.trim().to_lowercase().as_str(),
            "built-in" | "builtin" | "factory"
        ) || r.origin.eq_ignore_ascii_case("built-in");
        Self {
            key: format!("lib:{}:{}", r.resource_type, r.id),
            origin_is_library: true,
            name: r.name.clone(),
            resource_type: r.resource_type.clone(),
            category: r.category.clone(),
            creator: r.creator.clone(),
            gear: r.gear.clone(),
            tone_type: r.tone_type.clone(),
            architecture_version: r.architecture_version.clone(),
            file_path: r.file_path.clone(),
            library_id: r.id.clone(),
            index_entry_id: String::new(),
            index_status: if r.file_missing {
                "missing".to_string()
            } else {
                String::new()
            },
            tags: r.tags.clone(),
            input_level_dbu: r.input_level_dbu,
            esr: r.esr,
            modified_ms: r.modified_ms as i64,
            is_indexed_only: false,
            size_bytes: r.size_bytes,
            pack_key: r.pack_key.clone(),
            pack_title: r.pack_title.clone(),
            image_url: r.image_url.clone(),
            in_use: r.in_use,
            file_missing: r.file_missing,
            built_in,
            origin: r.origin.clone(),
            copies: copies.max(1),
            folder_label: String::new(),
        }
    }

    pub fn from_index(item: &LocalIndexEntry, lib_match: Option<&LibraryResource>) -> Self {
        let display = if let Some(lr) = lib_match {
            lr.name.clone()
        } else if !item.display_name.is_empty() {
            item.display_name.clone()
        } else {
            item.name.clone()
        };
        let parent_name = std::path::Path::new(&item.path)
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let in_lib = item.already_in_library || lib_match.is_some();
        let lib_id = lib_match
            .map(|l| l.id.clone())
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| item.library_id.clone());
        Self {
            key: format!(
                "idx:{}",
                if !item.index_entry_id.is_empty() {
                    item.index_entry_id.as_str()
                } else {
                    item.path.as_str()
                }
            ),
            origin_is_library: false,
            name: display,
            resource_type: item.resource_type.clone(),
            category: lib_match
                .map(|l| l.category.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| item.category.clone()),
            creator: if !item.creator.is_empty() {
                item.creator.clone()
            } else {
                lib_match.map(|l| l.creator.clone()).unwrap_or_default()
            },
            gear: if !item.gear.is_empty() {
                item.gear.clone()
            } else {
                lib_match.map(|l| l.gear.clone()).unwrap_or_default()
            },
            tone_type: lib_match.map(|l| l.tone_type.clone()).unwrap_or_default(),
            architecture_version: item.architecture_version.clone(),
            file_path: item.path.clone(),
            library_id: lib_id,
            index_entry_id: item.index_entry_id.clone(),
            index_status: item.index_status.clone(),
            tags: if !item.tags.is_empty() {
                item.tags.clone()
            } else {
                lib_match.map(|l| l.tags.clone()).unwrap_or_default()
            },
            input_level_dbu: lib_match.and_then(|l| l.input_level_dbu),
            esr: lib_match.and_then(|l| l.esr),
            modified_ms: lib_match.map(|l| l.modified_ms as i64).unwrap_or(0),
            is_indexed_only: !in_lib,
            size_bytes: item.size_bytes,
            pack_key: String::new(),
            pack_title: String::new(),
            image_url: lib_match.map(|l| l.image_url.clone()).unwrap_or_default(),
            in_use: lib_match.is_some_and(|l| l.in_use),
            file_missing: item.index_status.eq_ignore_ascii_case("missing")
                || item.index_status.eq_ignore_ascii_case("not_found"),
            built_in: false,
            origin: lib_match.map(|l| l.origin.clone()).unwrap_or_default(),
            copies: 1,
            folder_label: parent_name,
        }
    }

    pub fn is_available(&self) -> bool {
        !self.file_missing
            && !self.index_status.eq_ignore_ascii_case("missing")
            && !self.index_status.eq_ignore_ascii_case("not_found")
            && !self.index_status.eq_ignore_ascii_case("offline")
            && !self.index_status.eq_ignore_ascii_case("moved")
    }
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
            .child(text(badge).font(theme.ui_font(9.5, 800.0)).color(theme.accent()))
    }
}

/// Collapsible pack header row shared by Tones → Library and Effect Resource Picker.
#[allow(clippy::too_many_arguments)]
pub fn build_pack_header_row(
    s: &AppState,
    theme: &Theme,
    key_prefix: &str,
    pack_key: &str,
    title: &str,
    count: usize,
    creator: &str,
    resource_type: &str,
    image_url: &str,
    open: bool,
    with_checkbox_indent: bool,
    on_toggle: impl Fn(&mut AppState) + 'static,
) -> El {
    let count_str = if resource_type.eq_ignore_ascii_case("ir") || resource_type.eq_ignore_ascii_case("mixed") {
        tr_args("library.itemCount", &[("count", &count)])
    } else {
        tr_args("library.modelCount", &[("count", &count)])
    };
    let sub = if creator.is_empty() {
        count_str
    } else {
        format!("{} · {count_str}", tr_args("common.by", &[("author", &creator)]))
    };
    let mut thumb = build_resource_thumbnail(s, theme, resource_type, image_url);

    if with_checkbox_indent {
        thumb = thumb.ml(24.0);
    }

    row()
        .key(format!("{key_prefix}/pack/{pack_key}"))
        .role("button")
        .focusable(true)
        .w_full()
        .h(48.0)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(theme.card())
        .hover_fill(theme.elevated())
        .cursor(Cursor::Pointer)
        .on_press(on_toggle)
        .child(thumb)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title)
                        .font(theme.ui_font(12.5, 500.0))
                        .color(theme.text())
                        .truncate(),
                )
                .child(
                    text(sub)
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted())
                        .truncate(),
                ),
        )
        .child(icon_el(
            &s.assets,
            if open { "ui-caret-up" } else { "ui-caret" },
            12.0,
            theme.text_secondary(),
        ))
        .help(if open {
            tr("tones.closePack")
        } else {
            tr("common.openPack")
        })
}

/// Which surface is hosting a `ResourceRowData`.
#[derive(Clone)]
pub enum ResourceRowHost {
    /// Tones → Library (`page` mode): checkbox, drag-to-chain, ▶ auditions in chain.
    LibraryPage {
        checked: bool,
        listening: bool,
        can_listen: bool,
    },
    /// Effect Resource Picker (`pick` mode): no checkbox, single-click previews in slot, double-click commits.
    EffectPicker {
        node_id: String,
        resource_type: String,
        resource_index: i32,
        selected: bool,
        for_cab_match: bool,
    },
}

pub type RowActionCb = Box<dyn Fn(&mut AppState)>;
pub type RowTagCb = Box<dyn Fn(&mut AppState, String)>;

pub struct ResourceRowCallbacks {
    pub on_listen: RowActionCb,
    pub on_toggle_expand: RowActionCb,
    pub on_start_edit: RowActionCb,
    pub on_filter_creator: Option<RowActionCb>,
    pub on_filter_tag: Option<RowTagCb>,
    pub on_toggle_check: Option<RowActionCb>,
}

/// Unified WebView-parity resource row (`resourceRow.ts`):
/// `[checkbox (page only)] [36×36 thumb] [title + badges / dot-separated meta] [＋/In library] [▶] [★] [ℹ] [⋯]`
/// followed by an expandable inline Details & Edit panel when `expanded` is true.
#[allow(clippy::too_many_arguments)]
pub fn build_resource_row(
    s: &AppState,
    theme: &Theme,
    key_prefix: &str,
    r: &ResourceRowData,
    display_title: &str,
    group_member: bool,
    hide_kind: bool,
    expanded: bool,
    editing: bool,
    host: ResourceRowHost,
    cb: ResourceRowCallbacks,
) -> El {
    let available = r.is_available();
    let is_fav = (!r.library_id.is_empty() && s.client.ext.resource_favorites.contains(&r.library_id))
        || (!r.index_entry_id.is_empty() && s.client.ext.resource_favorites.contains(&r.index_entry_id));
    let in_library = r.origin_is_library || !r.is_indexed_only;

    let (is_selected, is_checked, is_listening, can_listen, is_page_mode) = match &host {
        ResourceRowHost::LibraryPage {
            checked,
            listening,
            can_listen,
        } => (false, *checked, *listening, *can_listen, true),
        ResourceRowHost::EffectPicker { selected, .. } => (*selected, false, *selected, available, false),
    };

    let text_primary = if is_page_mode { theme.text() } else { theme.modal_text() };
    let text_secondary = if is_page_mode {
        theme.text_secondary()
    } else {
        theme.modal_text_secondary()
    };
    let text_muted = if is_page_mode {
        theme.text_muted()
    } else {
        theme.modal_text_muted()
    };
    let border_col = if is_page_mode {
        theme.border()
    } else {
        theme.modal_border()
    };

    // 1. Title + inline badges (`N copies`, `Not found`/`Moved`/`Drive not connected`, `In use`)
    let mut title_line = row().w_full().center_y().gap(6.0).child(
        text(display_title)
            .font(theme.ui_font(12.0, if is_selected { 600.0 } else { 500.0 }))
            .color(if is_selected {
                theme.accent()
            } else if !available {
                text_muted
            } else {
                text_primary
            })
            .truncate()
            .min_w(0.0),
    );

    if r.copies > 1 {
        title_line = title_line.child(
            el().px(5.0)
                .py(1.0)
                .radius(4.0)
                .fill(set_alpha(text_primary, 0.08))
                .child(
                    text(tr_args("library.copyCount", &[("count", &r.copies)]))
                        .font(theme.ui_font(9.0, 600.0))
                        .color(text_secondary),
                ),
        );
    }

    if r.file_missing
        || r.index_status.eq_ignore_ascii_case("missing")
        || r.index_status.eq_ignore_ascii_case("not_found")
    {
        title_line = title_line.child(
            el().px(5.0)
                .py(1.0)
                .radius(4.0)
                .fill(set_alpha(theme.warning(), 0.18))
                .child(
                    text(tr("library.notFound"))
                        .font(theme.ui_font(9.0, 700.0))
                        .color(theme.warning()),
                ),
        );
    } else if r.index_status.eq_ignore_ascii_case("moved") {
        title_line = title_line.child(
            el().px(5.0)
                .py(1.0)
                .radius(4.0)
                .fill(set_alpha(theme.warning(), 0.18))
                .child(
                    text(tr("library.moved"))
                        .font(theme.ui_font(9.0, 700.0))
                        .color(theme.warning()),
                ),
        );
    } else if r.index_status.eq_ignore_ascii_case("offline") {
        title_line = title_line.child(
            el().px(5.0)
                .py(1.0)
                .radius(4.0)
                .fill(set_alpha(theme.warning(), 0.18))
                .child(
                    text(tr("library.driveNotConnected"))
                        .font(theme.ui_font(9.0, 700.0))
                        .color(theme.warning()),
                ),
        );
    }

    if r.in_use {
        title_line = title_line.child(
            el().px(5.0).py(1.0).radius(4.0).fill(theme.accent_tint()).child(
                text(tr("common.inUse2"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.accent()),
            ),
        );
    }

    // 2. Quiet dot-separated metadata line (matching resourceRow.ts::renderMeta)
    let mut meta_parts: Vec<String> = Vec::new();
    let kind_seg = {
        let mut ks = Vec::new();

        if !hide_kind {
            ks.push(format_type_label(&r.resource_type).to_string());
        }

        if !r.category.is_empty() {
            ks.push(format_kind_name(&r.category));
        }

        ks.join(" · ")
    };

    if !kind_seg.is_empty() {
        meta_parts.push(kind_seg);
    }

    if !r.creator.is_empty() {
        meta_parts.push(tr_args("common.by", &[("author", &r.creator)]));
    }

    if !r.architecture_version.is_empty() {
        meta_parts.push(r.architecture_version.clone());
    }

    if !r.gear.is_empty() && !display_title.to_lowercase().contains(&r.gear.to_lowercase()) {
        meta_parts.push(r.gear.clone());
    }

    if !r.tone_type.is_empty() {
        meta_parts.push(r.tone_type.replace('_', " "));
    }

    if !r.tags.is_empty() {
        let t_str = r.tags.iter().take(4).map(|t| t.as_str()).collect::<Vec<_>>().join(", ");
        meta_parts.push(t_str);
    }

    if !r.folder_label.is_empty() {
        meta_parts.push(tr_args("library.in", &[("folderLabel", &r.folder_label)]));
    }

    let meta_str = meta_parts.join(" · ");

    // 3. Right action cluster (`resourceRow.ts::renderActions`):
    //    [＋ / In library (files only)] [▶ Listen] [★ Favourite] [ℹ Details] [⋯ Menu]
    let mut actions = row().gap(2.0).center_y();

    // Add to library / In library indicator for folder-origin rows
    if !r.origin_is_library && available {
        if in_library {
            actions = actions.child(
                text(tr("library.inLibrary"))
                    .font(theme.ui_font(9.5, 500.0))
                    .color(text_muted)
                    .px(6.0),
            );
        } else {
            let rpath_add = r.file_path.clone();
            let rtype_add = r.resource_type.clone();
            let rname_add = r.name.clone();
            actions = actions.child(
                el().key(format!("{key_prefix}/add/{}", r.key))
                    .role("button")
                    .focusable(true)
                    .size(28.0, 28.0)
                    .center()
                    .radius(5.0)
                    .hover_fill(set_alpha(text_primary, 0.08))
                    .cursor(Cursor::Pointer)
                    .help(tr("library.addToLibrary"))
                    .on_press(move |s: &mut AppState| {
                        if !rpath_add.is_empty() {
                            s.proto
                                .save_local_library_resource(&rpath_add, &rtype_add, &rname_add, false);
                            s.client
                                .set_toast(tr_args("tones.addedToLibrary", &[("rnameAdd", &rname_add)]));
                        }
                    })
                    .child(icon_el(&s.assets, "ui-plus", 13.0, text_muted)),
            );
        }
    }

    // ▶ Listen / Preview in slot
    let listen_help = if is_page_mode {
        tr("library.listenToItInThe")
    } else {
        tr("library.listenToItInThis")
    };
    let on_listen = cb.on_listen;
    actions = actions.child(
        el().key(format!("{key_prefix}/listen/{}", r.key))
            .role("button")
            .focusable(true)
            .size(28.0, 28.0)
            .center()
            .radius(5.0)
            .fill(if is_listening {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(set_alpha(text_primary, 0.08))
            .opacity(if can_listen { 1.0 } else { 0.3 })
            .cursor(if can_listen { Cursor::Pointer } else { Cursor::Default })
            .help(listen_help)
            .on_press(move |s: &mut AppState| {
                if can_listen {
                    on_listen(s);
                }
            })
            .child(icon_el(
                &s.assets,
                "ui-play",
                12.5,
                if is_listening { theme.accent() } else { text_muted },
            )),
    );

    // ★ / ☆ Favourite (stars library entries or indexed folder files directly; only unindexed files import first)
    let rid_fav = r.library_id.clone();
    let idx_fav = r.index_entry_id.clone();
    let fpath_fav = r.file_path.clone();
    let rtype_fav = r.resource_type.clone();
    let rname_fav = r.name.clone();
    let can_fav = available || r.origin_is_library;
    actions = actions.child(
        el().key(format!("{key_prefix}/fav/{}", r.key))
            .role("button")
            .focusable(true)
            .size(28.0, 28.0)
            .center()
            .radius(5.0)
            .hover_fill(set_alpha(text_primary, 0.08))
            .opacity(if can_fav { 1.0 } else { 0.3 })
            .cursor(if can_fav { Cursor::Pointer } else { Cursor::Default })
            .help(if is_fav {
                tr("common.removeFromFavourites")
            } else {
                tr("common.addToFavourites")
            })
            .on_press(move |s: &mut AppState| {
                if !can_fav {
                    return;
                }

                if is_fav {
                    if !rid_fav.is_empty() && s.client.ext.resource_favorites.remove(&rid_fav) {
                        s.proto.send(
                            "setResourceFavorite",
                            json!({ "resourceId": rid_fav, "favorite": false }),
                        );
                    }

                    if !idx_fav.is_empty() && s.client.ext.resource_favorites.remove(&idx_fav) {
                        s.proto.send(
                            "setResourceFavorite",
                            json!({ "resourceId": idx_fav, "favorite": false }),
                        );
                    }

                    s.resource_picker_index_sig.clear();
                    s.client.ext.local_index.last_query_sig.clear();
                } else if !rid_fav.is_empty() {
                    s.client.ext.resource_favorites.insert(rid_fav.clone());
                    s.proto.send(
                        "setResourceFavorite",
                        json!({ "resourceId": rid_fav, "favorite": true }),
                    );
                    s.resource_picker_index_sig.clear();
                    s.client.ext.local_index.last_query_sig.clear();
                } else if !idx_fav.is_empty() {
                    s.client.ext.resource_favorites.insert(idx_fav.clone());
                    s.proto.send(
                        "setResourceFavorite",
                        json!({ "resourceId": idx_fav, "favorite": true }),
                    );
                    s.resource_picker_index_sig.clear();
                    s.client.ext.local_index.last_query_sig.clear();
                } else if !fpath_fav.is_empty() {
                    // Unindexed file: add to library and mark favourite
                    s.proto
                        .save_local_library_resource(&fpath_fav, &rtype_fav, &rname_fav, true);
                    s.client
                        .set_toast(tr_args("tones.addedToLibrary", &[("rnameAdd", &rname_fav)]));
                }
            })
            .child(icon_el(
                &s.assets,
                if is_fav { "ui-star-filled" } else { "ui-star" },
                13.5,
                if is_fav { theme.preset_favorite() } else { text_muted },
            )),
    );

    // ℹ Details toggle
    let on_toggle_expand = cb.on_toggle_expand;
    actions = actions.child(
        el().key(format!("{key_prefix}/info/{}", r.key))
            .role("button")
            .focusable(true)
            .size(28.0, 28.0)
            .center()
            .radius(5.0)
            .fill(if expanded {
                set_alpha(text_primary, 0.1)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(set_alpha(text_primary, 0.08))
            .cursor(Cursor::Pointer)
            .help(if expanded {
                tr("library.hideDetails")
            } else {
                tr("library.showDetails")
            })
            .on_press(move |s: &mut AppState| on_toggle_expand(s))
            .child(icon_el(
                &s.assets,
                "ui-info",
                13.5,
                if expanded { text_primary } else { text_muted },
            )),
    );

    // ⋯ More actions dropdown (`resourceRowMenu`: Edit…, Add to library, Show in folder, Copy path, Delete… / Remove from index…)
    let mut menu_items: Vec<DropdownItem> = Vec::new();
    let mut menu_actions: Vec<&'static str> = Vec::new();

    if !r.built_in && (r.origin_is_library || available) {
        menu_items.push(DropdownItem::new(tr("library.edit2"), false));
        menu_actions.push("edit");
    }

    if !r.origin_is_library && !in_library && available {
        menu_items.push(DropdownItem::new(tr("library.addToLibrary"), false));
        menu_actions.push("add");
    }

    if !r.file_path.is_empty() {
        if available {
            menu_items.push(DropdownItem::new(tr("library.showInFolder"), false));
            menu_actions.push("reveal");
        }

        menu_items.push(DropdownItem::new(tr("library.copyPath"), false));
        menu_actions.push("copyPath");
    }

    if r.origin_is_library && !r.built_in && !r.library_id.is_empty() {
        if r.in_use {
            let mut item = DropdownItem::new(format!("{} ({})", tr("common.delete3"), tr("common.inUse2")), false);
            item.disabled = true;
            menu_items.push(item);
            menu_actions.push("noop");
        } else {
            menu_items.push(DropdownItem::new(tr("common.delete3"), false));
            menu_actions.push("delete");
        }
    } else if !r.origin_is_library
        && !r.index_entry_id.is_empty()
        && (r.file_missing || r.index_status.eq_ignore_ascii_case("moved"))
    {
        menu_items.push(DropdownItem::new(tr("library.removeFromIndex"), false));
        menu_actions.push("removeFromIndex");
    }

    if !menu_items.is_empty() {
        let on_start_edit = cb.on_start_edit;
        let fpath_m = r.file_path.clone();
        let rtype_m = r.resource_type.clone();
        let rname_m = r.name.clone();
        let rid_m = r.library_id.clone();
        actions = actions.child(
            crate::ui::widgets::icon_dropdown(
                &format!("{key_prefix}/menu/{}", r.key),
                s,
                theme,
                "ui-more",
                26.0,
                26.0,
                13.0,
                menu_items,
                move |s, idx| match menu_actions.get(idx).copied() {
                    Some("edit") => on_start_edit(s),
                    Some("add") => {
                        if !fpath_m.is_empty() {
                            s.proto.save_local_library_resource(&fpath_m, &rtype_m, &rname_m, false);
                            s.client
                                .set_toast(tr_args("tones.addedToLibrary", &[("rnameAdd", &rname_m)]));
                        }
                    }
                    Some("reveal") => {
                        s.proto.reveal_file_in_folder(&fpath_m);
                    }
                    Some("copyPath") => {
                        if copy_text_to_clipboard(&fpath_m) {
                            s.client.set_toast(tr("library.pathCopied").to_string());
                        } else {
                            s.client.set_toast(tr("library.copyPathFailed").to_string());
                        }
                    }
                    Some("delete") => {
                        s.ask_confirm(
                            tr("tones.deleteLibraryResource"),
                            tr_args("tones.removeFromYourResourceLibrary", &[("rnameDel", &rname_m)]),
                            tr("common.delete"),
                            ConfirmAction::DeleteLibraryResource(rtype_m.clone(), rid_m.clone()),
                        );
                    }
                    Some("removeFromIndex") => {
                        s.proto.remove_missing_local_index_entries();
                        s.client.set_toast(tr("tones.removedMissingFolderEntries").to_string());
                    }
                    _ => {}
                },
            )
            .help(tr("library.moreActions")),
        );
    }

    // 4. Assemble main row body
    let mut main_row = row()
        .w_full()
        .min_h(44.0)
        .pl(if group_member { 28.0 } else { 10.0 })
        .pr(6.0)
        .py(5.0)
        .gap(10.0)
        .center_y();

    // Checkbox (Library page mode only)
    if let Some(on_chk) = cb.on_toggle_check {
        main_row = main_row.child(
            el().key(format!("{key_prefix}/chk/{}", r.key))
                .role("checkbox")
                .focusable(true)
                .size(18.0, 18.0)
                .min_w(18.0)
                .center()
                .radius(4.0)
                .fill(if is_checked { theme.accent() } else { theme.input() })
                .border(
                    1.5,
                    if is_checked {
                        theme.accent()
                    } else {
                        theme.border_medium()
                    },
                )
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| on_chk(s))
                .child(if is_checked {
                    text("✓").font(theme.ui_font(11.0, 800.0)).color(theme.on_accent())
                } else {
                    el()
                }),
        );
    }

    // Thumbnail (omitted for pack members, matching WebView resourceRow.ts:556)
    if !group_member {
        main_row = main_row.child(build_resource_thumbnail(s, theme, &r.resource_type, &r.image_url));
    }

    // Info column (title + meta), wired with click/double-click/drag depending on host mode
    let mut info_col = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .cursor(Cursor::Pointer)
        .child(title_line)
        .child(if !meta_str.is_empty() {
            text(meta_str)
                .font(theme.ui_font(10.5, 400.0))
                .color(text_muted)
                .truncate()
        } else {
            el()
        });

    match &host {
        ResourceRowHost::LibraryPage { .. } => {
            let drag = crate::app_state::LibraryResourceDrag {
                resource_type: r.resource_type.clone(),
                library_id: r.library_id.clone(),
                file_path: r.file_path.clone(),
                name: r.name.clone(),
                category: r.category.clone(),
                indexed_only: r.is_indexed_only,
            };
            let drag_start = drag.clone();
            let rkey_dbl = r.key.clone();
            let rid_dbl = r.library_id.clone();
            let rtype_dbl = r.resource_type.clone();
            info_col = info_col
                .on_double_press(move |s: &mut AppState| {
                    if s.tones_lib_expanded_id.as_deref() == Some(rkey_dbl.as_str()) {
                        s.tones_lib_expanded_id = None;
                    } else {
                        s.tones_lib_expanded_id = Some(rkey_dbl.clone());

                        if !rid_dbl.is_empty() {
                            s.proto.query_resource_usage(&rtype_dbl, &rid_dbl);
                        }
                    }
                })
                .drag_payload(drag)
                .drag_preview_label(r.name.clone())
                .on_payload_drag_start(move |s: &mut AppState, _p, _tx| s.dragging_library = Some(drag_start.clone()))
                .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                    s.dragging_library = None;
                    s.library_drop_hover = None;
                });
        }
        ResourceRowHost::EffectPicker {
            node_id,
            resource_type,
            resource_index,
            for_cab_match,
            ..
        } => {
            let nid = node_id.clone();
            let nid_dbl = node_id.clone();
            let rt = resource_type.clone();
            let rt_dbl = resource_type.clone();
            let ridx = *resource_index;
            let cab_match = *for_cab_match;
            let rid = r.library_id.clone();
            let rid_dbl = r.library_id.clone();
            let fp = r.file_path.clone();
            let fp_dbl = r.file_path.clone();
            let is_lib = r.origin_is_library;
            info_col = info_col
                .on_press(move |s: &mut AppState| {
                    if cab_match {
                        s.client.ext.simple_cab_match_preset_id = s.client.active_preset_id.clone();

                        if !rid.is_empty() {
                            s.proto.match_simple_cab_to_ir(&rid);
                        } else {
                            s.proto.send(
                                "matchSimpleCabToIr",
                                json!({ "requestId": "match-cab", "filePath": fp }),
                            );
                        }

                        s.resource_picker_for_cab_match = false;
                        s.client.set_toast(tr("effects.matchingSimpleCabToIr").to_string());
                        s.resource_picker = None;
                    } else if is_lib && !rid.is_empty() {
                        s.proto.set_node_resource(&mut s.client, &nid, &rt, &rid, ridx);
                        s.request_response_if_needed();
                    } else {
                        s.proto
                            .set_node_resource_with_path(&mut s.client, &nid, &rt, &rid, &fp, ridx);
                        s.request_response_if_needed();
                    }
                })
                .on_double_press(move |s: &mut AppState| {
                    if cab_match {
                        s.client.ext.simple_cab_match_preset_id = s.client.active_preset_id.clone();

                        if !rid_dbl.is_empty() {
                            s.proto.match_simple_cab_to_ir(&rid_dbl);
                        } else {
                            s.proto.send(
                                "matchSimpleCabToIr",
                                json!({ "requestId": "match-cab", "filePath": fp_dbl }),
                            );
                        }

                        s.client.set_toast(tr("effects.matchingSimpleCabToIr").to_string());
                    } else if is_lib && !rid_dbl.is_empty() {
                        s.proto
                            .set_node_resource(&mut s.client, &nid_dbl, &rt_dbl, &rid_dbl, ridx);
                        s.request_response_if_needed();
                    } else {
                        s.proto
                            .set_node_resource_with_path(&mut s.client, &nid_dbl, &rt_dbl, &rid_dbl, &fp_dbl, ridx);
                        s.request_response_if_needed();
                    }

                    s.resource_picker = None;
                    s.resource_picker_for_cab_match = false;
                });
        }
    }

    main_row = main_row.child(info_col).child(actions);

    let mut card = col()
        .key(format!("{key_prefix}/row/{}", r.key))
        .w_full()
        .radius(6.0)
        .fill(if is_checked || is_selected {
            theme.accent_tint()
        } else if is_page_mode {
            theme.card()
        } else {
            set_alpha(theme.modal_bg_raised(), 0.55)
        })
        .hover_fill(if is_checked || is_selected {
            theme.accent_tint()
        } else {
            set_alpha(text_primary, 0.05)
        })
        .border(
            if is_listening || is_selected { 1.0 } else { 0.0 },
            if is_checked || expanded || is_listening || is_selected {
                set_alpha(theme.accent(), 0.5)
            } else {
                Color::TRANSPARENT
            },
        )
        .child(main_row);

    // 5. Expandable Details & Edit Drawer (matching libraryDetails.ts)
    if expanded {
        let mut details = col()
            .w_full()
            .pl(if group_member { 28.0 } else { 20.0 })
            .pr(12.0)
            .pb(10.0)
            .gap(6.0)
            .child(el().w_full().h(1.0).fill(border_col));

        // Technical specs line (size, input calibration, ESR, origin)
        let mut specs: Vec<String> = Vec::new();
        let sz = format_size_bytes(r.size_bytes);

        if !sz.is_empty() {
            specs.push(sz);
        }

        if let Some(cal) = r.input_level_dbu {
            specs.push(tr_args("tones.calDbu", &[("cal", &format!("{:+.1}", cal))]));
        }

        if let Some(esr) = r.esr {
            specs.push(tr_args("tones.esr", &[("esr", &format!("{:.4}", esr))]));
        }

        if !r.origin.is_empty() {
            specs.push(r.origin.clone());
        }

        if !specs.is_empty() {
            details = details.child(
                text(specs.join(" · "))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(text_secondary),
            );
        }

        // File path + Copy Path + Show in Folder
        if !r.file_path.is_empty() {
            let fp_copy = r.file_path.clone();
            let fp_rev = r.file_path.clone();
            details = details.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        text(tr_args("tones.path", &[("filePath", &r.file_path)]))
                            .font(theme.ui_font(10.0, 400.0))
                            .color(text_muted)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(skinned_button(
                        &format!("{key_prefix}/det-copy/{}", r.key),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-copy"),
                        Some(tr("library.copyPath")),
                        None,
                        22.0,
                        9.5,
                        false,
                        move |s| {
                            if copy_text_to_clipboard(&fp_copy) {
                                s.client.set_toast(tr("library.pathCopied").to_string());
                            } else {
                                s.client.set_toast(tr("library.copyPathFailed").to_string());
                            }
                        },
                    ))
                    .child(skinned_button(
                        &format!("{key_prefix}/det-rev/{}", r.key),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-folder"),
                        Some(tr("library.showInFolder")),
                        None,
                        22.0,
                        9.5,
                        !available,
                        move |s| {
                            s.proto.reveal_file_in_folder(&fp_rev);
                        },
                    )),
            );
        }

        // Usage readout (when queried)
        if !s.client.ext.resource_usage_text.is_empty()
            && !r.library_id.is_empty()
            && s.client.ext.resource_usage_id == r.library_id
        {
            details = details.child(
                text(tr_args(
                    "tones.usage",
                    &[("resourceUsageText", &s.client.ext.resource_usage_text)],
                ))
                .font(theme.ui_font(10.5, 500.0))
                .color(text_secondary)
                .w_full()
                .wrap(),
            );
        }

        // Clickable creator / tag pills
        if !r.tags.is_empty() || !r.creator.is_empty() {
            let mut pills = row().w_full().gap(5.0).center_y().flex_wrap();

            if let Some(on_cr) = cb.on_filter_creator
                && !r.creator.is_empty()
            {
                pills = pills.child(
                    el().px(7.0)
                        .py(2.0)
                        .radius(10.0)
                        .fill(theme.accent_tint())
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| on_cr(s))
                        .child(
                            text(tr_args("common.by", &[("author", &r.creator)]))
                                .font(theme.ui_font(9.5, 600.0))
                                .color(theme.accent()),
                        ),
                );
            }

            let tag_cb_rc = cb.on_filter_tag.map(std::rc::Rc::new);

            for tg in &r.tags {
                let tg_c = tg.clone();
                let mut chip = el()
                    .px(7.0)
                    .py(2.0)
                    .radius(10.0)
                    .fill(set_alpha(text_primary, 0.08))
                    .child(
                        text(format!("#{tg}"))
                            .font(theme.ui_font(9.5, 500.0))
                            .color(text_secondary),
                    );

                if let Some(ref f) = tag_cb_rc {
                    let f_cl = f.clone();
                    chip = chip
                        .cursor(Cursor::Pointer)
                        .hover_fill(theme.accent_tint())
                        .on_press(move |s: &mut AppState| f_cl(s, tg_c.clone()));
                }

                pills = pills.child(chip);
            }

            details = details.child(pills);
        }

        // Inline Edit form (Name, Category, Tags)
        if editing {
            let save_rid = r.library_id.clone();
            let save_rt = r.resource_type.clone();
            let save_ieid = r.index_entry_id.clone();
            let save_indexed = r.is_indexed_only;
            let edit_name_ref = if is_page_mode {
                &s.tones_lib_edit_name
            } else {
                &s.rp_edit_name
            };
            let edit_tags_ref = if is_page_mode {
                &s.tones_lib_edit_tags
            } else {
                &s.rp_edit_tags
            };
            let edit_cat_ref = if is_page_mode {
                &s.tones_lib_edit_category
            } else {
                &s.rp_edit_category
            };
            details = details.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .flex_wrap()
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(110.0)
                            .h(26.0)
                            .px(6.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, border_col)
                            .child(
                                text_input(edit_name_ref, theme.ui_font(10.5, 500.0))
                                    .single_line()
                                    .label(tr("common.resourceName"))
                                    .placeholder(tr("common.name"), text_muted)
                                    .color(text_primary)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(move |s: &mut AppState| {
                                        if is_page_mode {
                                            &mut s.tones_lib_edit_name
                                        } else {
                                            &mut s.rp_edit_name
                                        }
                                    }),
                            ),
                    )
                    .child(
                        row()
                            .w(96.0)
                            .h(26.0)
                            .px(6.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, border_col)
                            .child(
                                text_input(edit_cat_ref, theme.ui_font(10.5, 400.0))
                                    .single_line()
                                    .label(tr("common.category"))
                                    .placeholder(tr("common.category"), text_muted)
                                    .color(text_primary)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(move |s: &mut AppState| {
                                        if is_page_mode {
                                            &mut s.tones_lib_edit_category
                                        } else {
                                            &mut s.rp_edit_category
                                        }
                                    }),
                            ),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(120.0)
                            .h(26.0)
                            .px(6.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, border_col)
                            .child(
                                text_input(edit_tags_ref, theme.ui_font(10.5, 400.0))
                                    .single_line()
                                    .label(tr("common.commaSeparatedTags"))
                                    .placeholder(tr("common.commaSeparatedTags"), text_muted)
                                    .color(text_primary)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(move |s: &mut AppState| {
                                        if is_page_mode {
                                            &mut s.tones_lib_edit_tags
                                        } else {
                                            &mut s.rp_edit_tags
                                        }
                                    }),
                            ),
                    )
                    .child(skinned_button(
                        &format!("{key_prefix}/ed-save/{}", r.key),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(tr("common.save")),
                        None,
                        26.0,
                        10.0,
                        false,
                        move |s| {
                            let (nm, tags_raw, cat) = if is_page_mode {
                                (
                                    s.tones_lib_edit_name.text.trim().to_string(),
                                    s.tones_lib_edit_tags.text.clone(),
                                    s.tones_lib_edit_category.text.trim().to_string(),
                                )
                            } else {
                                (
                                    s.rp_edit_name.text.trim().to_string(),
                                    s.rp_edit_tags.text.clone(),
                                    s.rp_edit_category.text.trim().to_string(),
                                )
                            };
                            let tags: Vec<String> = tags_raw
                                .split(',')
                                .map(|x| x.trim().to_string())
                                .filter(|x| !x.is_empty())
                                .collect();

                            if !save_indexed && !save_rid.is_empty() {
                                s.proto.update_library_resource(&save_rt, &save_rid, &nm, &tags);

                                if !cat.is_empty() {
                                    s.proto.update_library_resource_category(&save_rt, &save_rid, &cat);
                                }
                            } else if !save_ieid.is_empty() {
                                s.proto.update_local_index_entry(&save_ieid, &nm, &tags);
                            }

                            if is_page_mode {
                                s.tones_lib_editing_id = None;
                            } else {
                                s.rp_editing_meta_id = None;
                            }

                            s.client.set_toast(tr("common.saved").to_string());
                        },
                    ))
                    .child(skinned_button(
                        &format!("{key_prefix}/ed-can/{}", r.key),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(26.0),
                        26.0,
                        10.0,
                        false,
                        move |s| {
                            if is_page_mode {
                                s.tones_lib_editing_id = None;
                            } else {
                                s.rp_editing_meta_id = None;
                            }
                        },
                    )),
            );
        }

        card = card.child(details);
    }

    card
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

    let nid_open = node_id.to_string();
    let rt_open = resource_type.to_string();
    let cid_open = cur_id.clone();
    let fp_open = cur_file_path.clone();
    let cat_open = slot_category;

    let open_picker = move |s: &mut AppState| {
        s.close_all_popovers();
        s.resource_search = crate::text_field::TextEdit::new("");
        s.resource_picker_for_cab_match = false;
        s.resource_picker_index_sig.clear();
        s.resource_picker = Some(ResourcePickerState {
            node_id: nid_open.clone(),
            resource_type: rt_open.clone(),
            resource_index: slot_index,
            search: String::new(),
            category: cat_open.clone(),
            original_resource_id: cid_open.clone(),
            original_file_path: fp_open.clone(),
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
                .child(prev_btn)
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
                .child(next_btn)
                .child(clear_btn);
        }

        // Required empty CTA with prev/next arrows & disabled clear (matching WebView resourcePickerLabel.ts)
        return row()
            .w_full()
            .gap(5.0)
            .center_y()
            .child(prev_btn)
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
            .child(next_btn)
            .child(clear_btn);
    }

    // Loaded state: [◀] [Label + ▾] [▶] [×] (+ quiet path readout when loaded from disk path)
    let nid_prev = node_id.to_string();
    let rt_prev = resource_type.to_string();
    let nid_next = node_id.to_string();
    let rt_next = resource_type.to_string();
    let nid_clear = node_id.to_string();
    let rt_clear = resource_type.to_string();

    let controls = row()
        .w_full()
        .gap(5.0)
        .center_y()
        .child(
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
            .help(tr("common.previous")),
        )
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
        .child(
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
            .help(tr("common.next")),
        )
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
        );

    if lib_entry.is_none() && !cur_file_path.is_empty() {
        col().w_full().gap(3.0).child(controls).child(
            text(cur_file_path)
                .font(theme.ui_font(9.5, 400.0))
                .color(theme.text_muted())
                .truncate(),
        )
    } else {
        controls
    }
}
