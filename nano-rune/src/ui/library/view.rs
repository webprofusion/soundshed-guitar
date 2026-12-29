//! The page and the dialog's Library tab: the rail beside the toolbar, the list and what is
//! under it, and what pressing a row does in each (`models/page.ts`, `resourceBrowser/pickerLibraryView.ts`).

use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use std::rc::Rc;

use rune::{El, GrowthSpec, Tx, col, el, text};
use serde_json::json;

use super::chrome::Ink;
use super::listing::{Empty, Line, Listing};
use super::row::{LibRow, norm_path};
use super::row_view::{build_dir, build_pack, build_row, highlight};
use super::{
    Surface, actions, bulk, clear_filters, collections, details_pack, edit, folders, list, list_mut, listing, popovers,
    tag_manager, toolbar,
};
use crate::app_state::{AppState, OpenForm};
use crate::i18n::tr;
use crate::model::ResourcePickerState;
use crate::model_ext::CabJob;
use crate::theme::Theme;
use crate::ui::side_menu::with_menu;
use crate::ui::tones::{audition_row, build_audition_bar};
use crate::ui::widgets::{ButtonLook, skinned_button};

/// How many lines before the end of the list the next files are asked for.
const NEAR_END: usize = 20;

pub fn build_page(s: &AppState, theme: &Theme) -> El {
    build(s, theme, Surface::Page)
}

pub fn build(s: &AppState, theme: &Theme, on: Surface) -> El {
    let page = on == Surface::Page;
    let phone = page && s.is_phone();
    let frame = col()
        .grow(1.0)
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .px(if page && !phone { 14.0 } else { 10.0 })
        .pt(match (phone, page) {
            (true, _) => 6.0,
            (_, true) => 12.0,
            _ => 10.0,
        })
        .pb(8.0)
        .gap(8.0);

    if let Some(collection) = collections::shown(s, on) {
        if phone {
            let main = frame.child(collections::build(s, theme, collection, None));
            return under_bar(toolbar::phone_bar(s, theme, false), main);
        }

        let places = toolbar::places_button(s, theme, on);
        let main = frame.child(collections::build(s, theme, collection, places));
        return if s.is_wide() {
            with_menu(theme, false, super::rail::build_rail(s, theme, on), main)
        } else {
            main
        };
    }

    let all = listing(s, on);
    let mut main = frame
        .children((!phone).then(|| toolbar::build_toolbar(s, theme, on, &all)))
        .children(toolbar::build_chips(s, theme, on))
        .children(toolbar::build_path(s, theme, on, &all));

    if page {
        main = main.children(build_audition_bar(s, theme, &all));
    }

    main = main.child(build_list(s, theme, on, all.clone()));

    if page {
        main = main.children(bulk::build_bar(s, theme));
    }

    if phone {
        return under_bar(toolbar::phone_bar(s, theme, true), main);
    }

    if s.is_wide() {
        with_menu(theme, false, super::rail::build_rail(s, theme, on), main)
    } else {
        main
    }
}

fn under_bar(bar: El, main: El) -> El {
    col().w_full().grow(1.0).min_h(0.0).child(bar).child(main)
}

fn build_line(s: &AppState, theme: &Theme, on: Surface, all: &Listing, line: &Line) -> El {
    match line {
        Line::Row { at, title } => build_row(s, theme, on, &all.rows[*at], title.as_deref()),
        Line::Dir { name, path } => build_dir(s, theme, on, name, path),
        Line::Pack(p) => build_pack(s, theme, on, all, p),
        Line::PackTabs { pack, details } => details_pack::build_pack_tabs(s, theme, on, all, pack, *details),
        Line::PackDetails(p) => details_pack::build_pack_details(s, theme, on, all, p),
        Line::Foot(t) => el()
            .w_full()
            .py(10.0)
            .center()
            .child(text(t).font(theme.ui_font(11.0, 400.0)).color(Ink::on(theme, on).muted)),
    }
}

/// The element key of a line, by which it is scrolled to.
fn line_id(prefix: &str, all: &Listing, line: &Line) -> String {
    match (line, all.line_key(line)) {
        (Line::Pack(p), _) => format!("{prefix}/pack/{}", p.key),
        (_, Some(key)) => format!("{prefix}/row/{key}"),
        (Line::PackTabs { pack, .. }, _) => format!("{prefix}/pack-tabs/{}", pack.key),
        (Line::PackDetails(p), _) => format!("{prefix}/pack-details/{}", p.key),
        _ => format!("{prefix}/foot"),
    }
}

/// The lines, of which only those in view are built: a folder can hold tens of thousands.
fn build_list(s: &AppState, theme: &Theme, on: Surface, all: Rc<Listing>) -> El {
    let prefix = on.prefix();
    let l = list(s, on);
    let listed = s.client.ext.local_index.items.len();
    // Laid out for the first time whenever another line is to be shown, which scrolls to it.
    let reveal = l.reveal.as_ref().and_then(|key| {
        let line = all
            .lines
            .iter()
            .find(|line| all.line_key(line).as_deref() == Some(key.as_str()))?;
        let id = line_id(prefix, &all, line);

        Some(
            el().key(format!("{prefix}/reveal/{}/{key}", l.reveals))
                .absolute(0.0, 0.0)
                .size(0.0, 0.0)
                .on_layout_tx(move |_: &mut AppState, _, tx: &mut Tx| {
                    tx.live_only();
                    tx.scroll_into_view(id.clone());
                }),
        )
    });
    let mut body = col().w_full().pb(6.0);

    if let Some(empty) = all.empty {
        body = body.child(build_empty(s, theme, on, empty));
    }

    if !all.lines.is_empty() {
        let theme = *theme;
        let count = all.lines.len();
        let keys = all.clone();
        body = body.child(
            col()
                .key(format!("{prefix}/lines"))
                .w_full()
                .gap(1.0)
                .growth(GrowthSpec::default())
                .virtual_rows(
                    count,
                    46.0,
                    move |_: &AppState, i| line_id(prefix, &keys, &keys.lines[i]).into(),
                    move |s: &AppState, i| build_line(s, &theme, on, &all, &all.lines[i]),
                )
                .on_visible_rows(move |s: &mut AppState, rows| {
                    list_mut(s, on).near_end = (rows.end + NEAR_END >= count).then_some(listed);
                    false
                }),
        );
    }

    col()
        .key(format!("{prefix}/list"))
        .w_full()
        .grow(1.0)
        .h(0.0)
        .min_h(0.0)
        .child(
            // A row would stretch the lines to the height of the view, with nothing to scroll.
            col()
                .key(format!("{prefix}/scroll/{}", l.generation))
                .w_full()
                .grow(1.0)
                .h(0.0)
                .min_h(0.0)
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .child(body),
        )
        .children(reveal)
}

/// A button's text and what it does.
type EmptyAction = (&'static str, fn(&mut AppState, Surface));

fn build_empty(s: &AppState, theme: &Theme, on: Surface, empty: Empty) -> El {
    let (label, action): (String, Option<EmptyAction>) = match empty {
        Empty::Loading => (tr("common.loading").to_string(), None),
        Empty::Library => {
            let said = match on {
                Surface::Page => tr("library.nothingInYourLibraryYetAdd"),
                Surface::Picker => tr("library.nothingInYourLibraryYet"),
            };

            (said.to_string(), None)
        }
        Empty::NoMatch => (
            tr("library.nothingMatches").to_string(),
            Some((tr("library.clearFilters2"), clear_filters)),
        ),
        Empty::Folder => (tr("library.thisFolderHasNoModels").to_string(), None),
        Empty::NoFolders => (
            tr("library.noFoldersYetAddOne").to_string(),
            Some((tr("common.addFolder"), folders::add)),
        ),
        Empty::Index => (tr("library.nothingHasBeenFoundIn").to_string(), None),
        Empty::Error => {
            let why = s.client.ext.local_index.listing.error.clone().unwrap_or_default();
            let said = if why.is_empty() {
                tr("library.thisFolderCouldNotBe").to_string()
            } else {
                why
            };
            (said, None)
        }
    };

    col()
        .key(format!("{}/empty", on.prefix()))
        .w_full()
        .py(48.0)
        .px(20.0)
        .gap(12.0)
        .items_center()
        .child(
            text(label)
                .font(theme.ui_font(12.5, 400.0))
                .color(Ink::on(theme, on).muted)
                .align(rune::Align::Center)
                .wrap(),
        )
        .children(action.map(|(label, act)| {
            skinned_button(
                &format!("{}/empty-act", on.prefix()),
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(label),
                None,
                28.0,
                11.5,
                false,
                move |s| act(s, on),
            )
        }))
}

/// The panels and dialogs of both surfaces, over whatever is open.
pub fn build_overlays(s: &AppState, theme: &Theme) -> Vec<El> {
    [
        popovers::build(s, theme),
        tag_manager::build(s, theme),
        bulk::build(s, theme),
        edit::build(s, theme),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Whether one of the dialogs is open, which take the keys from the list under them.
pub fn dialog_open(s: &AppState) -> bool {
    let u = &s.lib_ui;
    u.edit.is_some() || u.bulk.is_some() || u.tag_manager.is_some()
}

/// Whether one of its text fields has the keys.
pub fn typing(s: &AppState) -> bool {
    dialog_open(s) || s.lib_ui.tag_find.focused || s.lib_ui.folder_name.focused
}

/// Closes the top one; whether there was one.
pub fn close_top(s: &mut AppState) -> bool {
    if s.lib_ui.popover.take().is_some() {
        return true;
    }

    if s.lib_ui.edit.is_some() {
        s.close_form(OpenForm::LibraryEdit);
        return true;
    }

    if s.lib_ui.bulk.is_some() {
        s.close_form(OpenForm::LibraryBulk);
        return true;
    }

    s.lib_ui.tag_manager.take().is_some()
}

// ── What a press does ──

/// Marks a line and scrolls to it.
pub fn reveal(s: &mut AppState, on: Surface, key: &str) {
    highlight(s, on, key);
    let l = list_mut(s, on);
    l.reveal = Some(key.to_string());
    l.reveals += 1;
}

/// Whether the row is what the slot holds, or the one picked for Match IR.
pub fn is_picked(s: &AppState, on: Surface, r: &LibRow) -> bool {
    if on == Surface::Page {
        return s.audition.as_ref().is_some_and(|a| a.current_key == r.key);
    }

    let (id, path) = if s.resource_picker_for_cab_match {
        match &s.lib_ui.cab_pick {
            Some(pick) => pick.clone(),
            None => return false,
        }
    } else {
        match &s.resource_picker {
            Some(rp) => crate::ui::resource_picker::current_slot_ref(s, rp),
            None => return false,
        }
    };

    if r.origin_is_library && !id.is_empty() {
        r.library_id == id
    } else {
        !path.is_empty() && id.is_empty() && norm_path(&r.file_path) == norm_path(&path)
    }
}

fn fits_slot(r: &LibRow, rp: &ResourcePickerState) -> bool {
    r.is_available() && r.resource_type.eq_ignore_ascii_case(&rp.resource_type)
}

/// Puts a row in the dialog's slot, which Cancel takes back; for Match IR it is only picked.
fn preview(s: &mut AppState, r: &LibRow) {
    let Some(rp) = s.resource_picker.clone().filter(|rp| fits_slot(r, rp)) else {
        return;
    };
    let id = if r.origin_is_library { r.library_id.as_str() } else { "" };

    if s.resource_picker_for_cab_match {
        s.lib_ui.cab_pick = Some((id.to_string(), r.file_path.clone()));
        return;
    }

    crate::ui::resource_picker::stop_remote_preview(s);

    if id.is_empty() {
        s.proto.set_node_resource_with_path(
            &mut s.client,
            &rp.node_id,
            &rp.resource_type,
            "",
            &r.file_path,
            rp.resource_index,
        );
    } else {
        s.proto
            .set_node_resource(&mut s.client, &rp.node_id, &rp.resource_type, id, rp.resource_index);
    }

    s.request_response_if_needed();
}

/// ▶: hears the row in the chain, or in the dialog's slot.
pub fn listen(s: &mut AppState, on: Surface, r: &LibRow) {
    highlight(s, on, &r.key);

    match on {
        Surface::Page => audition_row(s, r),
        Surface::Picker => preview(s, r),
    }
}

pub fn press_row(s: &mut AppState, on: Surface, r: &LibRow) {
    highlight(s, on, &r.key);

    if on == Surface::Picker && !is_picked(s, on, r) {
        preview(s, r);
    }
}

pub fn double_press_row(s: &mut AppState, on: Surface, r: &LibRow) {
    match on {
        Surface::Page => actions::toggle_details(s, on, &r.key, false),
        Surface::Picker => {
            if s.resource_picker.as_ref().is_some_and(|rp| fits_slot(r, rp)) {
                if !is_picked(s, on, r) {
                    preview(s, r);
                }

                confirm_picker(s);
            }
        }
    }
}

/// OK of the dialog: keeps what the slot now holds, or matches the cab to the IR picked.
pub fn confirm_picker(s: &mut AppState) {
    if s.resource_picker_for_cab_match {
        let Some((id, path)) = s.lib_ui.cab_pick.take() else {
            return;
        };
        s.client.ext.simple_cab_match_preset_id = s.client.active_preset_id.clone();

        if id.is_empty() {
            s.proto.send(
                "matchSimpleCabToIr",
                json!({ "requestId": "match-cab", "filePath": path }),
            );
        } else {
            s.proto.match_simple_cab_to_ir(&id);
        }

        s.client.ext.cab_busy = Some((s.client.simple_cab_match_node_id.clone(), CabJob::Match));
    }

    s.resource_picker = None;
    s.resource_picker_for_cab_match = false;
}

/// The row `by` places from the one the slot holds, among those that can go in it.
pub fn neighbour<'a>(s: &AppState, all: &'a Listing, by: isize) -> Option<&'a LibRow> {
    let rp = s.resource_picker.as_ref()?;
    let rows: Vec<&LibRow> = all.rows.iter().filter(|r| fits_slot(r, rp)).collect();
    beside(
        rows.len(),
        rows.iter().position(|r| is_picked(s, Surface::Picker, r)),
        by,
    )
    .map(|i| rows[i])
}

/// The place `by` from `at`, stopping at the ends; the first when there is none yet.
fn beside(count: usize, at: Option<usize>, by: isize) -> Option<usize> {
    let Some(at) = at else {
        return (count > 0).then_some(0);
    };
    at.checked_add_signed(by).filter(|i| *i < count)
}

pub fn step(s: &mut AppState, by: isize) {
    let all = listing(s, Surface::Picker);

    if let Some(r) = neighbour(s, &all, by).cloned() {
        show_pack_of(s, Surface::Picker, &all, &r);
        reveal(s, Surface::Picker, &r.key);
        preview(s, &r);
    }
}

/// Opens the pack a row is in, so that it can be scrolled to.
pub fn show_pack_of(s: &mut AppState, on: Surface, all: &Listing, r: &LibRow) {
    let pack = all.lines.iter().find_map(|l| match l {
        Line::Pack(p) if !p.open && p.rows.iter().any(|&i| all.rows[i].key == r.key) => Some(p.key.clone()),
        _ => None,
    });

    if let Some(key) = pack {
        super::row_view::toggle_pack(s, on, &key, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_stops_at_the_ends() {
        assert_eq!(beside(3, None, 1), Some(0));
        assert_eq!(beside(3, Some(2), 1), None);
        assert_eq!(beside(3, Some(0), -1), None);
        assert_eq!(beside(3, Some(1), -1), Some(0));
        assert_eq!(beside(0, None, 1), None);
    }
}
