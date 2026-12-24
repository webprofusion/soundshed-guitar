//! What a list of models and IRs draws, line by line (`models/list.ts`, `models/page.ts`).

use std::hash::{DefaultHasher, Hash, Hasher};

use super::model::{
    Group, ModelsFilter, Source, admits_folder_file, admits_library_row, compare_rows, merge_all_rows, uses_index,
};
use super::row::{LibRow, RowContext};
use super::{Surface, current_folder, effective_filter, list, only_type, query_text, roots};
use crate::app_config;
use crate::app_state::AppState;
use crate::i18n::tr;
use crate::name_order::compare_names;
use crate::ui::resource_rows::{name_within_pack, pack_title_from_names};

#[derive(Clone, Debug)]
pub struct Pack {
    pub key: String,
    pub title: String,
    /// Its rows, as places in the listing's `rows`.
    pub rows: Vec<usize>,
    pub open: bool,
}

#[derive(Clone, Debug)]
pub enum Line {
    /// A row, by its place in `rows`; `title` when it stands under its pack's header.
    Row {
        at: usize,
        title: Option<String>,
    },
    Dir {
        name: String,
        path: String,
    },
    Pack(Pack),
    /// The open pack's Models and Details tabs, and whether Details is the open one.
    PackTabs {
        pack: Pack,
        details: bool,
    },
    PackDetails(Pack),
    Foot(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty {
    Loading,
    Library,
    NoMatch,
    Folder,
    NoFolders,
    Index,
    Error,
}

#[derive(Debug, Default)]
pub struct Listing {
    pub rows: Vec<LibRow>,
    pub lines: Vec<Line>,
    pub shown: usize,
    pub total: usize,
    pub empty: Option<Empty>,
    /// Listed from the index, so the engine has further pages.
    pub from_index: bool,
}

impl Listing {
    pub fn line_key(&self, line: &Line) -> Option<String> {
        match line {
            Line::Row { at, .. } => Some(self.rows[*at].key.clone()),
            Line::Dir { path, .. } => Some(format!("dir:{path}")),
            Line::Pack(p) => Some(format!("pack:{}", p.key)),
            _ => None,
        }
    }

    /// The rows in view order, without those of closed packs.
    pub fn listed_rows(&self) -> impl Iterator<Item = &LibRow> {
        self.lines.iter().filter_map(|l| match l {
            Line::Row { at, .. } => Some(&self.rows[*at]),
            _ => None,
        })
    }

    pub fn row(&self, key: &str) -> Option<&LibRow> {
        self.rows.iter().find(|r| r.key == key)
    }
}

/// A number that changes whenever `build` would answer something else.
pub fn fingerprint(s: &AppState, on: Surface) -> u64 {
    let mut h = DefaultHasher::new();
    let l = list(s, on);
    format!("{:?}|{:?}|{:?}", l.source, l.filter, l.packs_open).hash(&mut h);
    let mut details: Vec<&String> = l.pack_details.iter().collect();
    details.sort();
    details.hash(&mut h);
    l.folder.hash(&mut h);
    query_text(s, on).hash(&mut h);
    only_type(s, on).hash(&mut h);
    group_packs(s).hash(&mut h);
    crate::i18n::language().hash(&mut h);

    for list in s.client.resources.values() {
        for r in list {
            (
                r.metadata.as_ptr(),
                r.name.as_ptr(),
                r.name.len(),
                r.tags.as_ptr(),
                r.tags.len(),
            )
                .hash(&mut h);
            (r.category.as_ptr(), r.in_use, r.file_missing).hash(&mut h);
        }
    }

    // The favourites are a set, whose order says nothing.
    let mut stars = 0u64;

    for id in &s.client.ext.resource_favorites {
        let mut one = DefaultHasher::new();
        id.hash(&mut one);
        stars = stars.wrapping_add(one.finish());
    }

    stars.hash(&mut h);
    let idx = &s.client.ext.local_index;
    (
        idx.items.as_ptr(),
        idx.items.len(),
        idx.query_total,
        idx.has_more,
        idx.loading,
    )
        .hash(&mut h);
    (
        idx.listing.files.as_ptr(),
        idx.listing.loading,
        idx.listing.error.is_some(),
    )
        .hash(&mut h);
    (&idx.listing.path, idx.total_entries, idx.all_facet_total).hash(&mut h);

    for f in idx.items.iter().chain(&idx.listing.files) {
        (
            f.metadata.as_ptr(),
            f.external.as_ptr(),
            f.tags.len(),
            f.already_in_library,
        )
            .hash(&mut h);
    }

    for n in s.client.active_preset.iter().flat_map(|p| p.graph.nodes.iter()) {
        for r in (0..4).filter_map(|i| n.resource_at(i)) {
            (&r.resource_id, &r.file_path).hash(&mut h);
        }
    }

    if let Some(p) = &s.resource_picker {
        p.original_resource_id.hash(&mut h);
    }

    h.finish()
}

pub fn group_packs(s: &AppState) -> bool {
    s.client.ext.setting_bool(
        app_config::RESOURCES_LIBRARY_GROUP_PACKS,
        app_config::RESOURCES_LIBRARY_GROUP_PACKS_DEFAULT,
    )
}

pub fn build(s: &AppState, on: Surface) -> Listing {
    let filter = effective_filter(s, on);
    let ctx = RowContext::new(s);

    match list(s, on).source.group() {
        Group::Library => library(s, on, &filter, &ctx),
        Group::All => all(s, on, &filter, &ctx),
        Group::Folders if uses_index(&list(s, on).source, &filter, query_text(s, on)) => index(s, on, &filter, &ctx),
        Group::Folders => directory(s, on, &filter, &ctx),
    }
}

/// The library's entries that pass, and how many there are in all.
fn library_rows(s: &AppState, on: Surface, filter: &ModelsFilter, ctx: &RowContext) -> (Vec<LibRow>, usize) {
    let query = query_text(s, on).to_lowercase();
    let only = only_type(s, on);
    let mut total = 0;
    let mut rows = Vec::new();

    for (kind, list) in &s.client.resources {
        if !matches!(kind.as_str(), "nam" | "ir") || only.is_some_and(|o| !kind.eq_ignore_ascii_case(o)) {
            continue;
        }

        total += list.len();
        rows.extend(
            list.iter()
                .map(|r| ctx.library_row(r))
                .filter(|r| admits_library_row(r, filter, &query, ctx.is_favourite(r))),
        );
    }

    (rows, total)
}

fn row_lines(rows: &[LibRow]) -> Vec<Line> {
    (0..rows.len()).map(|at| Line::Row { at, title: None }).collect()
}

fn library(s: &AppState, on: Surface, filter: &ModelsFilter, ctx: &RowContext) -> Listing {
    let (mut rows, total) = library_rows(s, on, filter, ctx);
    rows.sort_by(|a, b| compare_rows(a, b, &filter.sort));
    let l = list(s, on);
    let query = query_text(s, on);
    let lines = if group_packs(s) && filter.copies_of.is_none() {
        // The dialog opens the pack that holds what the slot has, and all of them when narrowed.
        let held = s
            .resource_picker
            .as_ref()
            .filter(|_| on == Surface::Picker)
            .map(|p| p.original_resource_id.as_str())
            .filter(|id| !id.is_empty());
        let open_all = !query.is_empty() || (on == Surface::Picker && filter.favourites_only);
        pack_lines(&rows, filter.sort == "name", super::actions::blends_offered(s), |p| {
            let default = open_all || held.is_some_and(|id| p.rows.iter().any(|&i| rows[i].library_id == id));
            let open = l.packs_open.get(&p.key).copied().unwrap_or(default);
            (open, l.pack_details.contains(&p.key))
        })
    } else {
        row_lines(&rows)
    };
    Listing {
        shown: rows.len(),
        total,
        empty: rows
            .is_empty()
            .then_some(if total == 0 { Empty::Library } else { Empty::NoMatch }),
        rows,
        lines,
        from_index: false,
    }
}

/// The rows with those of one pack gathered under its header: where its first stood, or, in a list
/// that is A to Z, where the pack's title falls. A pack of one is a row like any other. With
/// `blends`, a pack that can be blended has its tabs, which hold Create blend, whatever else is known.
pub fn pack_lines(rows: &[LibRow], by_title: bool, blends: bool, state: impl Fn(&Pack) -> (bool, bool)) -> Vec<Line> {
    let mut at = std::collections::HashMap::new();
    let mut groups: Vec<Pack> = Vec::new();

    for (i, r) in rows.iter().enumerate() {
        if !r.pack_key.is_empty()
            && let Some(&g) = at.get(r.pack_key.as_str())
        {
            let group: &mut Pack = &mut groups[g];
            group.rows.push(i);
            continue;
        }

        at.insert(r.pack_key.as_str(), groups.len());
        groups.push(Pack {
            key: r.pack_key.clone(),
            title: r.pack_title.clone(),
            rows: vec![i],
            open: false,
        });
    }

    for g in &mut groups {
        if g.rows.len() < 2 {
            g.key.clear();
            g.title = rows[g.rows[0]].name.clone();
        } else if g.title.is_empty() {
            let names: Vec<&str> = g.rows.iter().map(|&i| rows[i].name.as_str()).collect();
            g.title = pack_title_from_names(&names);
        }
    }

    if by_title {
        groups.sort_by(|a, b| compare_names(&a.title, &b.title));
    }

    let mut lines = Vec::new();

    for mut g in groups {
        if g.key.is_empty() {
            lines.push(Line::Row {
                at: g.rows[0],
                title: None,
            });
            continue;
        }

        let (open, details) = state(&g);
        g.open = open;
        lines.push(Line::Pack(g.clone()));

        if !open {
            continue;
        }

        let has_details = g.rows.iter().any(|&i| pack_row_has_details(&rows[i]))
            || blends && super::actions::blendable(g.rows.iter().map(|&i| &rows[i])).len() >= 2;

        if has_details {
            lines.push(Line::PackTabs {
                pack: g.clone(),
                details,
            });
        }

        if has_details && details {
            lines.push(Line::PackDetails(g));
        } else {
            lines.extend(g.rows.iter().map(|&at| Line::Row {
                at,
                title: Some(name_within_pack(&rows[at].name, &g.title)),
            }));
        }
    }

    lines
}

fn pack_row_has_details(r: &LibRow) -> bool {
    !r.description.is_empty()
        || !r.creator.is_empty()
        || !r.category.is_empty()
        || !r.tags.is_empty()
        || ["toneId", "gear", "tone3000Category", "platform"]
            .iter()
            .any(|k| !r.meta(k).is_empty())
}

fn directory(s: &AppState, on: Surface, filter: &ModelsFilter, ctx: &RowContext) -> Listing {
    let found = &s.client.ext.local_index.listing;
    let mut out = Listing::default();

    if found.error.is_some() {
        out.empty = Some(Empty::Error);
        return out;
    }

    if found.loading || super::row::norm_path(&found.path) != super::row::norm_path(&current_folder(s, on)) {
        out.empty = Some(Empty::Loading);
        return out;
    }

    out.lines = found
        .dirs
        .iter()
        .map(|(name, path)| Line::Dir {
            name: name.clone(),
            path: path.clone(),
        })
        .collect();
    out.rows = found
        .files
        .iter()
        .map(|f| ctx.file_row(f, None))
        .filter(|r| admits_folder_file(r, filter))
        .collect();
    out.rows.sort_by(|a, b| compare_rows(a, b, &filter.sort));
    out.shown = out.rows.len();
    out.total = found.files.len();
    let files = row_lines(&out.rows);
    out.lines.extend(files);

    if found.truncated {
        out.lines
            .push(Line::Foot(tr("library.thisFolderHoldsMoreThan").to_string()));
    }

    out.empty = out.lines.is_empty().then_some(if found.files.is_empty() {
        Empty::Folder
    } else {
        Empty::NoMatch
    });
    out
}

fn index(s: &AppState, on: Surface, filter: &ModelsFilter, ctx: &RowContext) -> Listing {
    let idx = &s.client.ext.local_index;
    let folder = current_folder(s, on);
    let mut out = Listing {
        from_index: true,
        ..Default::default()
    };

    if idx.items.is_empty() && (idx.loading || !super::query::is_answered(s, on)) {
        out.empty = Some(Empty::Loading);
        return out;
    }

    // In the engine's order, whose pages follow one another.
    out.rows = idx.items.iter().map(|f| ctx.file_row(f, Some(&folder))).collect();
    out.lines = row_lines(&out.rows);
    out.shown = idx.query_total;
    out.total = if folder.is_empty() && only_type(s, on).is_none() {
        idx.total_entries.max(idx.query_total)
    } else {
        idx.query_total
    };

    if idx.has_more {
        out.lines.push(Line::Foot(tr("library.loadingMore").to_string()));
    }

    let narrowed = filter.is_active(query_text(s, on)) || !folder.is_empty();
    out.empty = out.rows.is_empty().then_some(if narrowed {
        Empty::NoMatch
    } else if roots(s).is_empty() {
        Empty::NoFolders
    } else {
        Empty::Index
    });
    out
}

fn all(s: &AppState, on: Surface, filter: &ModelsFilter, ctx: &RowContext) -> Listing {
    let idx = &s.client.ext.local_index;
    let (library, _) = library_rows(s, on, filter, ctx);
    let from_index = uses_index(&Source::All, filter, query_text(s, on));
    let loading = from_index && (idx.loading || !super::query::is_answered(s, on));
    let files = if from_index {
        idx.items.iter().map(|f| ctx.file_row(f, Some(""))).collect()
    } else {
        Vec::new()
    };
    let has_more = from_index && idx.has_more;
    let index_total = if from_index { idx.query_total } else { 0 };
    let (rows, shown) = merge_all_rows(library, files, index_total, has_more, &filter.sort);
    let everything: usize = super::kind_counts(s)
        .iter()
        .filter(|c| only_type(s, on).is_none_or(|o| c.0.eq_ignore_ascii_case(o)))
        .map(|c| c.2)
        .sum();
    let mut lines = row_lines(&rows);

    if has_more || (loading && !rows.is_empty()) {
        lines.push(Line::Foot(tr("library.loadingMore").to_string()));
    }

    let kind_only = ModelsFilter {
        kind: only_type(s, on).unwrap_or("all").to_string(),
        sort: filter.sort.clone(),
        ..Default::default()
    };
    let narrowed = *filter != kind_only || !query_text(s, on).is_empty();
    Listing {
        empty: rows.is_empty().then_some(if loading {
            Empty::Loading
        } else if narrowed {
            Empty::NoMatch
        } else {
            Empty::Library
        }),
        total: everything.max(shown),
        shown,
        rows,
        lines,
        from_index,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, name: &str, pack: &str, title: &str) -> LibRow {
        LibRow {
            key: format!("lib:nam:{id}"),
            library_id: id.into(),
            name: name.into(),
            pack_key: pack.into(),
            pack_title: title.into(),
            ..Default::default()
        }
    }

    fn shown(rows: &[LibRow], lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|l| match l {
                Line::Row { at, title } => title.clone().unwrap_or_else(|| rows[*at].name.clone()),
                Line::Pack(p) => format!("[{} {}]", p.title, p.rows.len()),
                Line::PackTabs { .. } => "tabs".into(),
                Line::PackDetails(_) => "details".into(),
                _ => String::new(),
            })
            .collect()
    }

    #[test]
    fn a_pack_stands_where_its_title_falls() {
        let rows = vec![
            row("1", "Alpha", "", ""),
            row("2", "Brown 1", "tone:7", "Zed Brown"),
            row("3", "Zed Brown - Lead", "tone:7", "Zed Brown"),
            row("4", "Mid", "tone:8", "Only one"),
        ];
        let closed = pack_lines(&rows, true, false, |_| (false, false));
        assert_eq!(shown(&rows, &closed), ["Alpha", "Mid", "[Zed Brown 2]"]);
        let open = pack_lines(&rows, false, false, |_| (true, false));
        assert_eq!(
            shown(&rows, &open),
            ["Alpha", "[Zed Brown 2]", "Brown 1", "Lead", "Mid"]
        );
    }

    #[test]
    fn an_open_pack_with_details_has_tabs() {
        let mut rows = vec![row("1", "A 1", "tone:7", ""), row("2", "A 2", "tone:7", "")];
        rows[0].creator = "sam".into();
        let models = pack_lines(&rows, true, false, |_| (true, false));
        assert_eq!(shown(&rows, &models)[1], "tabs");
        let details = pack_lines(&rows, true, false, |_| (true, true));
        assert_eq!(shown(&rows, &details)[1..], ["tabs", "details"]);
    }

    #[test]
    fn a_pack_that_can_be_blended_has_tabs() {
        let mut rows = vec![row("1", "A 1", "tone:7", "A"), row("2", "A 2", "tone:7", "A")];
        let tabs =
            |rows: &[LibRow], blends| shown(rows, &pack_lines(rows, true, blends, |_| (true, false)))[1] == "tabs";
        assert!(!tabs(&rows, true), "neither is a model");
        rows.iter_mut().for_each(|r| r.resource_type = "nam".into());
        assert!(tabs(&rows, true));
        assert!(!tabs(&rows, false));
    }
}
