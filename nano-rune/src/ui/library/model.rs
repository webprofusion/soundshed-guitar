//! What a list of models and IRs shows: where it looks, its filter, its order and its selection
//! (`tonesPanel/models/model.ts`). Nothing here draws or talks to the engine.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::collections::Collection;
pub use super::kinds::*;
use super::row::{LibRow, RowStatus, kind_name};
use crate::i18n::{tr, tr_args};
use crate::name_order::compare_names;
use crate::saved_filters::LibraryFilter;

/// The place the rail has picked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Source {
    All,
    #[default]
    Library,
    Favourites,
    Saved(String),
    Folders,
    /// A folder the user added, by its id.
    Root(String),
    /// Not files: one of the lists of what the player has made. The page only.
    Collection(Collection),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    All,
    Library,
    Folders,
}

impl Source {
    pub fn group(&self) -> Group {
        match self {
            Self::All => Group::All,
            Self::Library | Self::Favourites | Self::Saved(_) | Self::Collection(_) => Group::Library,
            Self::Folders | Self::Root(_) => Group::Folders,
        }
    }

    /// As the app setting keeps it.
    pub fn key(&self) -> String {
        match self {
            Self::All => "all".into(),
            Self::Library => "library:all".into(),
            Self::Favourites => "library:favourites".into(),
            Self::Saved(name) => format!("library:saved:{name}"),
            Self::Folders => "folders:all".into(),
            Self::Root(id) => format!("folders:root:{id}"),
            Self::Collection(c) => format!("collections:{}", c.id()),
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Some(match key {
            "all" => Self::All,
            "library:all" => Self::Library,
            "library:favourites" => Self::Favourites,
            "folders:all" => Self::Folders,
            _ => {
                let named = |prefix: &str| key.strip_prefix(prefix).filter(|n| !n.is_empty()).map(String::from);

                if let Some(id) = named("collections:") {
                    Self::Collection(Collection::ALL.into_iter().find(|c| c.id() == id)?)
                } else if let Some(name) = named("library:saved:") {
                    Self::Saved(name)
                } else {
                    Self::Root(named("folders:root:")?)
                }
            }
        })
    }

    /// The source, or the nearest one there still is (`resolveSource`). `offered` are the
    /// collections there are.
    pub fn resolved(self, saved_names: &[String], root_ids: &[String], offered: &[Collection]) -> Self {
        let folder = || root_ids.first().map_or(Self::Folders, |id| Self::Root(id.clone()));

        match self {
            Self::Root(id) if !root_ids.contains(&id) => folder(),
            Self::Root(_) | Self::Folders => self,
            Self::Collection(c) if !offered.contains(&c) => Self::Library,
            Self::Saved(n) => saved_names
                .iter()
                .find(|have| have.to_lowercase() == n.to_lowercase())
                .map_or(Self::Library, |have| Self::Saved(have.clone())),
            other => other,
        }
    }
}

/// The files that hold the same bytes as one row.
#[derive(Clone, Debug, PartialEq)]
pub struct CopiesOf {
    pub content_hash: String,
    pub resource_type: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelsFilter {
    /// "all", "nam" or "ir".
    pub kind: String,
    pub category: String,
    pub favourites_only: bool,
    pub tags: Vec<String>,
    /// "name", "recent", "size", "creator" or "used".
    pub sort: String,
    pub architecture: String,
    pub origin: String,
    pub status: String,
    pub creator: String,
    pub copies_of: Option<CopiesOf>,
}

impl Default for ModelsFilter {
    fn default() -> Self {
        let all = || "all".to_string();
        Self {
            kind: all(),
            category: all(),
            favourites_only: false,
            tags: Vec::new(),
            sort: "name".into(),
            architecture: all(),
            origin: all(),
            status: all(),
            creator: String::new(),
            copies_of: None,
        }
    }
}

impl ModelsFilter {
    pub fn sorts_for(group: Group) -> &'static [&'static str] {
        if group == Group::Library {
            &["name", "recent", "size", "creator", "used"]
        } else {
            &["name", "recent", "size"]
        }
    }

    pub fn statuses_for(group: Group) -> &'static [&'static str] {
        if group == Group::Library {
            &["all", "used", "unused", "missing"]
        } else {
            &["all", "in-library", "not-in-library"]
        }
    }

    /// The filter without what the places of `group` cannot be asked.
    pub fn for_group(mut self, group: Group) -> Self {
        self.copies_of = None;

        if !Self::sorts_for(group).contains(&self.sort.as_str()) {
            self.sort = "name".into();
        }

        let kept_status = Self::statuses_for(group).contains(&self.status.as_str())
            || (group != Group::Library && matches!(self.status.as_str(), "not-found" | "offline"));

        if !kept_status {
            self.status = "all".into();
        }

        if group != Group::Library {
            self.architecture = "all".into();
            self.origin = "all".into();
            self.creator.clear();
        }

        self
    }

    /// How many of the Filters popover's choices are set.
    pub fn popover_count(&self) -> usize {
        [&self.architecture, &self.origin, &self.status]
            .iter()
            .filter(|v| v.as_str() != "all")
            .count()
    }

    /// Whether anything narrows the list. The order is not a filter.
    pub fn is_active(&self, query: &str) -> bool {
        !query.trim().is_empty()
            || *self
                != Self {
                    sort: self.sort.clone(),
                    ..Self::default()
                }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| same_text(t, tag))
    }

    pub fn toggle_tag(&mut self, tag: &str) {
        if self.has_tag(tag) {
            self.tags.retain(|t| !same_text(t, tag));
        } else {
            self.tags.push(tag.to_string());
        }
    }

    pub fn to_saved(&self, query: &str) -> LibraryFilter {
        LibraryFilter {
            query: query.trim().to_string(),
            kind: self.kind.clone(),
            category: self.category.clone(),
            architecture: self.architecture.clone(),
            creator: if self.creator.is_empty() {
                "all".into()
            } else {
                self.creator.clone()
            },
            source: self.origin.clone(),
            usage: self.status.clone(),
            sort: self.sort.clone(),
            favorites_only: self.favourites_only,
            tags: self.tags.clone(),
        }
    }

    pub fn from_saved(f: &LibraryFilter) -> Self {
        let one_of = |value: &str, allowed: &[&str], or: &str| {
            allowed.iter().find(|a| **a == value).copied().unwrap_or(or).to_string()
        };
        Self {
            kind: one_of(&f.kind, &["nam", "ir"], "all"),
            category: if f.category.is_empty() {
                "all".into()
            } else {
                f.category.clone()
            },
            favourites_only: f.favorites_only,
            tags: f.tags.clone(),
            sort: one_of(&f.sort, Self::sorts_for(Group::Library), "name"),
            architecture: one_of(&f.architecture, &["A1", "A2"], "all"),
            origin: one_of(&f.source, &["built-in", "local", "tone3000", "imported"], "all"),
            status: one_of(&f.usage, Self::statuses_for(Group::Library), "all"),
            creator: if f.creator == "all" {
                String::new()
            } else {
                f.creator.clone()
            },
            copies_of: None,
        }
    }

    /// The chips over the list, as (id, label).
    pub fn chips(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .tags
            .iter()
            .map(|t| (format!("tag:{t}"), tr_args("library.tag", &[("tag", t)])))
            .collect();

        if !self.creator.is_empty() {
            out.push((
                "creator".into(),
                tr_args("library.by", &[("authorUsername", &self.creator)]),
            ));
        }

        if self.status != "all" {
            out.push(("status".into(), status_label(&self.status).into()));
        }

        if self.architecture != "all" {
            out.push(("architecture".into(), self.architecture.clone()));
        }

        if self.origin != "all" {
            out.push(("origin".into(), origin_label(&self.origin).into()));
        }

        if let Some(c) = &self.copies_of {
            out.push(("copies".into(), tr_args("library.copiesOf", &[("name", &c.name)])));
        }

        out
    }

    pub fn without_chip(mut self, id: &str) -> Self {
        match id {
            "creator" => self.creator.clear(),
            "status" => self.status = "all".into(),
            "architecture" => self.architecture = "all".into(),
            "origin" => self.origin = "all".into(),
            "copies" => self.copies_of = None,
            _ => {
                if let Some(tag) = id.strip_prefix("tag:") {
                    self.tags.retain(|t| t != tag);
                }
            }
        }

        self
    }
}

pub fn sort_label(sort: &str) -> &'static str {
    match sort {
        "recent" => tr("library.newestFirst"),
        "size" => tr("library.largestFirst"),
        "creator" => tr("common.creator"),
        "used" => tr("library.inUseFirst"),
        _ => tr("common.nameAZ"),
    }
}

pub fn status_label(status: &str) -> &'static str {
    match status {
        "used" => tr("common.inUse2"),
        "unused" => tr("common.unused"),
        "missing" => tr("library.fileNotFound"),
        "in-library" => tr("common.inLibrary"),
        "not-in-library" => tr("library.notInLibrary"),
        "not-found" => tr("library.notFound"),
        "offline" => tr("library.driveNotConnected"),
        _ => tr("common.any"),
    }
}

pub fn origin_label(origin: &str) -> &'static str {
    match origin {
        "built-in" => tr("library.builtIn"),
        "local" => tr("library.local"),
        "tone3000" => "Tone3000",
        "imported" => tr("common.imported2"),
        _ => tr("common.any"),
    }
}

pub fn same_text(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

pub fn same_category(a: &str, b: &str) -> bool {
    kind_name(a).to_lowercase() == kind_name(b).to_lowercase()
}

/// Whether a source's rows come from the engine's index. A folder on its own is listed from disk.
pub fn uses_index(source: &Source, filter: &ModelsFilter, query: &str) -> bool {
    match source {
        Source::All => filter.status != "in-library",
        Source::Folders => true,
        Source::Root(_) => {
            !query.trim().is_empty()
                || filter.category != "all"
                || !filter.tags.is_empty()
                || filter.status != "all"
                || filter.favourites_only
                || filter.copies_of.is_some()
        }
        _ => false,
    }
}

// ── Rows ───────────────────────────────────────────────────────────────────────

/// Whether a library entry passes the filter. `query` is lower case.
pub fn admits_library_row(row: &LibRow, filter: &ModelsFilter, query: &str, favourite: bool) -> bool {
    if let Some(c) = &filter.copies_of {
        return row.resource_type == c.resource_type && row.content_hash == c.content_hash;
    }

    let status = match filter.status.as_str() {
        "used" => row.in_use,
        "unused" => !row.in_use,
        "missing" | "not-found" => row.status == RowStatus::NotFound,
        "not-in-library" | "offline" => false,
        _ => true,
    };

    status
        && (filter.kind == "all" || row.resource_type == filter.kind)
        && (filter.category == "all" || same_category(&row.category, &filter.category))
        && (!filter.favourites_only || favourite)
        && (filter.architecture == "all" || row.architecture == filter.architecture)
        && (filter.origin == "all" || row.origin == filter.origin)
        && (filter.creator.is_empty() || same_text(&row.creator, &filter.creator))
        && filter.tags.iter().all(|t| row.tags.iter().any(|h| same_text(h, t)))
        && (query.is_empty() || matches_query(row, query))
}

/// The files of a folder that is listed from disk; only the kind and the search can narrow it.
pub fn admits_folder_file(row: &LibRow, filter: &ModelsFilter) -> bool {
    filter.kind == "all" || row.resource_type == filter.kind
}

fn matches_query(row: &LibRow, query: &str) -> bool {
    let has = |text: &str| text.to_lowercase().contains(query);
    let file_name = row.file_path.rsplit(['/', '\\']).next().unwrap_or("");
    [
        row.name.as_str(),
        row.category.as_str(),
        row.creator.as_str(),
        row.gear.as_str(),
        row.meta("gearMake"),
        row.meta("gearModel"),
        row.pack_title.as_str(),
        file_name,
    ]
    .into_iter()
    .any(has)
        || row.tags.iter().any(|t| has(t))
}

pub fn compare_rows(a: &LibRow, b: &LibRow, sort: &str) -> Ordering {
    let first = match sort {
        "recent" => b.added_ms.cmp(&a.added_ms),
        "size" => b.size_bytes.cmp(&a.size_bytes),
        "creator" => a
            .creator
            .is_empty()
            .cmp(&b.creator.is_empty())
            .then_with(|| compare_names(&a.creator, &b.creator)),
        "used" => b.in_use.cmp(&a.in_use),
        _ => Ordering::Equal,
    };

    first
        .then_with(|| compare_names(&a.name, &b.name))
        .then_with(|| b.origin_is_library.cmp(&a.origin_is_library))
        .then_with(|| a.key.cmp(&b.key))
}

/// Library rows and the index's pages in one order, without the files already listed as entries.
/// While the index has more pages, entries past its last loaded row wait for them.
pub fn merge_all_rows(
    library: Vec<LibRow>,
    index: Vec<LibRow>,
    index_total: usize,
    index_has_more: bool,
    sort: &str,
) -> (Vec<LibRow>, usize) {
    let norm = |p: &str| p.replace('\\', "/").to_lowercase();
    let mut ids: HashSet<String> = HashSet::new();
    let mut paths: HashSet<String> = HashSet::new();
    let mut hashes: HashSet<String> = HashSet::new();

    for r in &library {
        ids.insert(r.library_id.clone());

        if !r.file_path.is_empty() {
            paths.insert(norm(&r.file_path));
        }

        if !r.content_hash.is_empty() {
            hashes.insert(format!("{}:{}", r.resource_type, r.content_hash));
        }
    }

    let listed = index.len();
    let mut files: Vec<LibRow> = index
        .into_iter()
        .filter(|r| {
            !((!r.library_id.is_empty() && ids.contains(&r.library_id))
                || (!r.file_path.is_empty() && paths.contains(&norm(&r.file_path)))
                || (!r.content_hash.is_empty() && hashes.contains(&format!("{}:{}", r.resource_type, r.content_hash))))
        })
        .collect();
    let dropped = listed - files.len();
    let shown = library.len() + index_total.saturating_sub(dropped);
    files.sort_by(|a, b| compare_rows(a, b, sort));
    let mut library = library;
    library.sort_by(|a, b| compare_rows(a, b, sort));

    if index_has_more && let Some(last) = files.last() {
        library.retain(|r| compare_rows(r, last, sort) != Ordering::Greater);
    }

    library.extend(files);
    library.sort_by(|a, b| compare_rows(a, b, sort));
    (library, shown)
}

/// The keys from `anchor` to `target` in list order; just `target` when the anchor is not listed.
pub fn range_keys(ordered: &[String], anchor: Option<&str>, target: &str) -> Vec<String> {
    let at = |k: &str| ordered.iter().position(|o| o == k);
    let Some(to) = at(target) else { return Vec::new() };
    let Some(from) = anchor.and_then(at) else {
        return vec![target.to_string()];
    };
    ordered[from.min(to)..=from.max(to)].to_vec()
}

/// 12345 as "12,345".
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();

    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }

        out.push(c);
    }

    out
}

pub fn count_label(shown: usize, total: usize) -> String {
    if shown < total {
        tr_args("common.of", &[("count", &grouped(shown)), ("total", &grouped(total))])
    } else {
        grouped(shown)
    }
}

/// "3 models", "2 IRs" or "5 models and IRs".
pub fn describe_rows(rows: &[LibRow]) -> String {
    let irs = rows.iter().filter(|r| r.resource_type == "ir").count();
    let key = if irs == 0 {
        "library.modelCount"
    } else if irs == rows.len() {
        "tone3000.irs"
    } else {
        "library.modelsAndIrs"
    };
    tr_args(key, &[("count", &rows.len())])
}

/// Tags with how many hold each, A to Z, counting one spelling with another as one.
pub fn count_tags<'a>(lists: impl Iterator<Item = &'a [String]>) -> Vec<(String, usize)> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<(String, usize)> = Vec::new();

    for tags in lists {
        for t in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
            match at.get(&t.to_lowercase()) {
                Some(&i) => out[i].1 += 1,
                None => {
                    at.insert(t.to_lowercase(), out.len());
                    out.push((t.to_string(), 1));
                }
            }
        }
    }

    out.sort_by(|a, b| compare_names(&a.0, &b.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, name: &str) -> LibRow {
        LibRow {
            key: key.into(),
            name: name.into(),
            resource_type: "nam".into(),
            origin_is_library: key.starts_with("lib"),
            library_id: if key.starts_with("lib") {
                key.into()
            } else {
                String::new()
            },
            ..Default::default()
        }
    }

    #[test]
    fn sources_keep_their_key_and_fall_back_to_one_there_is() {
        for s in [
            Source::All,
            Source::Library,
            Source::Favourites,
            Source::Saved("Metal: A2".into()),
            Source::Folders,
            Source::Root("r1".into()),
        ] {
            assert_eq!(Source::parse(&s.key()), Some(s));
        }

        assert_eq!(Source::parse("folders:root:"), None);
        let roots = vec!["r2".to_string()];
        let gone = Source::Root("r1".into());
        assert_eq!(gone.clone().resolved(&[], &roots, &[]), Source::Root("r2".into()));
        assert_eq!(gone.resolved(&[], &[], &[]), Source::Folders);
        let saved = Source::Saved("x".into());
        assert_eq!(saved.clone().resolved(&[], &roots, &[]), Source::Library);
        assert_eq!(
            saved.clone().resolved(&["X".into()], &roots, &[]),
            Source::Saved("X".into())
        );
    }

    #[test]
    fn a_folder_forgets_what_only_the_library_can_be_asked() {
        let f = ModelsFilter {
            sort: "creator".into(),
            status: "unused".into(),
            architecture: "A2".into(),
            creator: "sam".into(),
            tags: vec!["live".into()],
            ..Default::default()
        }
        .for_group(Group::Folders);
        assert_eq!((f.sort.as_str(), f.status.as_str()), ("name", "all"));
        assert_eq!((f.architecture.as_str(), f.creator.as_str()), ("all", ""));
        assert_eq!(f.tags, ["live"]);
        assert_eq!(
            ModelsFilter {
                status: "offline".into(),
                ..Default::default()
            }
            .for_group(Group::All)
            .status,
            "offline"
        );
    }

    #[test]
    fn a_folder_is_listed_until_it_is_searched() {
        let root = Source::Root("r".into());
        let f = ModelsFilter::default();
        assert!(!uses_index(&root, &f, " "));
        assert!(uses_index(&root, &f, "plexi"));
        assert!(uses_index(&Source::Folders, &f, ""));
        assert!(!uses_index(&Source::Library, &f, "plexi"));
        let in_library = ModelsFilter {
            status: "in-library".into(),
            ..Default::default()
        };
        assert!(!uses_index(&Source::All, &in_library, ""));
    }

    #[test]
    fn tags_all_have_to_match_and_toggle_whatever_their_case() {
        let mut f = ModelsFilter::default();
        f.toggle_tag("Live");
        f.toggle_tag("gold");
        let mut r = row("lib:1", "Plexi");
        r.tags = vec!["live".into()];
        assert!(!admits_library_row(&r, &f, "", false));
        r.tags.push("GOLD".into());
        assert!(admits_library_row(&r, &f, "", false));
        f.toggle_tag("LIVE");
        assert_eq!(f.tags, ["gold"]);
    }

    #[test]
    fn the_search_reads_gear_and_file_names() {
        let mut r = row("lib:1", "Clean");
        r.file_path = "C:\\tones\\JTM45 bright.nam".into();
        let f = ModelsFilter::default();
        assert!(admits_library_row(&r, &f, "jtm45", false));
        assert!(!admits_library_row(&r, &f, "tones", false));
    }

    #[test]
    fn copies_ignore_the_other_filters() {
        let mut r = row("lib:1", "A");
        r.content_hash = "h".into();
        let f = ModelsFilter {
            favourites_only: true,
            copies_of: Some(CopiesOf {
                content_hash: "h".into(),
                resource_type: "nam".into(),
                name: "A".into(),
            }),
            ..Default::default()
        };
        assert!(admits_library_row(&r, &f, "", false));
        r.content_hash = "other".into();
        assert!(!admits_library_row(&r, &f, "", true));
    }

    #[test]
    fn kinds_follow_the_type_most_entries_have() {
        let c = |t: &str, k: &str, n: usize| (t.to_string(), k.to_string(), n);
        let counts = [
            c("nam", "amp", 5),
            c("nam", "Amps", 2),
            c("nam", "zzz", 1),
            c("ir", "cab", 4),
            c("nam", "full-rig", 3),
            c("ir", "", 1),
        ];
        let all = kind_options(&counts, None);
        assert_eq!(all[0].count, 16);
        assert_eq!(
            all.iter().map(|o| o.category.as_str()).collect::<Vec<_>>(),
            ["all", "all", "amp", "full-rig", "zzz", "all", "cab"]
        );
        assert_eq!(all[2].count, 7);
        let irs = kind_options(&counts, Some("ir"));
        assert_eq!(irs.len(), 2);
        assert_eq!(irs[0].count, 5);
    }

    #[test]
    fn entries_past_the_last_loaded_file_wait_for_its_page() {
        let lib = vec![row("lib:a", "Alpha"), row("lib:z", "Zeta")];
        let idx = vec![row("file:m", "Mid")];
        let (rows, shown) = merge_all_rows(lib.clone(), idx.clone(), 40, true, "name");
        assert_eq!(
            rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["Alpha", "Mid"]
        );
        assert_eq!(shown, 42);
        let (rows, _) = merge_all_rows(lib, idx, 1, false, "name");
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn a_file_filed_in_the_library_is_listed_once() {
        let mut lib = row("lib:a", "Alpha");
        lib.file_path = "C:/T/a.nam".into();
        let mut file = row("file:x", "Alpha");
        file.file_path = "c:\\t\\A.nam".into();
        let (rows, shown) = merge_all_rows(vec![lib], vec![file], 1, false, "name");
        assert_eq!((rows.len(), shown), (1, 1));
    }

    #[test]
    fn a_range_runs_either_way() {
        let keys: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        assert_eq!(range_keys(&keys, Some("c"), "a"), ["a", "b", "c"]);
        assert_eq!(range_keys(&keys, Some("gone"), "b"), ["b"]);
        assert!(range_keys(&keys, None, "gone").is_empty());
    }

    #[test]
    fn a_saved_filter_comes_back_as_it_was() {
        let f = ModelsFilter {
            kind: "ir".into(),
            category: "cab".into(),
            sort: "creator".into(),
            status: "unused".into(),
            origin: "imported".into(),
            creator: "sam".into(),
            tags: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        assert_eq!(ModelsFilter::from_saved(&f.to_saved("q")), f);
        assert_eq!(f.to_saved(" q ").query, "q");
    }

    #[test]
    fn counts_are_grouped_and_say_of_how_many() {
        assert_eq!(grouped(1234567), "1,234,567");
        assert_eq!(count_label(5, 1200), "5 of 1,200");
        assert_eq!(count_label(1200, 1200), "1,200");
    }

    #[test]
    fn a_collection_is_remembered_by_the_web_uis_key() {
        for c in Collection::ALL {
            let source = Source::Collection(c);
            assert_eq!(Source::parse(&source.key()), Some(source.clone()));
            assert_eq!(source.clone().resolved(&[], &[], &[c]), source);
            assert_eq!(source.resolved(&[], &[], &[]), Source::Library);
        }

        assert_eq!(Source::Collection(Collection::Blends).key(), "collections:blends");
        assert_eq!(Source::parse("collections:other"), None);
        assert_eq!(Source::parse("collections:"), None);
    }
}
