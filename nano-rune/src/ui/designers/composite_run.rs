//! What the composite editor does (`compositeEditor.ts`). For the composite open in the chain each
//! change goes to the engine as it is made, so closing loses nothing; a chain saved as a new
//! composite is written only by Save.

use super::*;
use crate::app_state::{ConfirmAction, LayoutField, LayoutTextCommit, SaveFirst};
use crate::model::{EffectParamInfo, GraphNode, SignalGraph};
use crate::model_ext::CompositeDefinition;
use crate::protocol_ext::composite_of_preset;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long typing rests before the engine gets it.
const SEND_DELAY: Duration = Duration::from_millis(250);
const SEND_WAKE: rune::WakeKey = rune::WakeKey::new(4);

/// Opens the editor on the composite open in the chain, or, without an id, on the chain itself, to
/// save it as a new one.
pub fn open_composite_editor_for_active(s: &mut AppState, existing_id: &str) {
    let open_now = &s.client.ext.composite_edit;
    let live = !existing_id.is_empty() && open_now.active && open_now.composite_id == existing_id;
    let preset = s.client.active_preset.as_ref();
    let raw = preset.and_then(|p| p.raw.as_ref());
    let in_chain = raw.and_then(composite_of_preset);
    let stored = s
        .client
        .ext
        .composites
        .iter()
        .find(|c| !existing_id.is_empty() && c.id == existing_id)
        .cloned();
    // The open one has the edits made since it was stored.
    let known = if live || existing_id.is_empty() {
        in_chain.or(stored)
    } else {
        stored.or(in_chain)
    };
    let mut comp = known.unwrap_or_else(|| CompositeDefinition {
        name: tr_args("common.composite", &[("name", &s.client.preset_title())]),
        category: "channel".to_string(),
        description: preset.map(|p| p.description.clone()).unwrap_or_default(),
        author: raw.and_then(|r| r["author"].as_str()).unwrap_or_default().to_string(),
        tags: preset.map(|p| p.tags.clone()).unwrap_or_default(),
        ..Default::default()
    });
    comp.id = existing_id.to_string();
    let ce = &mut *s.composite_editor;
    ce.id = comp.id;
    ce.name = TextEdit::new(&comp.name);
    ce.category = comp.category;
    ce.desc = TextEdit::new(&comp.description);
    ce.author = TextEdit::new(&comp.author);
    ce.tags = TextEdit::new(comp.tags.join(", "));
    ce.params = comp.exposed_params;
    ce.resources = comp.exposed_resources;
    ce.cells.clear();
    ce.live = live;
    ce.changing = None;
    ce.open = true;
    s.composite_editor.synced = current(s);
}

/// The composite as the editor has it.
pub(super) fn current(s: &AppState) -> CompositeDefinition {
    let ce = &*s.composite_editor;
    let words = |t: &TextEdit| t.text.trim().to_string();
    CompositeDefinition {
        id: ce.id.clone(),
        name: words(&ce.name),
        category: ce.category.clone(),
        description: words(&ce.desc),
        author: words(&ce.author),
        tags: ce
            .tags
            .text
            .split(',')
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect(),
        exposed_params: ce.params.clone(),
        exposed_resources: ce.resources.clone(),
        ..Default::default()
    }
}

/// Sends the open composite's changes once typing rests, or at once when the editor is gone.
pub fn poll_composite_editor(s: &mut AppState, tx: &mut Tx) {
    if !s.composite_editor.live {
        return;
    }

    if !s.composite_editor.open {
        send_changes(s);
        s.composite_editor.live = false;
        return;
    }

    let now = current(s);
    let ce = &mut *s.composite_editor;

    if now == ce.synced {
        ce.changing = None;
        return;
    }

    let since = match &ce.changing {
        Some((seen, at)) if *seen == now => at.elapsed(),
        _ => {
            ce.changing = Some((now, Instant::now()));
            Duration::ZERO
        }
    };

    if since >= SEND_DELAY {
        send_changes(s);
    } else {
        tx.wake_after_key(SEND_WAKE, SEND_DELAY - since);
    }
}

fn send_changes(s: &mut AppState) {
    let now = current(s);
    s.composite_editor.changing = None;
    let open_now = &mut s.client.ext.composite_edit;

    if now == s.composite_editor.synced || !open_now.active || open_now.composite_id != now.id {
        return;
    }

    open_now.dirty = true;

    // The engine keeps the last name while the field is empty.
    if !now.name.is_empty() {
        open_now.name = now.name.clone();
    }

    s.client.active_preset_dirty = true;
    s.proto.update_active_composite_spec(&now);
    s.composite_editor.synced = now;
}

pub fn request_close_composite_editor(s: &mut AppState) {
    commit_cells(s);

    if s.composite_editor.live || current(s) == s.composite_editor.synced {
        s.composite_editor.open = false;
        // It was opened to save something first.
        s.stay_put();
        return;
    }

    let name = current(s).name;
    s.ask_to_save(
        tr_args("presets.saveTheChangesTo", &[("name", &name)]),
        SaveFirst::Composite,
        ConfirmAction::DiscardCompositeEditor,
    );
}

/// Save, in the question asked on closing.
pub fn save_open_composite(s: &mut AppState) {
    save(s, false);
}

pub(super) fn save(s: &mut AppState, as_new: bool) {
    commit_cells(s);
    let comp = current(s);

    if let Some(why) = problem(&comp) {
        s.client
            .set_toast(format!("{}: {why}", tr("library.cannotSaveComposite")));
        return;
    }

    s.proto.save_composite(as_new || comp.id.is_empty(), &comp);
    s.client.ext.composite_edit.dirty = false;
    s.client.active_preset_dirty = false;
    s.client
        .set_toast(tr_args("composites.compositeSaved", &[("name", &comp.name)]));
    s.composite_editor.live = false;
    s.composite_editor.open = false;
    // Whatever waited for it goes to the engine after it, in order.
    s.preset_was_saved();
}

/// Why the composite cannot be saved (`validateSpec`).
pub(super) fn problem(comp: &CompositeDefinition) -> Option<String> {
    let check = |ids: Vec<&str>, missing: &str, twice: &str| {
        let mut seen = std::collections::HashSet::new();
        ids.into_iter().find_map(|id| {
            let id = id.trim();

            if id.is_empty() {
                Some(tr(missing).to_string())
            } else {
                (!seen.insert(id)).then(|| tr_args(twice, &[("value", &id)]))
            }
        })
    };
    check(
        comp.exposed_params.iter().map(|p| p.param_id.as_str()).collect(),
        "composites.everyExposedParameterNeedsA",
        "composites.duplicateExposedParameterId",
    )
    .or_else(|| {
        check(
            comp.exposed_resources.iter().map(|r| r.resource_id.as_str()).collect(),
            "composites.everyExposedResourceNeedsA",
            "composites.duplicateExposedResourceId",
        )
    })
}

// ── What can be exposed ─────────────────────────────────────────────────────────

pub(super) fn graph(s: &AppState) -> Option<&SignalGraph> {
    s.client.active_preset.as_ref().map(|p| &p.graph)
}

pub(super) fn effect_nodes(s: &AppState) -> Vec<&GraphNode> {
    let passes = |n: &&GraphNode| {
        n.node_type != "input"
            && n.node_type != "output"
            && n.id != crate::model::INPUT_NODE_ID
            && n.id != crate::model::OUTPUT_NODE_ID
    };
    graph(s)
        .map(|g| g.nodes.iter().filter(passes).collect())
        .unwrap_or_default()
}

/// A node as the choices name it: "Amp (node id)".
pub(super) fn node_words(s: &AppState, node: &GraphNode) -> String {
    format!("{} ({})", s.client.node_display_name(node), node.id)
}

pub(super) fn node_params<'a>(s: &'a AppState, node_id: &str) -> &'a [EffectParamInfo] {
    graph(s)
        .and_then(|g| g.find_node(node_id))
        .and_then(|n| s.client.find_effect_type(&n.node_type))
        .map(|t| t.parameters.as_slice())
        .unwrap_or_default()
}

/// The kind of resource a node loads; empty for one that loads none, or a hosted plug-in.
pub(super) fn node_resource_type(s: &AppState, node: &GraphNode) -> String {
    let info = s.client.find_effect_type(&node.node_type);
    let kind = info
        .map(|t| t.resource_type.as_str())
        .filter(|t| !t.is_empty())
        .or_else(|| {
            info.and_then(|t| t.exposed_resources.first())
                .map(|r| r.resource_type.as_str())
        })
        .filter(|t| !t.is_empty())
        .or_else(|| node.resources.first().map(|r| r.resource_type.as_str()))
        .unwrap_or("");

    if kind == "plugin" {
        String::new()
    } else {
        kind.to_string()
    }
}

/// Points an exposed parameter at `key` of `node_id`, with that parameter's own range and name.
pub(super) fn retarget(s: &mut AppState, index: usize, node_id: &str, key: Option<&str>) {
    let params = node_params(s, node_id);

    let info = match key {
        Some(key) => params.iter().find(|p| p.key == key),
        None => params.first(),
    }

    .cloned();
    let Some(p) = s.composite_editor.params.get_mut(index) else {
        return;
    };
    p.node_id = node_id.to_string();
    p.node_param_key = info
        .as_ref()
        .map(|i| i.key.clone())
        .or(key.map(String::from))
        .unwrap_or_default();

    if let Some(i) = info {
        p.min_value = Some(i.min_value);
        p.max_value = Some(i.max_value);
        p.default_value = Some(i.default_value);
        p.unit = i.unit;
        p.display_name = i.name;
    }
}

/// An id of the form `<stem><n>` nothing has yet.
pub(super) fn free_id<'a>(stem: &str, used: impl Iterator<Item = &'a str> + Clone, count: usize) -> String {
    (count + 1..)
        .map(|n| format!("{stem}{n}"))
        .find(|id| !used.clone().any(|u| u == id))
        .unwrap_or_default()
}

pub(super) fn add_param(s: &mut AppState) {
    commit_cells(s);
    let node_id = effect_nodes(s).first().map(|n| n.id.clone()).unwrap_or_default();
    let list = &mut s.composite_editor.params;
    let param_id = free_id("param", list.iter().map(|p| p.param_id.as_str()), list.len());
    list.push(CompositeExposedParam {
        param_id,
        display_name: tr("common.parameter").to_string(),
        min_value: Some(0.0),
        max_value: Some(1.0),
        default_value: Some(0.0),
        curve: "linear".to_string(),
        ..Default::default()
    });
    let last = list.len() - 1;
    retarget(s, last, &node_id, None);
}

pub(super) fn add_resource(s: &mut AppState) {
    commit_cells(s);
    let first = effect_nodes(s)
        .into_iter()
        .map(|n| (n.id.clone(), node_resource_type(s, n)))
        .find(|n| !n.1.is_empty());
    let (node_id, kind) = first.unwrap_or_else(|| (String::new(), String::new()));
    let list = &mut s.composite_editor.resources;
    let resource_id = free_id("resource", list.iter().map(|r| r.resource_id.as_str()), list.len());

    let name = match kind.as_str() {
        "nam" => "common.ampModel",
        "ir" => "common.cabinetIr",
        _ => "common.resource",
    };

    list.push(CompositeExposedResource {
        resource_id,
        display_name: tr(name).to_string(),
        node_id,
        resource_type: if kind.is_empty() { "nam".to_string() } else { kind },
        allow_browse_file: true,
        ..Default::default()
    });
}

// ── Fields ──────────────────────────────────────────────────────────────────────

pub(super) fn commit_cell(s: &mut AppState, key: &str) {
    if let Some(cell) = s.composite_editor.cells.remove(key)
        && cell.edit.text != cell.was
    {
        (cell.commit)(s, &cell.edit.text);
    }
}

/// Every open field is taken before the rows move under them.
pub(super) fn commit_cells(s: &mut AppState) {
    let open: Vec<String> = s.composite_editor.cells.keys().cloned().collect();

    for key in open {
        commit_cell(s, &key);
    }
}

/// A field of a row, taken when it is left or Enter is pressed.
pub(super) fn cell(
    s: &AppState,
    theme: &Theme,
    key: String,
    (label, placeholder): (&str, &str),
    now: &str,
    w: f32,
    take: impl Fn(&mut AppState, &str) + 'static,
) -> El {
    let commit: LayoutTextCommit = Rc::new(take);
    let open = s
        .composite_editor
        .cells
        .get(&key)
        .filter(|c| c.edit.focused || c.edit.text != c.was);
    let shown = open.map_or_else(|| TextEdit::new(now), |c| c.edit.clone());
    let (id, on_blur, was) = (key.clone(), key.clone(), now.to_string());
    row()
        .w(w)
        .h(24.0)
        .px(6.0)
        .center_y()
        .radius(4.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .help(label)
        .child(
            text_input(&shown, theme.ui_font(10.5, 500.0))
                .key(key)
                .single_line()
                .label(label)
                .help(label)
                .placeholder(placeholder, theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(move |s: &mut AppState| {
                    let cells = &mut s.composite_editor.cells;

                    if cells.get(&id).is_some_and(|c| c.edit.text == c.was && c.was != was) {
                        cells.remove(&id);
                    }

                    &mut cells
                        .entry(id.clone())
                        .or_insert_with(|| LayoutField {
                            edit: TextEdit::new(was.clone()),
                            was: was.clone(),
                            commit: commit.clone(),
                        })
                        .edit
                })
                .on_submit(|_: &mut AppState, tx: &mut Tx| tx.blur())
                .on_focus_lost(move |s: &mut AppState, _| commit_cell(s, &on_blur)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol_ext::composite_spec_json;

    #[test]
    fn a_save_keeps_what_the_editor_does_not_show() {
        let preset = json!({
            "id": "c1", "name": "Mine", "description": "d", "author": "me", "tags": ["a"],
            "composite": {
                "effectCategory": "amp",
                "exposedParams": [{
                    "paramId": "gain", "displayName": "Gain", "nodeId": "n1", "nodeParamKey": "drive",
                    "minValue": 0.0, "maxValue": 2.0, "defaultValue": 1.0, "unit": "dB", "curve": "log"
                }],
                "exposedResources": [{
                    "resourceId": "m", "displayName": "Model", "nodeId": "n1", "resourceType": "nam",
                    "resourceIndex": 1, "allowBrowseFile": false, "parameterId": "gain", "parameterValue": 0.5
                }]
            }
        });
        let comp = composite_of_preset(&preset).unwrap();
        let sent = composite_spec_json(&comp);
        assert_eq!(sent["author"], "me");
        assert_eq!(sent["effectCategory"], "amp");
        assert_eq!(sent["exposedParams"], preset["composite"]["exposedParams"]);
        assert_eq!(sent["exposedResources"], preset["composite"]["exposedResources"]);
        assert!(composite_of_preset(&json!({ "id": "p" })).is_none());
    }

    #[test]
    fn ids_must_be_there_and_differ() {
        let param = |id: &str| CompositeExposedParam {
            param_id: id.to_string(),
            ..Default::default()
        };
        let mut comp = CompositeDefinition {
            exposed_params: vec![param("a"), param("b")],
            ..Default::default()
        };
        assert!(problem(&comp).is_none());
        comp.exposed_params[1].param_id = " a ".to_string();
        assert!(problem(&comp).is_some());
        comp.exposed_params[1].param_id = " ".to_string();
        assert!(problem(&comp).is_some());
        assert_eq!(free_id("param", ["param3"].into_iter(), 2), "param4");
    }
}
