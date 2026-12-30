//! What the blend editor does (`blendEditor.ts`): opening, saving, hearing changes as they are
//! made, and leaving. Opened from a node, every edit is saved shortly after it is made, so the
//! node plays it; leaving without Save puts the saved blend back.

use super::blend_edit_state::{
    BlendEditData, Library, ModelFacts, blend_json, clamp_trim, library_model, stored_value,
};
use super::*;
use crate::app_state::{ConfirmAction, ResourcePickerTab, SaveFirst};
use crate::model::{GraphNode, ResourcePickerState};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// The parameter a node plays a blend without any by.
pub(super) const SWEEP_PARAM: &str = "blend";
const AUDITION_DELAY: Duration = Duration::from_millis(400);
const EDIT_WAKE: rune::WakeKey = rune::WakeKey::new(3);

/// A table field: what it holds and what it held when typing began.
pub struct BlendCell {
    pub edit: TextEdit,
    pub was: String,
    pub at: BlendCellAt,
}

#[derive(Clone)]
pub enum BlendCellAt {
    Value(String, String), // (model id, parameter)
    Trim(String),
}

/// The Add Models dialog.
#[derive(Default)]
pub struct BlendModelPick {
    pub search: TextEdit,
    pub pack: String,
    pub picked: BTreeSet<String>,
}

pub struct BlendEdit {
    pub data: BlendEditData,
    /// The blend as the editor first had it, to tell whether there is something to lose.
    opened_as: Value,
    /// The stored blend, put back when the editor is left after it was heard live.
    pub original: Option<Value>,
    pub factory: bool,
    pub node_id: String,
    /// Whether changes are saved, and so heard, as they are made.
    pub live: bool,
    auditioned: bool,
    audition_at: Option<Instant>,
    pub try_values: BTreeMap<String, f64>,
    /// What the node's knobs were at before Try moved them, for leaving without Save.
    try_originals: BTreeMap<String, f64>,
    preset_id: String,
    pub cells: HashMap<String, BlendCell>,
    pub pick: Option<BlendModelPick>,
    loudness: Option<Receiver<BTreeMap<String, f64>>>,
}

impl BlendEdit {
    pub fn matching(&self) -> bool {
        self.loudness.is_some()
    }
}

pub(super) fn new_blend_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    // Two made in the same millisecond, as a split does, still differ.
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_millis() as u64);
    let id = now.max(LAST.load(Ordering::Relaxed) + 1);
    LAST.store(id, Ordering::Relaxed);
    format!("blend-{id}")
}

/// Opens the blend editor on a saved blend, or on a new one that only Save stores.
pub fn open_blend_editor(s: &mut AppState, draft: BlendDefinition) {
    open_blend_editor_for_node(s, draft, "");
}

/// The same from the node that plays the blend: its changes are heard as they are made.
pub fn open_blend_editor_for_node(s: &mut AppState, draft: BlendDefinition, node_id: &str) {
    s.blend_editor.name = TextEdit::new(&draft.name);
    s.blend_editor.draft = draft;
    s.blend_editor.node_id = node_id.to_string();
    s.blend_editor.edit = None;
    s.blend_editor.open = true;
    begin(s);
}

fn begin(s: &mut AppState) {
    let draft = &s.blend_editor.draft;
    let stored = s
        .client
        .ext
        .blend_docs
        .iter()
        .find(|b| !draft.id.is_empty() && b.get("id").and_then(Value::as_str) == Some(draft.id.as_str()))
        .cloned();
    let saved = s
        .client
        .ext
        .blends
        .iter()
        .find(|b| !b.id.is_empty() && b.id == draft.id);
    let factory = saved.is_some_and(|b| b.factory);
    let original = stored.or_else(|| saved.map(blend_json));
    let mut doc = original.clone().unwrap_or_else(|| {
        let mut doc = blend_json(draft);

        // One made from a list of models: the editor places them, as Add Models does.
        if !draft.models.is_empty() {
            doc["modelMappings"] = json!([]);
            doc["parameters"] = json!([]);
        }

        doc
    });

    if doc["id"].as_str().unwrap_or("").is_empty() {
        doc["id"] = json!(new_blend_id());
    }

    let client = &s.client;
    let library = |id: &str| library_model(client, id);
    let data = BlendEditData::from_json(&doc, &library);
    let opened_as = data.to_json(&library);
    let node_id = std::mem::take(&mut s.blend_editor.node_id);
    s.blend_editor.name = TextEdit::new(&data.name);
    s.client.ext.blend_picks = Some(Vec::new());
    s.blend_editor.edit = Some(Box::new(BlendEdit {
        data,
        opened_as,
        // A factory blend saved is a copy of the user's own, so it is heard only on Save.
        live: !node_id.is_empty() && original.is_some() && !factory,
        original,
        factory,
        node_id,
        auditioned: false,
        audition_at: None,
        try_values: BTreeMap::new(),
        try_originals: BTreeMap::new(),
        preset_id: s.client.active_preset_id.clone(),
        cells: HashMap::new(),
        pick: None,
        loudness: None,
    }));
}

/// Runs the editor's timers, and its opening and closing by those who only set `open`.
pub fn poll_blend_editor(s: &mut AppState, tx: &mut Tx) {
    if !s.blend_editor.open {
        if s.blend_editor.edit.is_some() {
            finish_closing(s);
        }

        return;
    }

    if s.blend_editor.edit.is_none() {
        begin(s);
    }

    take_picks(s);
    let Some(e) = s.blend_editor.edit.as_mut() else {
        return;
    };

    if let Some(due) = e.audition_at {
        let now = Instant::now();

        if now >= due {
            audition(s);
        } else {
            tx.wake_after_key(EDIT_WAKE, due - now);
        }
    } else if let Some(answer) = &e.loudness {
        match answer.try_recv() {
            Ok(levels) => {
                e.loudness = None;
                apply_levels(s, &levels);
            }
            Err(TryRecvError::Empty) => tx.wake_after_key(EDIT_WAKE, Duration::from_millis(50)),
            Err(TryRecvError::Disconnected) => e.loudness = None,
        }
    }
}

fn finish_closing(s: &mut AppState) {
    s.client.ext.blend_picks = None;

    let Some(e) = s.blend_editor.edit.take() else {
        return;
    };

    if e.auditioned
        && let Some(original) = &e.original
    {
        s.proto.save_blend_json(original);
    }

    // A preset loaded meanwhile may have a node with this id, which Try never moved.
    if e.preset_id == s.client.active_preset_id {
        for (param, value) in &e.try_originals {
            set_node_knob(s, &e.node_id, param, *value);
        }
    }
}

fn close(s: &mut AppState) {
    s.blend_editor.open = false;
    finish_closing(s);
}

/// The blend was deleted: nothing of it is to be put back.
pub fn blend_deleted(s: &mut AppState, id: &str) {
    if let Some(e) = s.blend_editor.edit.as_mut().filter(|e| e.data.id == id) {
        e.auditioned = false;
        close(s);
    }
}

/// Changes the blend, with what the library knows of its models at hand.
pub(super) fn change_blend<T>(s: &mut AppState, change: impl FnOnce(&mut BlendEditData, Library) -> T) -> Option<T> {
    commit_cells(s);
    edit_as_is(s, change)
}

fn edit_as_is<T>(s: &mut AppState, change: impl FnOnce(&mut BlendEditData, Library) -> T) -> Option<T> {
    let e = s.blend_editor.edit.as_mut()?;
    let client = &s.client;
    let out = change(&mut e.data, &|id: &str| library_model(client, id));

    if e.live {
        e.audition_at = Some(Instant::now() + AUDITION_DELAY);
    }

    Some(out)
}

pub(super) fn commit_cell(s: &mut AppState, key: &str) {
    let Some(cell) = s.blend_editor.edit.as_mut().and_then(|e| e.cells.remove(key)) else {
        return;
    };

    if cell.edit.text == cell.was {
        return;
    }

    let typed = crate::ui::widgets::parse_typed_number(cell.edit.text.trim());
    let empty = cell.edit.text.trim().is_empty();

    // Something that is no number leaves the value as it was.
    if typed.is_none() && !empty {
        return;
    }

    edit_as_is(s, |b, _| match &cell.at {
        BlendCellAt::Value(id, param) => {
            if let Some(row) = b.rows.iter_mut().find(|r| r.id == *id) {
                match typed {
                    Some(v) => row.values.insert(param.clone(), stored_value(param, v)),
                    None => row.values.remove(param),
                };
            }
        }
        BlendCellAt::Trim(id) => {
            if let Some(row) = b.rows.iter_mut().find(|r| r.id == *id) {
                row.trim_db = clamp_trim(typed.unwrap_or(0.0));
            }
        }
    });
}

fn commit_cells(s: &mut AppState) {
    let open: Vec<String> = s
        .blend_editor
        .edit
        .iter()
        .flat_map(|e| e.cells.keys().cloned())
        .collect();

    for key in open {
        commit_cell(s, &key);
    }
}

/// The blend as it would be saved now.
pub(super) fn current(s: &mut AppState) -> Option<Value> {
    commit_cells(s);
    let e = s.blend_editor.edit.as_mut()?;
    e.data.name = s.blend_editor.name.text.clone();
    let client = &s.client;
    Some(e.data.to_json(&|id: &str| library_model(client, id)))
}

fn audition(s: &mut AppState) {
    let Some(e) = s.blend_editor.edit.as_mut() else {
        return;
    };
    e.audition_at = None;

    if e.data.rows.is_empty() {
        return;
    }

    e.auditioned = true;
    let was = e
        .original
        .as_ref()
        .and_then(|o| o["name"].as_str())
        .unwrap_or("")
        .to_string();
    e.data.name = s.blend_editor.name.text.clone();
    let client = &s.client;
    let mut blend = e.data.to_json(&|id: &str| library_model(client, id));

    if blend["name"].as_str().unwrap_or("").is_empty() {
        blend["name"] = json!(if was.is_empty() {
            tr("common.blend")
        } else {
            was.as_str()
        });
    }

    s.proto.save_blend_json(&blend);
}

/// Cancel, the close button, Escape and the backdrop: asks first when there are edits to lose.
pub fn request_close_blend_editor(s: &mut AppState) {
    if let Some(e) = s.blend_editor.edit.as_mut()
        && e.pick.take().is_some()
    {
        return;
    }

    let now = current(s);

    if now.is_some() && now.as_ref() != s.blend_editor.edit.as_ref().map(|e| &e.opened_as) {
        let typed = s.blend_editor.name.text.trim();
        let name = if typed.is_empty() {
            tr("blends.thisBlend")
        } else {
            typed
        };
        s.ask_to_save(
            tr_args("presets.saveTheChangesTo", &[("name", &name)]),
            SaveFirst::Blend,
            ConfirmAction::DiscardBlendEditor,
        );
    } else {
        close(s);
    }
}

pub fn save(s: &mut AppState) {
    let Some(blend) = current(s) else {
        return;
    };
    let name = blend["name"].as_str().unwrap_or("").to_string();
    let id = blend["id"].as_str().unwrap_or("");

    if name.is_empty() {
        s.client
            .set_toast(two_lines("blends.nameTheBlend", tr("blends.aBlendNeedsAName")));
        return;
    }

    let taken = |b: &BlendDefinition| b.id != id && b.name.trim().to_lowercase() == name.to_lowercase();

    if s.client.ext.blends.iter().any(taken) {
        let why = tr_args("blends.aBlendNamedAlreadyExists", &[("trimmedName", &name)]);
        s.client.set_toast(two_lines("blends.blendNameAlreadyExists", &why));
        return;
    }

    if blend["modelMappings"].as_array().is_none_or(Vec::is_empty) {
        s.client
            .set_toast(two_lines("blends.addModels3", tr("blends.aBlendNeedsModelsTo")));
        return;
    }

    s.proto.save_blend_json(&blend);

    if let Some(e) = s.blend_editor.edit.as_mut() {
        e.auditioned = false;
        e.try_originals.clear();
    }

    close(s);
    s.client.set_toast(tr_args("app.savedNamBlend", &[("name", &name)]));
}

fn two_lines(title: &str, detail: &str) -> String {
    format!("{}: {detail}", tr(title))
}

pub(super) fn delete(s: &mut AppState) {
    let Some(original) = s.blend_editor.edit.as_ref().and_then(|e| e.original.clone()) else {
        return;
    };
    let id = original["id"].as_str().unwrap_or("").to_string();
    let name = original["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or(&id)
        .to_string();
    let plays = |g: &crate::model::SignalGraph| g.nodes.iter().any(|n| crate::layouts::node_blend_id(n) == id);
    let in_chain = s
        .client
        .active_preset
        .as_ref()
        .is_some_and(|p| plays(&p.graph) || p.scenes.iter().any(|sc| plays(&sc.graph)));

    // The engine checks the saved presets, and says which one uses it.
    if in_chain {
        let why = tr_args(
            "blends.blendIsUsedBy",
            &[("joined", &tr("blends.theCurrentSignalChain"))],
        );
        s.client.set_toast(two_lines("common.deleteBlocked", &why));
        return;
    }

    s.ask_confirm(
        tr("common.deleteBlend"),
        tr_args("blends.deleteBlendThisCannotBe", &[("original", &name)]),
        tr("common.delete"),
        ConfirmAction::DeleteBlend(id),
    );
}

// ── Models ──────────────────────────────────────────────────────────────────────

pub(super) fn add_to_blend(s: &mut AppState, ids: &[String]) {
    let added = change_blend(s, |b, library| b.add_models(ids, library)).unwrap_or(0);

    if added > 0 {
        s.client.set_toast(tr_args("blends.addedModels", &[("count", &added)]));
    }
}

/// Opens the model browser over the editor, on TONE3000. What is chosen there comes back through
/// `blend_picks`.
pub(super) fn pick_from_tone3000(s: &mut AppState) {
    s.resource_picker_tab = ResourcePickerTab::Tone3000;
    s.resource_picker_for_cab_match = false;
    s.resource_picker = Some(ResourcePickerState {
        node_id: crate::model_ext::BLEND_PICK_NODE.to_string(),
        resource_type: "nam".to_string(),
        resource_index: 0,
        search: String::new(),
        category: String::new(),
        original_resource_id: String::new(),
        original_file_path: String::new(),
        original_source: Value::Null,
    });
}

/// Adds what the model browser chose, once the library has it.
fn take_picks(s: &mut AppState) {
    let Some(picks) = s.client.ext.blend_picks.as_mut().filter(|p| !p.is_empty()) else {
        return;
    };
    let picks = std::mem::take(picks);
    let (ready, waiting): (Vec<String>, Vec<String>) = picks
        .into_iter()
        .partition(|id| s.client.find_library_resource("nam", id).is_some());
    s.client.ext.blend_picks = Some(waiting);

    if !ready.is_empty() {
        add_to_blend(s, &ready);
    }
}

// ── Level matching ──────────────────────────────────────────────────────────────

/// The loudness a model's own file states (`readNamLoudness`).
fn file_loudness(path: &str) -> Option<f64> {
    #[derive(serde::Deserialize)]
    struct Meta {
        loudness: Option<Value>,
    }
    #[derive(serde::Deserialize)]
    struct Model {
        metadata: Option<Meta>,
    }
    let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let model: Model = serde_json::from_reader(file).ok()?;
    model.metadata?.loudness?.as_f64()
}

pub(super) fn match_levels(s: &mut AppState) {
    let Some(e) = s.blend_editor.edit.as_mut() else {
        return;
    };
    let files: Vec<(String, String)> = e
        .data
        .rows
        .iter()
        .filter_map(|r| {
            let path = &s.client.find_library_resource("nam", &r.id)?.file_path;
            Some((r.id.clone(), path.clone()))
        })
        .collect();
    let (send, answer) = channel();
    e.loudness = Some(answer);
    std::thread::spawn(move || {
        let known = files
            .into_iter()
            .filter_map(|(id, path)| Some((id, file_loudness(&path)?)))
            .collect();
        let _ = send.send(known);
    });
}

fn apply_levels(s: &mut AppState, known: &BTreeMap<String, f64>) {
    let Some((matched, unknown)) = change_blend(s, |b, _| {
        let unknown = b.rows.iter().filter(|r| !known.contains_key(&r.id)).count();
        (b.match_levels(known), unknown)
    }) else {
        return;
    };
    s.client.set_toast(if matched == 0 {
        two_lines("blends.levelsNotMatched", tr("blends.fewerThanTwoOfThese"))
    } else {
        let done = tr_args("blends.matchedModelLevels", &[("matched", &matched)]);

        if unknown == 0 {
            done
        } else {
            format!(
                "{done}. {}",
                tr_args("blends.modelsHaveNoLoudnessIn", &[("count", &unknown)])
            )
        }
    });
}

// ── Voicings ────────────────────────────────────────────────────────────────────

pub(super) fn ask_split(s: &mut AppState) {
    commit_cells(s);
    let Some(e) = s.blend_editor.edit.as_ref() else {
        return;
    };
    let voicings = e.data.voicings(&|id: &str| library_model(&s.client, id));

    if voicings.len() < 2 {
        return;
    }

    let name = match s.blend_editor.name.text.trim() {
        "" => tr("common.blend").to_string(),
        name => name.to_string(),
    };

    let labels = voicings.iter().map(|v| v.0.as_str()).collect::<Vec<_>>().join(", ");
    s.ask_confirm(
        tr("blends.splitByVoicing"),
        tr_args(
            "blends.splitIntoBlendsOneFor",
            &[("name", &name), ("count", &voicings.len()), ("label", &labels)],
        ),
        tr("common.split"),
        ConfirmAction::SplitBlendVoicings,
    );
}

/// Saves one blend for each voicing; the editor stays on the first, which keeps this blend's id.
pub fn split_blend_voicings(s: &mut AppState) {
    if current(s).is_none() {
        return;
    }

    let Some(e) = s.blend_editor.edit.as_mut() else {
        return;
    };
    let client = &s.client;
    let library = |id: &str| library_model(client, id);
    let parts: Vec<Value> = e
        .data
        .split_by_voicing(&library, new_blend_id)
        .iter()
        .map(|b| b.to_json(&library))
        .collect();

    if parts.len() < 2 {
        return;
    }

    for part in &parts {
        s.proto.save_blend_json(part);
    }

    let first = &parts[0];
    e.data = BlendEditData::from_json(first, &library);
    e.opened_as = e.data.to_json(&library);
    e.original = Some(first.clone());
    e.factory = false;
    e.auditioned = false;
    e.audition_at = None;
    s.blend_editor.name = TextEdit::new(&e.data.name);
    s.client
        .set_toast(tr_args("blends.savedBlends", &[("count", &parts.len())]));
}

// ── Try ─────────────────────────────────────────────────────────────────────────

pub(super) fn active_node<'a>(s: &'a AppState, e: &BlendEdit) -> Option<&'a GraphNode> {
    s.client.active_preset.as_ref()?.graph.find_node(&e.node_id)
}

pub(super) fn try_params(b: &BlendEditData) -> Vec<String> {
    let captured = b.captured_params();

    if captured.is_empty() {
        vec![SWEEP_PARAM.to_string()]
    } else {
        captured
    }
}

/// Where a Try knob is: as it was turned, else the node's own value, else the middle.
pub(super) fn try_value(s: &AppState, e: &BlendEdit, param: &str) -> f64 {
    let node = || active_node(s, e)?.params.get(param).copied();
    e.try_values.get(param).copied().or_else(node).unwrap_or_else(|| {
        if param == SWEEP_PARAM {
            0.0
        } else {
            e.data.median(param)
        }
    })
}

/// Turns a Try knob. Opened from a node it is that node's knob, so the blend is heard.
pub(super) fn set_try(s: &mut AppState, param: &str, value: f64) {
    let Some(e) = s.blend_editor.edit.as_ref() else {
        return;
    };
    let was = try_value(s, e, param);
    let Some(e) = s.blend_editor.edit.as_mut() else {
        return;
    };
    e.try_originals.entry(param.to_string()).or_insert(was);
    e.try_values.insert(param.to_string(), value);
    let node_id = e.node_id.clone();

    // Another preset may have a node with this id.
    if e.preset_id == s.client.active_preset_id {
        set_node_knob(s, &node_id, param, value);
    }
}

fn set_node_knob(s: &mut AppState, node_id: &str, param: &str, value: f64) {
    let here = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id));

    if here.is_some_and(|n| n.params.get(param) != Some(&value)) {
        s.proto.set_node_param(&mut s.client, node_id, param, value);
    }
}

/// The models heard at the Try knobs, by the engine's own rule.
pub(super) fn playing_line(s: &AppState, e: &BlendEdit, name: impl Fn(&str) -> String) -> String {
    if e.data.rows.is_empty() {
        return String::new();
    }

    let mut node = GraphNode {
        config: active_node(s, e).map(|n| n.config.clone()).unwrap_or_default(),
        ..Default::default()
    };

    for p in try_params(&e.data) {
        node.params.insert(p.clone(), try_value(s, e, &p));
    }

    let blend = BlendDefinition {
        mode: if e.data.snap { "snap" } else { "interpolate" }.to_string(),
        model_mappings: e.data.mappings(name),
        ..Default::default()
    };
    crate::blend_mix::blend_mix_readout(&blend, &blend.model_mappings, &node)
}

/// What the library knows of each model in the blend, looked up once for a frame.
pub(super) fn row_facts(s: &AppState, b: &BlendEditData) -> HashMap<String, ModelFacts> {
    b.rows
        .iter()
        .filter_map(|r| Some((r.id.clone(), library_model(&s.client, &r.id)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tried(values: &[(&str, f64)]) -> AppState {
        let mut s = AppState::for_ui_tests();
        s.client.active_preset.as_mut().unwrap().graph.nodes.push(GraphNode {
            id: "blend-node".into(),
            params: values.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            ..Default::default()
        });
        open_blend_editor_for_node(&mut s, BlendDefinition::default(), "blend-node");
        set_try(&mut s, "gain", 0.6);
        set_try(&mut s, "gain", 0.9);
        assert_eq!(knob(&s), Some(0.9));
        s
    }

    fn knob(s: &AppState) -> Option<f64> {
        let graph = &s.client.active_preset.as_ref()?.graph;
        graph.find_node("blend-node")?.params.get("gain").copied()
    }

    #[test]
    fn leaving_without_save_puts_the_tried_knobs_back() {
        let mut s = tried(&[("gain", 0.2)]);
        request_close_blend_editor(&mut s);
        assert!(!s.blend_editor.open);
        assert_eq!(knob(&s), Some(0.2));
    }

    #[test]
    fn a_preset_loaded_meanwhile_is_left_alone() {
        let mut s = tried(&[("gain", 0.2)]);
        s.client.active_preset_id = "another".into();
        request_close_blend_editor(&mut s);
        assert_eq!(knob(&s), Some(0.9));
    }

    #[test]
    fn save_keeps_the_tried_knobs() {
        let mut s = tried(&[("gain", 0.2)]);
        s.blend_editor.name = TextEdit::new("Mine");
        add_to_blend(&mut s, &["model-a".to_string()]);
        save(&mut s);
        assert!(!s.blend_editor.open);
        assert_eq!(knob(&s), Some(0.9));
    }
}
