//! The preset chooser's list and folders. The arrows beside the preset step through the same list
//! the chooser shows.

use super::*;
use crate::model_ext::PresetFolder;
use std::collections::HashMap;

/// The id the engine and the web UI give "All Presets"; the chooser itself holds it as "".
const ALL_FOLDER_ID: &str = "__all__";

/// What the open "⋯" menu of a preset list is for.
#[derive(Clone, Debug, PartialEq)]
pub enum ChooserMenuFor {
    Preset(String),
    /// The folders to move the preset to.
    MovePreset(String),
    Folder(String),
}

/// Payload for a folder dragged onto another to nest it.
#[derive(Clone, Debug)]
pub struct PresetFolderDrag {
    pub folder_id: String,
}

/// Whether `folder` is one the user can file presets in, not All, Recents or Favourites.
pub fn is_real_folder(folder: &str) -> bool {
    !folder.is_empty() && !folder.starts_with("__")
}

/// Whether `id` is `root` or anywhere under it.
fn holds_folder(root: &PresetFolder, id: &str) -> bool {
    root.id == id || root.children.iter().any(|child| holds_folder(child, id))
}

/// The first folder `preset` is filed in itself, a folder before those inside it.
fn folder_of_preset<'a>(folders: &'a [PresetFolder], preset: &str) -> Option<&'a PresetFolder> {
    folders.iter().find_map(|folder| {
        if folder.preset_ids.iter().any(|id| id == preset) {
            Some(folder)
        } else {
            folder_of_preset(&folder.children, preset)
        }
    })
}

/// The tags worth offering, each with how many presets it finds together with the ones already chosen:
/// those that find any, and the chosen ones, which must be there to be turned off. In name order.
/// `presets` are the folder's, before any tag or search has narrowed them.
pub fn offered_preset_tags<'a>(
    presets: impl IntoIterator<Item = &'a PresetSummary>,
    chosen: &'a HashSet<String>,
) -> Vec<(String, usize)> {
    let mut counts: HashMap<&str, usize> = chosen.iter().map(|tag| (tag.as_str(), 0)).collect();

    for preset in presets {
        if chosen.iter().all(|tag| preset.tags.contains(tag)) {
            let tags: HashSet<&str> = preset.tags.iter().map(String::as_str).collect();

            for tag in tags.into_iter().filter(|tag| !tag.trim().is_empty()) {
                *counts.entry(tag).or_default() += 1;
            }
        }
    }

    let mut offered: Vec<(String, usize)> = counts.into_iter().map(|(tag, n)| (tag.to_string(), n)).collect();
    offered.sort_by(|a, b| crate::name_order::compare_names(&a.0, &b.0).then_with(|| a.0.cmp(&b.0)));
    offered
}

/// The words of a search. Each must be found, in any order.
pub fn search_words(query: &str) -> Vec<String> {
    query.to_lowercase().split_whitespace().map(str::to_string).collect()
}

/// Whether every word is somewhere in the preset or in `folder`, its folder's path, not all of them in
/// one place (`presetMatchesSearch`).
pub fn preset_matches(preset: &PresetSummary, folder: &str, words: &[String]) -> bool {
    // Joined by a line break, which no word holds, so a word cannot match across two of them.
    let mut all = [preset.name.as_str(), &preset.description, folder].join("\n");

    for name in preset.tags.iter().chain(&preset.contents) {
        all.push('\n');
        all.push_str(name);
    }

    let all = all.to_lowercase();
    words.iter().all(|word| all.contains(word))
}

/// Puts presets by name, or the highest rated first and the unrated last. Recents come newest first,
/// and keep that order by name (`presetSort` in logic-cases.json).
pub fn sort_presets(list: &mut [&PresetSummary], by_rating: bool, recents: bool, ratings: &HashMap<String, i32>) {
    if recents && !by_rating {
        return;
    }

    let rating = |p: &PresetSummary| match by_rating {
        true => ratings.get(&p.id).copied().unwrap_or(0),
        false => 0,
    };
    list.sort_by(|a, b| {
        let names = crate::name_order::compare_names(&a.name, &b.name);
        rating(b).cmp(&rating(a)).then(names).then_with(|| a.id.cmp(&b.id))
    });
}

impl AppState {
    /// Whether the lists have the highest rated first, not by name: a setting all three UIs keep.
    pub fn presets_by_rating(&self) -> bool {
        let ext = &self.client.ext;
        ext.setting_str(app_config::PRESETS_SORT, app_config::PRESETS_SORT_DEFAULT) == "rating"
    }

    pub fn sort_presets_by_rating(&mut self, by_rating: bool) {
        let sort = if by_rating { "rating" } else { "name" };
        self.proto
            .set_app_setting(&mut self.client, app_config::PRESETS_SORT, serde_json::json!(sort));
    }

    /// The presets the chooser's open folder holds, or none for "All Presets".
    pub fn chooser_folder_ids(&self) -> Option<HashSet<String>> {
        self.preset_ids_in(&self.preset_chooser_folder)
    }

    fn preset_ids_in(&self, folder: &str) -> Option<HashSet<String>> {
        match folder {
            "" => None,
            "__recents__" => Some(self.client.ext.preset_recents.iter().cloned().collect()),
            "__favorites__" => Some(self.client.favorite_preset_ids.iter().cloned().collect()),
            id => crate::ui::tones::find_folder_recursive(&self.client.ext.preset_folders, id).map(|folder| {
                let mut ids = HashSet::new();
                folder.collect_all_preset_ids(&mut ids);
                ids
            }),
        }
    }

    /// The presets the chooser's folder, source, tags and search leave, in the order it shows them
    /// (`getFilteredPresets`).
    pub fn chooser_presets(&self) -> Vec<&PresetSummary> {
        self.filtered_presets(&self.preset_chooser_folder)
    }

    fn filtered_presets(&self, folder: &str) -> Vec<&PresetSummary> {
        let words = search_words(&self.preset_search.text);
        let mut list = self.presets_in(folder);
        list.retain(|p| self.preset_chooser_tags.iter().all(|tag| p.tags.contains(tag)));

        if !words.is_empty() {
            let paths = self.preset_folder_paths();
            list.retain(|p| preset_matches(p, paths.get(p.id.as_str()).map_or("", String::as_str), &words));
        }

        let ratings = &self.client.ext.preset_ratings;
        let recents = &self.client.ext.preset_recents;
        let on_recents = folder == "__recents__";

        if on_recents {
            list.sort_by_key(|p| recents.iter().position(|r| *r == p.id).unwrap_or(usize::MAX));
        }

        sort_presets(&mut list, self.presets_by_rating(), on_recents, ratings);
        list
    }

    /// The presets of the chooser's folder and source, before its tags and search narrow them.
    pub fn chooser_folder_presets(&self) -> Vec<&PresetSummary> {
        self.presets_in(&self.preset_chooser_folder)
    }

    fn presets_in(&self, folder: &str) -> Vec<&PresetSummary> {
        let in_folder = self.preset_ids_in(folder);
        let source = self.preset_source();
        self.client
            .preset_list
            .iter()
            .filter(|p| match source {
                PresetFilter::All => true,
                PresetFilter::Factory => p.source == "factory",
                PresetFilter::User => p.source != "factory",
            })
            .filter(|p| in_folder.as_ref().is_none_or(|ids| ids.contains(&p.id)))
            .collect()
    }

    /// The preset `delta` places from the active one in the chooser's list, round its ends. From a
    /// preset the list does not hold, forwards goes to the first and back to the last. Recents is
    /// stepped through as the whole library: each load reorders it, so Next would go to and fro
    /// between two presets. With an empty list it steps through every preset, so the buttons always
    /// do something.
    pub fn stepped_preset(&self, delta: isize) -> Option<String> {
        let folder = match self.preset_chooser_folder.as_str() {
            "__recents__" => "",
            folder => folder,
        };

        let mut list = self.filtered_presets(folder);

        if list.is_empty() {
            list = self.client.preset_list.iter().collect();
            sort_presets(
                &mut list,
                self.presets_by_rating(),
                false,
                &self.client.ext.preset_ratings,
            );
        }

        let last = list.len().checked_sub(1)?;
        let at = list.iter().position(|p| p.id == self.client.active_preset_id);

        let to = match at {
            Some(i) => (i as isize + delta).rem_euclid(list.len() as isize) as usize,
            None if delta < 0 => last,
            None => 0,
        };

        Some(list[to].id.clone())
    }

    /// Opens or closes the chooser, on the page that shows the active preset. When the open folder
    /// does not list it, the folder it is filed in opens, else All. A filter may hide it there too:
    /// then the folder stays, unless it lists nothing (`revealActivePresetInChooser`).
    pub fn toggle_preset_chooser(&mut self) {
        let open = !self.preset_chooser_open;
        self.close_all_popovers();
        self.preset_chooser_open = open;

        if open {
            let active = self.client.active_preset_id.clone();
            let place = |s: &Self| s.chooser_presets().iter().position(|p| p.id == active);
            let mut at = place(self);

            if at.is_none() && !active.is_empty() {
                let folder = folder_of_preset(&self.client.ext.preset_folders, &active)
                    .map_or_else(String::new, |folder| folder.id.clone());
                self.preset_chooser_tab = PresetChooserTab::Presets;

                if self.filtered_presets(&folder).iter().any(|p| p.id == active) {
                    self.open_chooser_folder(&folder);
                } else if self.chooser_presets().is_empty() {
                    self.open_chooser_folder("");
                }

                at = place(self);
            }

            self.preset_chooser_reveal = at.is_some();
        }
    }

    /// Opens a folder in the chooser and has the engine remember it, as New and Save As file the
    /// preset in it.
    pub fn open_chooser_folder(&mut self, folder: &str) {
        self.preset_chooser_folder = folder.to_string();
        let id = if folder.is_empty() { ALL_FOLDER_ID } else { folder };
        self.client.ext.active_folder_id = id.to_string();
        self.chooser_folder_seen = id.to_string();
        self.proto
            .send("selectPresetFolder", serde_json::json!({ "folderId": id }));
    }

    /// Follows the folder the engine says is open: the one stored last time, or All after the open
    /// one was deleted.
    pub(super) fn follow_stored_folder(&mut self) {
        let stored = &self.client.ext.active_folder_id;

        if *stored != self.chooser_folder_seen {
            self.chooser_folder_seen = stored.clone();
            self.preset_chooser_folder = if stored == ALL_FOLDER_ID {
                String::new()
            } else {
                stored.clone()
            };
        }
    }

    /// Each filed preset's folder and those it is in, "Pack > Leads", by preset id.
    pub fn preset_folder_paths(&self) -> HashMap<&str, String> {
        fn walk<'a>(folders: &'a [PresetFolder], parent: &str, paths: &mut HashMap<&'a str, String>) {
            for f in folders {
                let path = if parent.is_empty() {
                    f.name.clone()
                } else {
                    format!("{parent} > {}", f.name)
                };

                for id in &f.preset_ids {
                    paths.entry(id).or_insert_with(|| path.clone());
                }

                walk(&f.children, &path, paths);
            }
        }

        let mut paths = HashMap::new();
        walk(&self.client.ext.preset_folders, "", &mut paths);
        paths
    }

    /// Asks for the name of a new folder in `parent` ("" for the top).
    pub fn ask_new_preset_folder(&mut self, parent: &str) {
        self.ask_prompt(
            tr("presets.newFolder"),
            "",
            tr("common.name"),
            "",
            tr("presets.create"),
            ConfirmAction::NewPresetFolder(parent.to_string()),
        );
    }

    pub(crate) fn create_folder_in(&mut self, name: &str, parent: &str) {
        let name = name.trim();

        if name.is_empty() {
            self.client.set_toast(format!(
                "{}: {}",
                tr("presets.folderNameRequired"),
                tr("presets.enterAFolderNameTo")
            ));
            return;
        }

        self.proto.create_preset_folder(name, parent);
        self.client
            .set_toast(format!("{}: {name}", tr("library.folderCreated")));
    }

    pub fn ask_rename_preset_folder(&mut self, id: &str, name: &str) {
        self.ask_prompt(
            tr("common.renameFolder"),
            tr_args("app.enterANewNameFor", &[("fnameRen", &name)]),
            tr("app.folderName"),
            name,
            tr("common.rename"),
            ConfirmAction::RenamePresetFolder(id.to_string()),
        );
    }

    pub fn ask_delete_preset_folder(&mut self, id: &str, name: &str) {
        self.ask_confirm(
            tr("common.deleteFolder"),
            tr_args("presets.deleteFolderAndAllSubfolders", &[("name", &name)]),
            tr("common.delete"),
            ConfirmAction::DeleteFolder(id.to_string()),
        );
    }

    /// Files a preset in `folder` ("" for none).
    pub fn file_preset_in_folder(&mut self, preset_id: &str, folder: &str) {
        let id = if folder.is_empty() { ALL_FOLDER_ID } else { folder };
        self.proto.move_preset_to_folder(preset_id, id);
    }

    /// Nests one folder in another ("" for the top). A folder cannot go into itself or under itself.
    pub fn nest_preset_folder(&mut self, folder_id: &str, parent: &str) {
        let moved = crate::ui::tones::find_folder_recursive(&self.client.ext.preset_folders, folder_id);

        if moved.is_some_and(|f| !holds_folder(f, parent)) {
            self.proto.move_preset_folder(folder_id, parent);
        }
    }

    /// Lists a preset New has just made, and files it in the folder that was open, though it is
    /// only stored once saved (`adoptCreatedPreset`).
    pub(super) fn adopt_created_preset(&mut self) {
        let id = self.client.active_preset_id.clone();

        if !self.client.active_preset_created || id.is_empty() {
            return;
        }

        let name = self.client.preset_title().to_string();

        if !self.client.preset_list.iter().any(|p| p.id == id) {
            let preset = self.client.active_preset.as_ref();
            self.client.preset_list.insert(
                0,
                PresetSummary {
                    id: id.clone(),
                    name: name.clone(),
                    category: preset.map(|p| p.category.clone()).unwrap_or_default(),
                    source: "user".to_string(),
                    ..Default::default()
                },
            );
        }

        if self.adopted_preset != id {
            self.adopted_preset = id.clone();

            if is_real_folder(&self.preset_chooser_folder) {
                let folder = self.preset_chooser_folder.clone();
                self.file_preset_in_folder(&id, &folder);
            }

            self.client
                .set_toast(format!("{}: {name}", tr("presets.presetCreated")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text_field::TextEdit;

    fn library() -> AppState {
        let mut s = AppState::for_tests();
        let preset = |id: &str, name: &str, source: &str, tags: &[&str]| PresetSummary {
            id: id.into(),
            name: name.into(),
            source: source.into(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            ..Default::default()
        };
        s.client.preset_list = vec![
            preset("u1", "Zebra", "user", &["lead"]),
            preset("f1", "Album", "factory", &["Lead"]),
            preset("f2", "Metal", "factory", &["lead"]),
        ];
        let folder = |id: &str, presets: &[&str], children: Vec<PresetFolder>| PresetFolder {
            id: id.into(),
            name: id.to_uppercase(),
            preset_ids: presets.iter().map(|p| p.to_string()).collect(),
            children,
            ..Default::default()
        };
        s.client.ext.preset_folders = vec![folder("top", &["u1"], vec![folder("sub", &["f2"], vec![])])];
        s
    }

    fn ids(s: &AppState) -> Vec<&str> {
        s.chooser_presets().iter().map(|p| p.id.as_str()).collect()
    }

    #[test]
    fn the_arrows_step_through_what_the_chooser_shows() {
        let mut s = library();
        assert_eq!(ids(&s), ["f1", "f2", "u1"]);
        s.client.active_preset_id = "u1".into();
        assert_eq!(s.stepped_preset(1).as_deref(), Some("f1"));

        s.preset_chooser_folder = "top".into();
        assert_eq!(ids(&s), ["f2", "u1"]);
        assert_eq!(s.stepped_preset(1).as_deref(), Some("f2"));
        s.client.active_preset_id = "f1".into();
        assert_eq!(s.stepped_preset(-1).as_deref(), Some("u1"));

        // Each load reorders Recents.
        s.preset_chooser_folder = "__recents__".into();
        s.client.ext.preset_recents = vec!["f2".into(), "f1".into()];
        s.client.active_preset_id = "f2".into();
        assert_eq!(ids(&s), ["f2", "f1"]);
        assert_eq!(s.stepped_preset(1).as_deref(), Some("u1"));

        s.preset_search = TextEdit::new("nothing like it");
        assert_eq!(ids(&s), [""; 0]);
        assert_eq!(
            s.stepped_preset(1).as_deref(),
            Some("u1"),
            "with nothing listed, through every preset"
        );
    }

    #[test]
    fn a_tag_filter_matches_the_tag_as_it_is_written() {
        let mut s = library();
        s.preset_chooser_tags.insert("lead".into());
        assert_eq!(ids(&s), ["f2", "u1"]);
    }

    #[test]
    fn the_folder_the_engine_kept_opens_and_a_local_choice_stays() {
        let mut s = library();
        s.client.ext.active_folder_id = "top".into();
        s.follow_stored_folder();
        assert_eq!(s.preset_chooser_folder, "top");

        s.open_chooser_folder("");
        s.follow_stored_folder();
        assert_eq!(s.preset_chooser_folder, "");
        assert_eq!(s.client.ext.active_folder_id, "__all__");
    }

    #[test]
    fn a_folder_holds_itself_and_what_is_under_it() {
        let s = library();
        let top = &s.client.ext.preset_folders[0];
        assert!(holds_folder(top, "top") && holds_folder(top, "sub"));
        assert!(!holds_folder(&top.children[0], "top"));
    }

    #[test]
    fn a_new_preset_is_listed_once_and_said_once() {
        let mut s = library();
        s.client.active_preset_id = "new".into();
        s.client.active_preset_created = true;
        s.adopt_created_preset();
        assert_eq!(s.client.preset_list[0].id, "new");
        assert!(s.client.toast.take().is_some());

        s.adopt_created_preset();
        assert_eq!(s.client.preset_list.iter().filter(|p| p.id == "new").count(), 1);
        assert!(s.client.toast.is_none());
    }

    #[test]
    fn the_chooser_opens_on_the_active_preset() {
        let mut s = library();
        s.client.preset_list = (0..100)
            .map(|i| PresetSummary {
                id: format!("p{i}"),
                name: format!("Preset {i:03}"),
                source: "user".into(),
                ..Default::default()
            })
            .collect();
        s.client.active_preset_id = "p85".into();
        s.toggle_preset_chooser();
        assert!(s.preset_chooser_open && s.preset_chooser_reveal);

        s.viewport = [1200.0, 850.0];
        let mut rt = rune::Runtime::new(s, crate::ui::shell::view, (1200.0, 850.0), rune::Env::new(true, 1.0));

        for i in 0..60 {
            rt.frame(i as f64 / 60.0);
        }

        assert!(rt.find("pc/row/p85").is_some(), "its row is in view");
        assert!(rt.find("pc/row/p5").is_none(), "only what is in view is built");

        // The "…" of a row, then its Move to folder.
        rt.click("pc/more/p85");
        rt.frame(1.1);
        rt.click("preset-menu/move");
        rt.frame(1.2);
        assert!(matches!(
            rt.state.preset_chooser_menu,
            Some((ChooserMenuFor::MovePreset(_), ..))
        ));
    }

    #[test]
    fn a_new_folder_is_asked_for_by_name() {
        let mut s = library();
        s.ask_new_preset_folder("top");
        let asked = s.confirm_modal.take().expect("asks").action;
        assert!(matches!(&asked, ConfirmAction::NewPresetFolder(p) if p == "top"));
        s.execute_confirm_action_with_text(asked, "  ");
        assert!(
            s.client
                .toast
                .take()
                .unwrap()
                .contains(tr("presets.folderNameRequired"))
        );

        let paths = s.preset_folder_paths();
        assert_eq!(paths["f2"], "TOP > SUB");
        assert!(!paths.contains_key("f1"));
    }

    #[test]
    fn the_filter_row_makes_a_folder_in_the_one_on_show() {
        let mut s = library();
        s.toggle_preset_chooser();
        s.open_chooser_folder("top");
        s.viewport = [1200.0, 850.0];
        let mut rt = rune::Runtime::new(s, crate::ui::shell::view, (1200.0, 850.0), rune::Env::new(true, 1.0));

        for i in 0..60 {
            rt.frame(i as f64 / 60.0);
        }

        rt.click("pc/new-folder-here");
        rt.frame(1.1);
        rt.frame(1.2);
        assert!(rt.find("lib-pop/folder-name").is_some());

        // Nothing typed: Create is off and the flyout stays.
        rt.click("lib-pop/folder-create");
        rt.frame(1.3);
        assert!(rt.state.lib_ui.popover.is_some());
        rt.state.lib_ui.folder_name = TextEdit::new(" Encores ");
        rt.frame(1.4);
        rt.click("lib-pop/folder-create");
        rt.frame(1.5);
        assert!(rt.state.lib_ui.popover.is_none());
        assert!(rt.state.preset_chooser_open, "the library stays open");
        assert!(rt.state.client.toast.as_ref().unwrap().contains("Encores"));
    }

    #[test]
    fn the_chooser_opens_the_folder_of_the_active_preset() {
        let mut s = library();
        s.client.ext.preset_folders.push(PresetFolder {
            id: "other".into(),
            ..Default::default()
        });
        s.open_chooser_folder("other");
        s.client.active_preset_id = "f2".into();
        s.toggle_preset_chooser();
        assert_eq!(s.preset_chooser_folder, "sub");
        assert_eq!(s.client.ext.active_folder_id, "sub");
        assert!(s.preset_chooser_reveal);
        s.toggle_preset_chooser();

        // A folder that lists it, also through one inside it, stays.
        s.open_chooser_folder("top");
        s.toggle_preset_chooser();
        assert_eq!(s.preset_chooser_folder, "top");
        s.toggle_preset_chooser();

        // One filed nowhere is under All.
        s.client.active_preset_id = "f1".into();
        s.toggle_preset_chooser();
        assert_eq!(s.preset_chooser_folder, "");
        assert!(s.preset_chooser_reveal);
        s.toggle_preset_chooser();

        // One a filter hides does not open its folder, where it would not be listed either.
        s.client.active_preset_id = "f2".into();
        s.preset_search = TextEdit::new("zebra");
        s.toggle_preset_chooser();
        assert_eq!(s.preset_chooser_folder, "");
        assert_eq!(ids(&s), ["u1"]);
    }
}
