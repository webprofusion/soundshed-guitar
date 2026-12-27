//! The Edit dialog for one model or IR: its name, category and tags
//! (`resourceBrowser/editPopover.ts`). An empty category stays empty: nothing is filled in for the
//! user to save by accident.

use rune::{El, col, el, row, text, text_input};
use serde_json::{Value, json};

use super::chrome::{Ink, Menu, anchor_of, anchored, dialog, dialog_buttons, icon_button};
use super::row::{LibRow, norm_path};
use super::suggest::{Subject, suggest_tags};
use super::{Surface, known_tags, listing};
use crate::app_state::{AppState, OpenForm};
use crate::i18n::tr;
use crate::text_field::TextEdit;
use crate::theme::Theme;
use crate::ui::widgets::tag_pill_input;

#[derive(Clone, Debug, Default)]
pub struct EditDialog {
    pub resource_type: String,
    /// Empty for a file that is in no library, whose edit the index keeps.
    pub library_id: String,
    pub entry_id: String,
    pub file_path: String,
    pub name: TextEdit,
    pub category: TextEdit,
    pub tags: Vec<String>,
    pub new_tag: TextEdit,
    pub known: Vec<String>,
    pub suggested: Vec<String>,
}

impl EditDialog {
    pub fn request(&self) -> (&'static str, Value) {
        let mut tags = self.tags.clone();
        add_typed(&mut tags, &self.new_tag.text);
        let (name, category) = (self.name.text.trim(), self.category.text.trim());

        if self.library_id.is_empty() {
            let v = json!({
                "entryId": self.entry_id,
                "filePath": self.file_path,
                "resourceType": self.resource_type,
                "name": name,
                "category": category,
                "tags": tags,
            });
            return ("updateLocalIndexEntry", v);
        }

        let v = json!({
            "resourceType": self.resource_type,
            "resourceId": self.library_id,
            "name": if name.is_empty() { &self.library_id } else { name },
            "category": category,
            "tags": tags,
        });
        ("updateLibraryResource", v)
    }
}

/// Adds the tags of a text, which commas part, to those there are.
pub fn add_typed(tags: &mut Vec<String>, typed: &str) {
    for tag in typed.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
            tags.push(tag.to_string());
        }
    }
}

pub fn open(s: &mut AppState, on: Surface, row: &LibRow) {
    let entry = s
        .client
        .find_library_resource(&row.resource_type, &row.library_id)
        .cloned();

    if row.built_in {
        s.client.set_toast(tr("library.builtInModelsAndIrs"));
        return;
    }

    if !row.library_id.is_empty() && entry.is_none() {
        s.client.set_toast(format!(
            "{}. {}",
            tr("library.couldNotEdit"),
            tr("library.itIsNoLongerIn")
        ));
        return;
    }

    let known: Vec<String> = known_tags(s, None).into_iter().map(|t| t.0).collect();
    let mates: Vec<Vec<String>> = if row.pack_key.is_empty() {
        Vec::new()
    } else {
        let all = listing(s, on);
        all.rows
            .iter()
            .filter(|r| r.pack_key == row.pack_key && r.key != row.key)
            .map(|r| r.tags.clone())
            .collect()
    };
    s.dropdown = None;
    s.lib_ui.edit = Some(EditDialog {
        resource_type: row.resource_type.clone(),
        library_id: row.library_id.clone(),
        entry_id: row.index_entry_id.clone(),
        file_path: row.file_path.clone(),
        name: TextEdit::new(&row.name),
        category: TextEdit::new(&row.category),
        tags: row.tags.clone(),
        new_tag: TextEdit::new(""),
        suggested: suggest_tags(&Subject::of(row), &known, &mates, 6),
        known,
    });
    s.pending_focus_key = Some("lib-edit/name".to_string());
    s.form_filled(OpenForm::LibraryEdit);
}

pub fn save(s: &mut AppState) {
    let Some(d) = s.lib_ui.edit.take() else { return };
    let (message, payload) = d.request();
    let texts = |key: &str| payload[key].as_str().unwrap_or("").to_string();
    let (name, category) = (texts("name"), texts("category"));

    // The file's row shows the edit before the engine lists it again.
    if d.library_id.is_empty() {
        let tags: Vec<String> = serde_json::from_value(payload["tags"].clone()).unwrap_or_default();
        let path = norm_path(&d.file_path);
        let idx = &mut s.client.ext.local_index;

        for f in idx.items.iter_mut().chain(&mut idx.listing.files) {
            if norm_path(&f.path) == path {
                f.display_name = if name.is_empty() { f.name.clone() } else { name.clone() };
                f.category = category.clone();
                f.tags = tags.clone();
                // A new text at a new address: the list is drawn again.
                f.metadata = f.metadata.to_vec().into();
            }
        }
    }

    s.proto.send(message, payload);
    s.client.set_toast(format!("{}: {name}", tr("common.saved")));
}

fn draft(s: &mut AppState) -> &mut EditDialog {
    s.lib_ui.edit.get_or_insert_with(Default::default)
}

pub fn build(s: &AppState, theme: &Theme) -> Option<El> {
    let d = s.lib_ui.edit.as_ref()?;
    let field = |key: &str, label: &str, input: El, extra: Option<El>| {
        col()
            .w_full()
            .gap(5.0)
            .child(
                text(label)
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.modal_text_secondary()),
            )
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .child(
                        row()
                            .grow(1.0)
                            .w(0.0)
                            .min_w(0.0)
                            .h(30.0)
                            .px(9.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(input.key(key)),
                    )
                    .children(extra),
            )
    };
    let line = |edit: &TextEdit, label: &str| {
        text_input(edit, theme.ui_font(12.0, 400.0))
            .single_line()
            .label(label)
            .help(label)
            .color(theme.modal_text())
            .grow(1.0)
            .min_w(0.0)
            .on_submit(|s: &mut AppState, _tx| save(s))
    };
    // An IR is filed under its slot, so its two categories are offered.
    let kinds = (d.resource_type == "ir").then(|| {
        anchored(
            icon_button(
                s,
                "lib-edit/kinds",
                "ui-chevron-down",
                10.0,
                theme.modal_text_muted(),
                Ink::dialog(theme).hover(),
                tr("common.category"),
                |s| {
                    let mut m = Menu::default();

                    for (value, label) in [("cab", tr("library.cabs")), ("reverb", tr("library.reverbs"))] {
                        m.item(label, move |s| draft(s).category = TextEdit::new(value));
                    }

                    let at = anchor_of(s, "lib-edit/kinds");
                    m.open(s, "lib-edit/kinds", at);
                },
            ),
            "lib-edit/kinds",
        )
    });
    let mut offers = row().w_full().gap(5.0).center_y().flex_wrap();
    let left: Vec<&String> = d
        .suggested
        .iter()
        .filter(|t| !d.tags.iter().any(|h| h.eq_ignore_ascii_case(t)))
        .collect();

    if !left.is_empty() {
        offers = offers.child(
            text(tr("common.suggested"))
                .font(theme.ui_font(10.5, 500.0))
                .color(theme.modal_text_muted()),
        );
    }

    for tag in &left {
        let add = (*tag).clone();
        offers = offers.child(super::bulk::offer_chip(theme, "lib-edit/offer", tag, move |s| {
            add_typed(&mut draft(s).tags, &add)
        }));
    }

    let body = col()
        .w_full()
        .px(18.0)
        .py(14.0)
        .gap(12.0)
        .child(field(
            "lib-edit/name",
            tr("common.name"),
            line(&d.name, tr("common.name"))
                .on_edit(|s: &mut AppState| &mut draft(s).name)
                .on_layout_tx(|s, _, tx| crate::ui::dialog::take_focus(s, tx, "lib-edit/name")),
            None,
        ))
        .child(field(
            "lib-edit/category",
            tr("common.category"),
            line(&d.category, tr("common.category")).on_edit(|s: &mut AppState| &mut draft(s).category),
            kinds,
        ))
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(
                    text(tr("common.tags"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(tag_pill_input(
                    "lib-edit/tags",
                    theme,
                    &s.assets,
                    &d.tags,
                    // The box's own list comes up once something is typed.
                    if d.new_tag.text.trim().is_empty() {
                        &[]
                    } else {
                        &d.known
                    },
                    &d.new_tag,
                    tr("library.typeOrPickTags"),
                    |s| &mut draft(s).new_tag,
                    |s, tag| {
                        let d = draft(s);
                        add_typed(&mut d.tags, &tag);
                        d.new_tag = TextEdit::new("");
                    },
                    |s, tag| draft(s).tags.retain(|t| *t != tag),
                )),
        )
        .children((!left.is_empty()).then_some(offers));
    let title = if d.resource_type == "ir" {
        tr("library.editIr")
    } else {
        tr("library.editModel")
    };
    let foot = dialog_buttons(
        s,
        theme,
        "lib-edit",
        tr("common.save"),
        false,
        |s| s.close_form(OpenForm::LibraryEdit),
        save,
    );
    Some(dialog(
        s,
        theme,
        "lib-edit",
        440.0,
        title,
        "",
        el().w_full().child(body),
        foot,
        |s| s.close_form(OpenForm::LibraryEdit),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_entry_is_saved_in_one_message() {
        let mut d = EditDialog {
            resource_type: "nam".into(),
            library_id: "id1".into(),
            tags: vec!["Live".into()],
            new_tag: TextEdit::new("live, hot"),
            ..Default::default()
        };
        let (message, v) = d.request();
        assert_eq!(message, "updateLibraryResource");
        assert_eq!((v["name"].as_str(), v["category"].as_str()), (Some("id1"), Some("")));
        assert_eq!(v["tags"], json!(["Live", "hot"]));

        d.library_id.clear();
        d.entry_id = "e1".into();
        d.file_path = "D:/a.nam".into();
        let (message, v) = d.request();
        assert_eq!(message, "updateLocalIndexEntry");
        assert_eq!(
            (v["entryId"].as_str(), v["filePath"].as_str()),
            (Some("e1"), Some("D:/a.nam"))
        );
    }
}
