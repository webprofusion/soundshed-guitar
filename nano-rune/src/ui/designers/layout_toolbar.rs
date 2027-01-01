//! The layout designer's toolbar: the layout's name, undo, the view, what is done with the whole
//! layout, and Save. The file actions are in a menu where there is no room for them.

use super::layout_designer::{Room, room_for};
use super::layout_keys::toggle_preview;
use super::layout_save::{duplicate_layout, export_layout, save_layout};
use super::layout_viewport::{fit_view, set_zoom, step_zoom, view};
use super::*;
use crate::app_state::DropdownItem;
use crate::ui::dialog::close_button;
use crate::ui::fit_row::{as_icons, keep_label};
use crate::ui::widgets::{icon_dropdown, record_anchor};
use std::rc::Rc;

const TOOL_H: f32 = 28.0;
/// The most letters a layout's name has.
const MAX_NAME: usize = 60;
const ADD: &str = "ld/add";

/// Something done with the whole layout.
struct FileAction {
    key: &'static str,
    icon: &'static str,
    label: &'static str,
    help: &'static str,
    press: fn(&mut AppState),
}

const FILE_ACTIONS: [FileAction; 5] = [
    FileAction {
        key: "ld/import",
        icon: "ui-folder",
        label: "common.import",
        help: "common.import",
        press: import_layout,
    },
    FileAction {
        key: "ld/export",
        icon: "ui-upload",
        label: "layouts.export",
        help: "layouts.export",
        press: export_layout,
    },
    FileAction {
        key: "ld/reset",
        icon: "ui-reset",
        label: "common.reset",
        help: "common.reset",
        press: reset_layout_designer_in_place,
    },
    FileAction {
        key: "ld/dup",
        icon: "ui-copy",
        label: "common.duplicate",
        help: "common.duplicate",
        press: duplicate_layout,
    },
    FileAction {
        key: "ld/del-lay",
        icon: "ui-trash",
        label: "common.delete",
        help: "layouts.deleteThisLayout",
        press: ask_delete,
    },
];

fn import_layout(s: &mut AppState) {
    commit_fields(s);
    s.proto.import_effect_layout(&crate::layout_rules::new_id("layout"));
}

/// Whether the draft is of a layout that is in the library.
fn is_saved(s: &AppState) -> bool {
    let own = str_at(&s.layout_designer.doc, "/layoutId");
    let library = s.client.ext.layout_library.by_effect_type.values();
    !own.is_empty() && library.flatten().any(|e| !e.is_factory && e.layout.layout_id == own)
}

fn is_off(s: &AppState, action: &FileAction) -> bool {
    match action.key {
        "ld/del-lay" => !is_saved(s) || s.layout_designer.saving,
        // The save under way would store the copy.
        "ld/dup" => s.layout_designer.saving,
        _ => false,
    }
}

fn ask_delete(s: &mut AppState) {
    let doc = &s.layout_designer.doc;
    let [effect_type, id, blend] = ["/effectType", "/layoutId", "/blendId"].map(|key| str_at(doc, key).to_string());
    let name = draft_name(&s.layout_designer);
    crate::ui::layout_switch::ask_delete_layout(s, &effect_type, &id, &blend, &name);
}

pub(super) fn build_toolbar(s: &AppState, theme: &Theme) -> El {
    let bar = Toolbar { s, theme };
    let room = room_for(s);

    if room == Room::Small {
        return col()
            .w_full()
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(bar.close())
                    .child(bar.name().w(0.0).grow(1.0).min_w(0.0))
                    .children(bar.unsaved())
                    .child(bar.save()),
            )
            .child(as_icons(|| {
                row()
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .children(bar.undo())
                    .children(bar.shown())
                    .children(bar.zoom())
                    .child(spacer())
                    .child(bar.more())
            }));
    }

    fit_row(s, "ld/head", || {
        let line = row()
            .gap(6.0)
            .center_y()
            .child(bar.close())
            .child(bar.name().w(if room == Room::Wide { 170.0 } else { 150.0 }))
            .child(bar.effect())
            .children(bar.unsaved());
        let line = if room == Room::Wide {
            line
        } else {
            line.child(bar.add())
        };
        let line = line.children(bar.undo()).children(bar.shown()).children(bar.zoom());

        if room == Room::Wide {
            line.children(FILE_ACTIONS.iter().map(|a| bar.file(a)))
        } else {
            line.child(bar.more())
        }

        .child(bar.save())
    })
}

struct Toolbar<'a> {
    s: &'a AppState,
    theme: &'a Theme,
}

impl Toolbar<'_> {
    fn tool(
        &self,
        key: &str,
        look: ButtonLook,
        icon: Option<&str>,
        label: Option<&str>,
        off: bool,
        press: fn(&mut AppState),
    ) -> El {
        let w = label.is_none().then_some(TOOL_H);
        skinned_button(
            key,
            self.theme,
            &self.s.assets,
            look,
            icon,
            label,
            w,
            TOOL_H,
            11.0,
            off,
            press,
        )
    }

    fn close(&self) -> El {
        close_button(self.s, self.theme, "ld/x", request_close_layout_designer)
            .help(tr("layouts.closeTheLayoutDesignerEsc"))
    }

    fn name(&self) -> El {
        let ld = &*self.s.layout_designer;
        let commit = Rc::new(|s: &mut AppState, typed: &str| {
            let name = match typed.trim() {
                "" => s.layout_designer.fallback_name.clone(),
                name => name.chars().take(MAX_NAME).collect(),
            };

            edit(s, "name", |doc| put(doc, "/name", Some(json!(name))));
        });
        let field = Props::new(self.s, self.theme).field(
            "ld/name",
            tr("layouts.name"),
            // One never named has its effect's name, which its next save writes.
            &draft_name(ld),
            tr("layouts.untitledLayout"),
            commit,
        );
        row().child(field.help(tr("layouts.layoutNameShownInThe")))
    }

    fn effect(&self) -> El {
        let words = tr_args("layouts.for", &[("effectName", &self.s.layout_designer.fallback_name)]);
        text(words.trim_start_matches([' ', '·']))
            .font(self.theme.ui_font(11.0, 500.0))
            .color(self.theme.modal_text_muted())
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .truncate()
    }

    fn unsaved(&self) -> Option<El> {
        draft_changed(&self.s.layout_designer).then(|| {
            text(tr("app.unsaved"))
                .key("ld/unsaved")
                .font(self.theme.ui_font(10.5, 700.0))
                .color(self.theme.warning())
        })
    }

    /// The button that opens the Add list, where the list has no place of its own.
    fn add(&self) -> El {
        let button = self.tool(
            ADD,
            if self.s.layout_designer.add_at.is_some() {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some("ui-plus"),
            Some(tr("common.add")),
            self.s.layout_designer.preview,
            |s| {
                let [x, y, _, h] = s.anchor_rects.get(ADD).copied().unwrap_or([8.0, 40.0, 0.0, 0.0]);
                open_add_list(s, [x, y + h + 4.0]);
            },
        );
        record_anchor(button.help(tr("layouts.addToLayout")), ADD)
    }

    fn undo(&self) -> [El; 2] {
        let ld = &*self.s.layout_designer;
        let steps = |count: usize, none: &str, some: &str| {
            if count == 0 {
                tr(none).to_string()
            } else {
                tr_args(some, &[("count", &count)])
            }
        };
        let off = |steps: &[serde_json::Value]| steps.is_empty() || ld.preview;
        [
            self.tool(
                "ld/h-undo",
                ButtonLook::Tool,
                Some("ui-undo"),
                None,
                off(&ld.undo),
                |s| step_ld_undo(s, false),
            )
            .help(steps(ld.undo.len(), "layouts.undoCtrlZ", "layouts.undoCtrlZSteps")),
            self.tool(
                "ld/h-redo",
                ButtonLook::Tool,
                Some("ui-redo"),
                None,
                off(&ld.redo),
                |s| step_ld_undo(s, true),
            )
            .help(steps(ld.redo.len(), "layouts.redoCtrlY", "layouts.redoCtrlYSteps")),
        ]
    }

    fn shown(&self) -> [El; 2] {
        let ld = &*self.s.layout_designer;
        let lit = |on: bool| if on { ButtonLook::Active } else { ButtonLook::Edged };
        [
            self.tool(
                "ld/snap",
                lit(ld.show_grid),
                Some("ui-grid"),
                Some(tr("layouts.grid")),
                false,
                |s| s.layout_designer.show_grid = !s.layout_designer.show_grid,
            )
            .help(tr(if ld.show_grid {
                "layouts.gridOnMovesSnapTo"
            } else {
                "layouts.gridOffG"
            })),
            self.tool(
                "ld/mode-prev",
                lit(ld.preview),
                Some("ui-eye"),
                Some(tr("common.preview")),
                false,
                toggle_preview,
            )
            .help(tr("layouts.previewTheControlsPlayThe")),
        ]
    }

    fn zoom(&self) -> [El; 5] {
        let percent = format!("{:.0}%", view(&self.s.layout_designer).zoom * 100.0);
        [
            self.tool("ld/z-", ButtonLook::Tool, Some("ui-zoom-out"), None, false, |s| {
                step_zoom(s, false);
            })
            .help(tr("layouts.zoomOut2")),
            row().w(36.0).justify_center().child(
                text(percent)
                    .key("ld/zoom")
                    .font(self.theme.ui_font(11.0, 500.0))
                    .color(self.theme.modal_text_secondary()),
            ),
            self.tool("ld/z+", ButtonLook::Tool, Some("ui-zoom-in"), None, false, |s| {
                step_zoom(s, true);
            })
            .help(tr("layouts.zoomIn2")),
            self.tool(
                "ld/fit",
                ButtonLook::Edged,
                None,
                Some(tr("layouts.fit")),
                false,
                fit_view,
            )
            .help(tr("layouts.showTheWholeLayoutF")),
            self.tool("ld/z1", ButtonLook::Edged, None, Some("1:1"), false, |s| {
                set_zoom(s, 1.0)
            })
            .help(tr("layouts.zoomTo1000")),
        ]
    }

    fn file(&self, action: &FileAction) -> El {
        let look = if action.key == "ld/del-lay" {
            ButtonLook::Danger
        } else {
            ButtonLook::Edged
        };
        self.tool(
            action.key,
            look,
            Some(action.icon),
            Some(tr(action.label)),
            is_off(self.s, action),
            action.press,
        )
        .help(tr(action.help))
    }

    fn more(&self) -> El {
        let items = FILE_ACTIONS
            .iter()
            .map(|a| DropdownItem {
                icon: Some(a.icon.to_string()),
                ..DropdownItem::new(tr(a.label), false).disabled(is_off(self.s, a))
            })
            .collect();
        icon_dropdown(
            "ld/more",
            self.s,
            self.theme,
            "ui-more",
            TOOL_H,
            TOOL_H,
            12.0,
            items,
            |s, i| {
                if let Some(action) = FILE_ACTIONS.get(i) {
                    (action.press)(s);
                }
            },
        )
        .label(tr("common.more3"))
        .help(tr("common.more3"))
    }

    fn save(&self) -> El {
        let saving = self.s.layout_designer.saving;
        let words = tr(if saving { "common.saving" } else { "common.save" });
        keep_label(|| {
            self.tool(
                "ld/save",
                ButtonLook::Primary,
                Some("ui-save"),
                Some(words),
                saving,
                save_layout,
            )
        })
        .help(tr("layouts.saveTheLayoutCtrlS"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_saved_layout_can_be_deleted() {
        let mut s = AppState::for_tests();
        let doc = json!({ "effectType": "fx", "layoutId": "mine", "name": "Mine" });
        open_draft(&mut s, doc, "", false);
        let delete = FILE_ACTIONS.last().unwrap();
        assert!(is_off(&s, delete));
        assert!(FILE_ACTIONS[..4].iter().all(|a| !is_off(&s, a)));
    }

    #[test]
    fn a_layout_being_saved_cannot_be_duplicated() {
        let mut s = AppState::for_tests();
        s.layout_designer.saving = true;
        let duplicate = FILE_ACTIONS.iter().find(|a| a.key == "ld/dup").unwrap();
        assert!(is_off(&s, duplicate));
    }
}
