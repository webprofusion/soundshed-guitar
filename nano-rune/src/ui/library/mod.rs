//! The list of models and IRs, on Tones > Library and in an effect's model or IR dialog: one
//! source rail, toolbar, list and set of dialogs for both (`tonesPanel/models`, `resourceBrowser`).

pub(crate) mod actions;
pub(crate) mod bulk;
pub(crate) mod chrome;
mod collections;
pub(crate) mod details;
pub(crate) mod details_pack;
pub(crate) mod drop;
pub(crate) mod edit;
pub(crate) mod folders;
pub(crate) mod identify;
pub(crate) mod keyboard;
pub(crate) mod kinds;
pub(crate) mod listing;
pub mod model;
pub(crate) mod picker_t3k;
pub(crate) mod picker_t3k_act;
pub(crate) mod picker_t3k_rows;
pub(crate) mod places;
pub(crate) mod popovers;
pub(crate) mod query;
pub(crate) mod rail;
pub(crate) mod row;
pub(crate) mod row_view;
pub(crate) mod suggest;
pub(crate) mod tag_manager;
pub(crate) mod toolbar;
pub(crate) mod view;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use crate::app_config;
use crate::app_state::AppState;
use crate::model_ext::FolderRoot;
use crate::text_field::TextEdit;
use crate::ui::tag_filter::TagList;
use listing::Listing;
use model::{Group, ModelsFilter, Source};
use row::LibRow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Surface {
    /// Tones > Library.
    #[default]
    Page,
    /// The dialog that picks an effect's model or IR.
    Picker,
}

impl Surface {
    /// What its elements' keys start with.
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Page => "tlib",
            Self::Picker => "rp",
        }
    }
}

/// What one list keeps between draws.
#[derive(Clone, Debug, Default)]
pub struct ListState {
    pub source: Source,
    pub filter: ModelsFilter,
    /// The folder open below the source's own; empty for that one.
    pub folder: String,
    /// The folder just come back out of, marked in the list.
    pub last_folder: String,
    pub places_open: bool,
    pub expanded: Option<String>,
    pub used_by_tab: bool,
    pub all_metadata: bool,
    pub packs_open: HashMap<String, bool>,
    /// The packs whose Details tab is the open one.
    pub pack_details: HashSet<String>,
    /// The keyboard's row, and where a range starts.
    pub highlight: Option<String>,
    pub anchor: Option<String>,
    /// How many files were listed when the end of the list was seen, which asks for more of them.
    /// It says nothing about a longer list, whose end has yet to be laid out.
    pub near_end: Option<usize>,
    /// Goes up when the list starts over, which scrolls it back to its top.
    pub generation: u32,
    /// The line to scroll to, and how many times that was asked for.
    pub reveal: Option<String>,
    pub reveals: u32,
    /// The search the list was last drawn for.
    pub query: String,
    /// The category came with the slot, and goes when a folder is opened.
    pub slot_category: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popover {
    /// The tag filter, of this list or of any other.
    Tags(TagList),
    Filters(Surface),
    /// What a button of a phone's page bar opens.
    Panel(crate::ui::page_bar::Panel),
    /// The name of a new preset folder, under the button of the list with these keys.
    NewPresetFolder(&'static str),
}

type CachedListing = Option<(u64, Rc<Listing>)>;

#[derive(Default)]
pub struct LibraryUi {
    pub page: ListState,
    pub picker: ListState,
    /// The slot the dialog's list was set up for: (node, type, index).
    pub picker_for: Option<(String, String, i32)>,
    pub popover: Option<Popover>,
    pub tag_find: TextEdit,
    /// The name typed for a new preset folder.
    pub folder_name: TextEdit,
    pub edit: Option<edit::EditDialog>,
    pub tag_manager: Option<tag_manager::TagManager>,
    pub bulk: Option<bulk::BulkDialog>,
    pub identify: identify::Identify,
    /// TONE3000 imports and drops that wait for a tone's models.
    pub t3k_jobs: Vec<crate::ui::tones_t3k::import::Job>,
    /// The page of TONE3000's Search last shown, for coming back to it from another mode.
    pub t3k_search_page: i32,
    /// The recording By Audio picks a snippet of.
    pub t3k_clip: crate::ui::tones_t3k::audio_search::Clip,
    /// The IR picked for Match IR, which OK applies: (library id, path).
    pub cab_pick: Option<(String, String)>,
    /// The same on the dialog's TONE3000 tab: a model that OK imports first.
    pub cab_remote: Option<(crate::model_ext::Tone3000Tone, crate::model_ext::Tone3000Model)>,
    /// The TONE3000 model heard in the dialog's slot.
    pub t3k_heard: String,
    /// The TONE3000 page's own results, put back when the dialog closes.
    pub t3k_kept: Option<picker_t3k::Kept>,
    pub folder_wait: folders::FolderWait,
    /// Where each kind of slot was in the folders this session.
    pub places_seen: HashMap<String, places::Place>,
    /// What the list last asked the engine for, and a change that waits for typing to pause.
    pub(crate) asked: String,
    pub(crate) waiting: Option<(String, Instant)>,
    pub(crate) source_loaded: bool,
    cached: RefCell<[CachedListing; 2]>,
}

pub fn list(s: &AppState, on: Surface) -> &ListState {
    match on {
        Surface::Page => &s.lib_ui.page,
        Surface::Picker => &s.lib_ui.picker,
    }
}

pub fn list_mut(s: &mut AppState, on: Surface) -> &mut ListState {
    match on {
        Surface::Page => &mut s.lib_ui.page,
        Surface::Picker => &mut s.lib_ui.picker,
    }
}

pub fn query_text(s: &AppState, on: Surface) -> &str {
    match on {
        Surface::Page => s.tones_lib_search.text.trim(),
        Surface::Picker => s.resource_search.text.trim(),
    }
}

/// The one type a list is limited to: the slot's, in the dialog.
pub fn only_type(s: &AppState, on: Surface) -> Option<&str> {
    match on {
        Surface::Page => None,
        Surface::Picker => s.resource_picker.as_ref().map(|p| p.resource_type.as_str()),
    }
}

/// The filter as the source applies it: Favourites is the favourites switch held on.
pub fn effective_filter(s: &AppState, on: Surface) -> ModelsFilter {
    let l = list(s, on);
    let mut f = l.filter.clone();
    f.favourites_only |= l.source == Source::Favourites;

    if let Some(kind) = only_type(s, on) {
        f.kind = kind.to_string();
    }

    f
}

/// The folders the user added.
pub fn roots(s: &AppState) -> Vec<FolderRoot> {
    s.client.ext.folder_roots.clone()
}

pub fn root_label(r: &FolderRoot) -> String {
    if !r.label.is_empty() {
        return r.label.clone();
    }

    let name = r.path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next();
    name.filter(|n| !n.is_empty()).unwrap_or(&r.path).to_string()
}

pub fn active_root(s: &AppState, on: Surface) -> Option<FolderRoot> {
    match &list(s, on).source {
        Source::Root(id) => roots(s).into_iter().find(|r| r.id == *id),
        _ => None,
    }
}

/// The folder being listed: the open one, or the source's own.
pub fn current_folder(s: &AppState, on: Surface) -> String {
    let open = &list(s, on).folder;

    if open.is_empty() {
        active_root(s, on).map(|r| r.path).unwrap_or_default()
    } else {
        open.clone()
    }
}

/// Starts the list over from its top after what it shows has changed.
pub fn restart(s: &mut AppState, on: Surface) {
    let l = list_mut(s, on);
    l.near_end = None;
    l.generation += 1;
    l.reveal = None;
    s.lib_ui.asked.clear();
}

pub fn set_filter(s: &mut AppState, on: Surface, change: impl FnOnce(&mut ModelsFilter)) {
    let l = list_mut(s, on);
    let category = l.filter.category.clone();
    change(&mut l.filter);

    if l.filter.category != category {
        l.slot_category = false;
    }

    restart(s, on);
}

pub fn clear_filters(s: &mut AppState, on: Surface) {
    set_query(s, on, "");
    let l = list_mut(s, on);
    l.slot_category = false;
    l.filter = ModelsFilter {
        sort: l.filter.sort.clone(),
        ..Default::default()
    };
    restart(s, on);
}

pub fn set_query(s: &mut AppState, on: Surface, text: &str) {
    let edit = TextEdit::new(text);

    match on {
        Surface::Page => s.tones_lib_search = edit,
        Surface::Picker => s.resource_search = edit,
    }
}

/// Shows the whole library where a saved filter that is gone was on.
pub fn saved_filter_removed(s: &mut AppState, name: &str) {
    for on in [Surface::Page, Surface::Picker] {
        if matches!(&list(s, on).source, Source::Saved(on_now) if on_now == name) {
            set_source(s, on, Source::All);
        }
    }
}

/// Shows another place, with the filters it can still be asked.
pub fn set_source(s: &mut AppState, on: Surface, source: Source) {
    let saved = s.saved_library_filters();
    let names: Vec<String> = saved.iter().map(|f| f.name.clone()).collect();
    let ids: Vec<String> = roots(s).into_iter().map(|r| r.id).collect();
    let source = source.resolved(&names, &ids, &collections::offered(s));
    let only = only_type(s, on).map(String::from);
    let l = list_mut(s, on);
    let was_saved = matches!(l.source, Source::Saved(_));
    let mut query = None;

    if let Source::Saved(name) = &source {
        if let Some(f) = saved.iter().find(|f| f.name == *name) {
            l.filter = ModelsFilter::from_saved(&f.filter);
            l.slot_category = false;
            query = Some(f.filter.query.clone());
        }
    } else if was_saved {
        l.filter = ModelsFilter {
            sort: l.filter.sort.clone(),
            ..Default::default()
        };
        l.slot_category = false;
        query = Some(String::new());
    }

    if source.group() != Group::Library && std::mem::take(&mut l.slot_category) {
        l.filter.category = "all".into();
    }

    let mut filter = std::mem::take(&mut l.filter).for_group(source.group());

    if let Some(kind) = only {
        filter.kind = kind;
    }

    l.filter = filter;
    l.source = source;
    l.folder.clear();
    l.last_folder.clear();
    l.places_open = false;
    l.expanded = None;

    if let Some(q) = query {
        set_query(s, on, &q);
    }

    if let Some(root) = active_root(s, on) {
        list_mut(s, on).folder = places::start_in(s, on, &root);
        places::set_active(s, &root.id);
    }

    if on == Surface::Page {
        s.tones_lib_selected.clear();
        remember_source(s);

        if let Some(c) = collections::shown(s, on) {
            collections::opened(s, c);
        }
    }

    s.client.ext.local_index.listing.path.clear();
    restart(s, on);
}

/// Keeps the place the page shows for its next opening, in either UI.
fn remember_source(s: &mut AppState) {
    let key = s.lib_ui.page.source.key();
    let setting = app_config::RESOURCES_MODELS_IRS_SOURCE;

    if s.client.ext.app_settings.get(setting).and_then(|v| v.as_str()) != Some(&key) {
        s.proto.set_app_setting(&mut s.client, setting, key.into());
    }
}

/// Lists a folder at or below one the user added, and nothing but that.
pub fn open_folder(s: &mut AppState, on: Surface, path: &str) {
    let Some(root) = active_root(s, on)
        .filter(|r| places::within(path, &r.path))
        .or_else(|| roots(s).into_iter().find(|r| places::within(path, &r.path)))
    else {
        return;
    };
    let from = current_folder(s, on);
    let only = only_type(s, on).map(String::from);
    set_query(s, on, "");
    let l = list_mut(s, on);
    let mut filter = ModelsFilter {
        sort: l.filter.sort.clone(),
        ..Default::default()
    }
    .for_group(Group::Folders);
    filter.kind = only.unwrap_or_else(|| l.filter.kind.clone());
    l.filter = filter;
    l.source = Source::Root(root.id.clone());
    l.folder = path.to_string();
    l.last_folder = from;
    l.expanded = None;
    places::set_active(s, &root.id);

    if on == Surface::Page {
        remember_source(s);
    }

    restart(s, on);
}

pub fn listing(s: &AppState, on: Surface) -> Rc<Listing> {
    let print = listing::fingerprint(s, on);
    let mut cached = s.lib_ui.cached.borrow_mut();
    let slot = &mut cached[on as usize];

    match slot {
        Some((at, l)) if *at == print => l.clone(),
        _ => {
            let l = Rc::new(listing::build(s, on));
            *slot = Some((print, l.clone()));
            l
        }
    }
}

/// The rows that are ticked and still listed: nothing unseen is ever acted on.
pub fn chosen_rows(s: &AppState) -> Vec<LibRow> {
    let l = listing(s, Surface::Page);
    l.listed_rows()
        .filter(|r| s.tones_lib_selected.contains(&r.key))
        .cloned()
        .collect()
}

/// Everything a list of tags can suggest: the library's and the folders', with their counts.
pub fn known_tags(s: &AppState, only: Option<&str>) -> Vec<(String, usize)> {
    let [all, nam, ir] = &s.client.ext.local_index.all_tags;

    if !all.is_empty() {
        let mut tags = match only {
            Some("ir") => ir,
            Some(_) => nam,
            None => all,
        }

        .clone();
        tags.sort_by(|a, b| crate::name_order::compare_names(&a.0, &b.0));
        return tags;
    }

    model::count_tags(
        s.client
            .resources
            .iter()
            .filter(|(t, _)| only.is_none_or(|o| t.eq_ignore_ascii_case(o)))
            .flat_map(|(_, list)| list.iter().map(|r| r.tags.as_slice())),
    )
}

/// How many entries and files there are of each kind: (type, category, count).
pub fn kind_counts(s: &AppState) -> Vec<(String, String, usize)> {
    let known = &s.client.ext.local_index.categories;

    if !known.is_empty() {
        return known.clone();
    }

    s.client
        .resources
        .iter()
        .filter(|(t, _)| *t == "nam" || *t == "ir")
        .flat_map(|(t, list)| list.iter().map(|r| (t.clone(), r.category.trim().to_string(), 1)))
        .collect()
}
