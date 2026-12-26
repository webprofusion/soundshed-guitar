//! The blend editor's data, apart from the page that shows it (`blendEditor/editState.ts`).
//!
//! A blend places each model at values of one or more parameters, which the node turns into knobs,
//! or, on the Sweep axis, at its place in the list. The engine tells the two apart by the
//! parameters alone, so a sweep is saved without any. Values are kept as stored (0..1).

use crate::i18n::{tr, tr_args, tr_text};
use crate::model::ClientState;
use crate::model_ext::{BlendDefinition, BlendModelMapping};
use crate::ui_shared::{BLEND_PARAM_SPECS, BlendParamSpec};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const TRIM_RANGE: (f64, f64) = (-24.0, 24.0);
/// Positions this close count as the same: the knobs cannot tell such models apart.
const SAME_POSITION: f64 = 1e-4;
const CATEGORIES: [&str; 5] = ["pedal", "preamp", "amp", "full-rig", "cab"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlendRow {
    pub id: String,
    /// Captured values by parameter. Kept through a switch to Sweep and back.
    pub values: BTreeMap<String, f64>,
    pub trim_db: f64,
    /// The mapping as it was stored, for what the editor does not show.
    raw: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlendEditData {
    pub id: String,
    pub name: String,
    pub category: String,
    pub snap: bool,
    pub sweep: bool,
    pub params: Vec<String>,
    pub rows: Vec<BlendRow>,
    /// The definition as it was stored, for what the editor does not show.
    raw: Map<String, Value>,
}

/// What the library knows of a model.
#[derive(Clone, Debug, Default)]
pub struct ModelFacts {
    pub name: String,
    pub gear: String,
    /// "A1", "A2" or nothing.
    pub arch: &'static str,
    /// Its TONE3000 tone, as (id, title).
    pub tone: Option<(String, String)>,
}

pub type Library<'a> = &'a dyn Fn(&str) -> Option<ModelFacts>;

pub fn library_model(client: &ClientState, id: &str) -> Option<ModelFacts> {
    let r = client.find_library_resource("nam", id)?;
    let gear = if r.gear.is_empty() { &r.category } else { &r.gear };
    let tone = r.pack_key.strip_prefix("tone:").map(|id| {
        let title = if r.pack_title.is_empty() {
            id
        } else {
            r.pack_title.as_str()
        };
        (id.to_string(), title.to_string())
    });
    Some(ModelFacts {
        name: r.name.trim().to_string(),
        gear: gear.to_lowercase(),
        arch: super::blend_add_models::arch(&r.architecture_version),
        tone,
    })
}

pub fn param_spec(id: &str) -> Option<&'static BlendParamSpec> {
    BLEND_PARAM_SPECS.iter().find(|s| s.id == id)
}

pub fn param_label(id: &str) -> &str {
    param_spec(id).map_or(id, |s| tr_text(s.label))
}

/// A stored value on its parameter's own scale, and back.
pub fn shown_value(id: &str, stored: f64) -> f64 {
    let (min, max) = param_spec(id).map_or((0.0, 1.0), |s| (s.min, s.max));
    min + stored * (max - min)
}

pub fn stored_value(id: &str, shown: f64) -> f64 {
    let (min, max) = param_spec(id).map_or((0.0, 1.0), |s| (s.min, s.max));
    ((shown - min) / (max - min)).clamp(0.0, 1.0)
}

/// To one decimal, without a zero after the point.
pub fn short_number(v: f64) -> String {
    let v = (v * 10.0).round() / 10.0;
    format!("{}", if v == 0.0 { 0.0 } else { v })
}

pub fn clamp_trim(db: f64) -> f64 {
    if db.is_finite() {
        db.clamp(TRIM_RANGE.0, TRIM_RANGE.1)
    } else {
        0.0
    }
}

/// A blend from code, as the JSON a library keeps.
pub fn blend_json(b: &BlendDefinition) -> Value {
    let mappings: Vec<Value> = b
        .model_mappings
        .iter()
        .map(|m| {
            let mut out = json!({ "id": m.resource_id, "levelTrimDb": m.level_trim_db });

            if !m.parameters.is_empty() {
                out["parameters"] = json!(m.parameters);
            } else if !m.parameter_id.is_empty() {
                out["parameterId"] = json!(m.parameter_id);
                out["parameterValue"] = json!(m.parameter_value);
            }

            out
        })
        .collect();
    json!({
        "id": b.id,
        "name": b.name,
        "category": b.category,
        "blendMode": b.mode,
        "parameters": b.parameters,
        "models": b.models,
        "modelMappings": mappings,
    })
}

fn words<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

impl BlendEditData {
    /// A stored blend to edit. Its models without mappings are placed as Add Models places them.
    pub fn from_json(blend: &Value, library: Library) -> Self {
        let list = |key: &str| blend.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
        let rows: Vec<BlendRow> = list("modelMappings")
            .iter()
            .filter_map(|m| {
                let id = words(m, "id");
                let mut values = BTreeMap::new();

                if let Some(params) = m.get("parameters").and_then(Value::as_object) {
                    values.extend(params.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))));
                }

                if values.is_empty()
                    && !words(m, "parameterId").is_empty()
                    && let Some(v) = m.get("parameterValue").and_then(Value::as_f64)
                {
                    values.insert(words(m, "parameterId").to_string(), v);
                }

                (!id.is_empty()).then(|| BlendRow {
                    id: id.to_string(),
                    values,
                    trim_db: clamp_trim(m.get("levelTrimDb").and_then(Value::as_f64).unwrap_or(0.0)),
                    raw: m.as_object().cloned().unwrap_or_default(),
                })
            })
            .collect();
        // The definition's parameters first, then any a model is captured at. One no model has a
        // value for goes, as the node shows no knob for it.
        let mut params: Vec<String> = Vec::new();
        let named = list("parameters");
        let named = named.iter().filter_map(Value::as_str);

        for id in named.chain(rows.iter().flat_map(|r| r.values.keys().map(String::as_str))) {
            if !params.iter().any(|p| p == id) && rows.iter().any(|r| r.values.contains_key(id)) {
                params.push(id.to_string());
            }
        }

        let mut out = Self {
            id: words(blend, "id").to_string(),
            name: words(blend, "name").to_string(),
            category: words(blend, "category").to_string(),
            snap: words(blend, "blendMode") == "snap",
            sweep: params.is_empty(),
            params,
            rows,
            raw: blend.as_object().cloned().unwrap_or_default(),
        };

        if out.rows.is_empty() {
            let ids: Vec<String> = list("models")
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            out.add_models(&ids, library);
        }

        // Knob order. The engine sorts the models the same way, so this changes nothing heard.
        out.sort();
        out
    }

    /// The blend as it is stored: what is edited here, over whatever else the stored one held.
    pub fn to_json(&self, library: Library) -> Value {
        let params: &[String] = if self.sweep { &[] } else { &self.params };
        let mappings: Vec<Value> = self
            .rows
            .iter()
            .map(|row| {
                let mut m = row.raw.clone();

                for key in ["parameterId", "parameterValue", "parameters", "levelTrimDb"] {
                    m.remove(key);
                }

                m.insert("id".into(), json!(row.id));
                let values: Map<String, Value> = params
                    .iter()
                    .filter_map(|p| Some((p.clone(), json!(row.values.get(p)?))))
                    .collect();

                // The engine places a model on the sweep by its first parameter's value.
                if let Some(first) = params.first()
                    && let Some(v) = values.get(first)
                {
                    m.insert("parameterId".into(), json!(first));
                    m.insert("parameterValue".into(), v.clone());
                }

                if !values.is_empty() {
                    m.insert("parameters".into(), Value::Object(values));
                }

                if self::clamp_trim(row.trim_db) != 0.0 {
                    m.insert("levelTrimDb".into(), json!(clamp_trim(row.trim_db)));
                }

                Value::Object(m)
            })
            .collect();
        let mut out = self.raw.clone();

        out.remove("factory");

        let ids: Vec<&str> = self.rows.iter().map(|r| r.id.as_str()).collect();
        let was = self.raw.get("modelMappings").and_then(Value::as_array);
        let same_models =
            was.is_some_and(|was| was.len() == ids.len() && was.iter().all(|m| ids.contains(&words(m, "id"))));

        match self.shared_tone(library) {
            Some((id, title)) => {
                out.insert("toneGroupId".into(), json!(id));
                out.insert("toneGroupTitle".into(), json!(title));
            }
            // A pack the library no longer names is still these models' own.
            None if same_models => {}
            None => {
                out.remove("toneGroupId");
                out.remove("toneGroupTitle");
            }
        }

        out.insert("id".into(), json!(self.id));
        out.insert("name".into(), json!(self.name.trim()));
        out.insert("category".into(), json!(self.inferred_category(library)));
        out.insert("parameters".into(), json!(params));
        out.insert("models".into(), json!(ids));
        out.insert("modelMappings".into(), json!(mappings));
        out.insert(
            "blendMode".into(),
            json!(if self.snap { "snap" } else { "interpolate" }),
        );
        Value::Object(out)
    }

    /// The rows as the engine's rule for what plays takes them.
    pub fn mappings(&self, name: impl Fn(&str) -> String) -> Vec<BlendModelMapping> {
        let count = self.rows.len();
        self.rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let parameters: BTreeMap<String, f64> = if self.sweep {
                    BTreeMap::new()
                } else {
                    let own = |p: &String| Some((p.clone(), *row.values.get(p)?));
                    self.params.iter().filter_map(own).collect()
                };
                let first = self.params.first().filter(|_| !self.sweep).cloned().unwrap_or_default();
                BlendModelMapping {
                    resource_id: row.id.clone(),
                    name: name(&row.id),
                    parameter_value: crate::blend_mix::sweep_position(None, &first, &parameters, i, count),
                    parameter_id: first,
                    parameters,
                    level_trim_db: row.trim_db,
                }
            })
            .collect()
    }

    fn model_name(&self, id: &str, library: Library) -> String {
        library(id)
            .map(|m| m.name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| id.to_string())
    }

    /// The models' gear by majority; the blend's own category when they do not say.
    pub fn inferred_category(&self, library: Library) -> String {
        let mut counts: Vec<(&str, usize)> = Vec::new();

        for row in &self.rows {
            let gear = library(&row.id).map(|m| m.gear).unwrap_or_default();
            let gear = if gear == "outboard" { "preamp" } else { gear.as_str() };

            if let Some(category) = CATEGORIES.iter().find(|c| **c == gear) {
                match counts.iter_mut().find(|c| c.0 == *category) {
                    Some(c) => c.1 += 1,
                    None => counts.push((category, 1)),
                }
            }
        }

        // The first to reach the highest count, as the WebView has it.
        let mut best: Option<(&str, usize)> = None;

        for c in counts {
            if best.is_none_or(|b| c.1 > b.1) {
                best = Some(c);
            }
        }

        match best {
            Some((category, _)) => category.to_string(),
            None if CATEGORIES.contains(&self.category.as_str()) => self.category.clone(),
            None => "amp".to_string(),
        }
    }

    /// The tone every model comes from, if it is one.
    fn shared_tone(&self, library: Library) -> Option<(String, String)> {
        let mut tones = self.rows.iter().map(|r| library(&r.id).and_then(|m| m.tone));
        let first = tones.next()??;
        tones.all(|t| t.is_some_and(|t| t.0 == first.0)).then_some(first)
    }

    /// The parameters the models' names give different values for, in the usual knob order.
    pub fn params_in_names(&self, library: Library) -> Vec<String> {
        // "T" is Tone on a pedal and Treble on anything else.
        let skip = if self.inferred_category(library) == "pedal" {
            "treble"
        } else {
            "tone"
        };
        BLEND_PARAM_SPECS
            .iter()
            .map(|s| s.id)
            .filter(|id| *id != skip && !id.starts_with("custom_"))
            .filter(|id| {
                let mut values = self
                    .rows
                    .iter()
                    .filter_map(|r| value_in_name(&self.model_name(&r.id, library), id));
                values.next().is_some_and(|first| values.any(|v| v != first))
            })
            .map(String::from)
            .collect()
    }

    /// Fills the empty cells whose models' names give a value.
    pub fn fill_from_names(&mut self, library: Library) {
        for i in 0..self.rows.len() {
            let name = self.model_name(&self.rows[i].id, library);

            for p in &self.params {
                if !self.rows[i].values.contains_key(p)
                    && let Some(v) = value_in_name(&name, p)
                {
                    self.rows[i].values.insert(p.clone(), v);
                }
            }
        }
    }

    /// Knob order: by the first parameter, then the next. A row without a value goes last.
    pub fn sort(&mut self) {
        if self.sweep {
            return;
        }

        let params = self.params.clone();
        self.rows.sort_by(|a, b| {
            use std::cmp::Ordering;

            for p in &params {
                let order = match (a.values.get(p), b.values.get(p)) {
                    (Some(x), Some(y)) if (x - y).abs() > SAME_POSITION => x.total_cmp(y),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    _ => Ordering::Equal,
                };

                if order != Ordering::Equal {
                    return order;
                }
            }

            Ordering::Equal
        });
    }

    /// Adds models that are not in the blend yet, and says how many. The first ones into an empty
    /// blend also choose its parameters.
    pub fn add_models(&mut self, ids: &[String], library: Library) -> usize {
        let before = self.rows.len();

        for id in ids {
            if !id.is_empty() && !self.rows.iter().any(|r| r.id == *id) {
                self.rows.push(BlendRow {
                    id: id.clone(),
                    ..Default::default()
                });
            }
        }

        let added = self.rows.len() - before;

        if added == 0 {
            return 0;
        }

        if self.params.is_empty() {
            self.params = self.params_in_names(library);
            self.sweep = self.params.is_empty();
        }

        if !self.sweep {
            self.fill_from_names(library);
            self.sort();
        }

        added
    }

    pub fn add_param(&mut self, id: &str, library: Library) {
        if param_spec(id).is_some() && !self.params.iter().any(|p| p == id) {
            self.params.push(id.to_string());
            self.sweep = false;
            self.fill_from_names(library);
        }
    }

    pub fn remove_param(&mut self, id: &str) {
        self.params.retain(|p| p != id);
        self.sweep |= self.params.is_empty();
    }

    /// Parameters with none chosen yet are picked from the names, else start with Gain.
    pub fn set_sweep(&mut self, sweep: bool, library: Library) {
        self.sweep = sweep;

        if !sweep && self.params.is_empty() {
            self.params = self.params_in_names(library);

            if self.params.is_empty() {
                self.params.push("gain".to_string());
            }

            self.fill_from_names(library);
            self.sort();
        }
    }

    /// The parameters with a knob to try: those any model has a value for.
    pub fn captured_params(&self) -> Vec<String> {
        if self.sweep {
            return Vec::new();
        }

        let captured = |p: &&String| self.rows.iter().any(|r| r.values.contains_key(*p));
        self.params.iter().filter(captured).cloned().collect()
    }

    /// The middle of a parameter's captured values.
    pub fn median(&self, param: &str) -> f64 {
        let mut values: Vec<f64> = self.rows.iter().filter_map(|r| r.values.get(param).copied()).collect();
        values.sort_by(f64::total_cmp);
        median_of(&values).unwrap_or(0.5)
    }

    /// Rows at the same position, in groups of two or more.
    fn shared_positions(&self) -> Vec<Vec<usize>> {
        if self.sweep || self.params.is_empty() {
            return Vec::new();
        }

        let mut groups: Vec<(Vec<i64>, Vec<usize>)> = Vec::new();

        for (i, row) in self.rows.iter().enumerate() {
            let at: Option<Vec<i64>> = self
                .params
                .iter()
                .map(|p| row.values.get(p).map(|v| (v / SAME_POSITION).round() as i64))
                .collect();
            let Some(at) = at else { continue };

            match groups.iter_mut().find(|g| g.0 == at) {
                Some(g) => g.1.push(i),
                None => groups.push((at, vec![i])),
            }
        }

        groups.into_iter().map(|g| g.1).filter(|g| g.len() > 1).collect()
    }

    /// What is wrong with the blend, each with whether splitting it by voicing would help.
    pub fn warnings(&self, library: Library) -> Vec<(String, bool)> {
        let mut out = Vec::new();

        // With none, the empty table says what to do.
        if self.rows.len() == 1 {
            out.push((tr("blends.aBlendNeedsAtLeast").to_string(), false));
        }

        let missing = self.rows.iter().filter(|r| library(&r.id).is_none()).count();

        if missing > 0 {
            out.push((tr_args("blends.modelsAreNotInYour", &[("count", &missing)]), false));
        }

        if self.sweep {
            return out;
        }

        for p in &self.params {
            let blank = self.rows.iter().filter(|r| !r.values.contains_key(p)).count();

            if blank > 0 {
                out.push((
                    tr_args(
                        "blends.modelsHaveNoValue",
                        &[("count", &blank), ("label", &param_label(p))],
                    ),
                    false,
                ));
            }
        }

        let shared = self.shared_positions();

        if let Some(first) = shared.first() {
            let at: Vec<String> = self
                .params
                .iter()
                .map(|p| {
                    let v = self.rows[first[0]].values.get(p).copied().unwrap_or(0.0);
                    format!("{} {}", param_label(p), short_number(shown_value(p, v)))
                })
                .collect();
            let more = if shared.len() > 1 {
                let total = if shared.len() == 2 { "" } else { "s" };
                tr_args(
                    "blends.andMorePosition",
                    &[("count", &(shared.len() - 1)), ("total", &total)],
                )
            } else {
                String::new()
            };
            out.push((
                tr_args(
                    "blends.modelsShareTheKnobsReach",
                    &[
                        ("count", &first.len()),
                        ("positionLabel", &at.join(" · ")),
                        ("more", &more),
                    ],
                ),
                self.voicings(library).len() > 1,
            ));
        }

        out
    }

    /// The models by voicing: their names with the parameter tokens taken out. Each label is what
    /// is left without the part every name shares.
    pub fn voicings(&self, library: Library) -> Vec<(String, Vec<BlendRow>)> {
        let mut groups: Vec<(String, Vec<BlendRow>)> = Vec::new();

        for row in &self.rows {
            let key = name_without_params(&self.model_name(&row.id, library));

            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => g.1.push(row.clone()),
                None => groups.push((key, vec![row.clone()])),
            }
        }

        if groups.len() < 2 {
            return groups;
        }

        let shared = shared_start(&groups.iter().map(|g| g.0.as_str()).collect::<Vec<_>>());

        for (key, _) in &mut groups {
            let rest: String = key.chars().skip(shared).collect();
            let rest = rest
                .trim_start_matches(|c: char| c.is_whitespace() || "-_|·,".contains(c))
                .trim();
            let rest = if rest.is_empty() { key.as_str() } else { rest };
            // "Omega - Omega-Growl" says it twice: the last part is the voicing.
            let label = rest.rsplit(" - ").next().unwrap_or(rest).trim();
            *key = if label.is_empty() {
                rest.to_string()
            } else {
                label.to_string()
            };
        }

        groups
    }

    /// One blend for each voicing; the first keeps this blend's id.
    pub fn split_by_voicing(&self, library: Library, new_id: impl Fn() -> String) -> Vec<BlendEditData> {
        let name = match self.name.trim() {
            "" => tr("common.blend"),
            name => name,
        };

        self.voicings(library)
            .into_iter()
            .enumerate()
            .map(|(i, (label, rows))| BlendEditData {
                id: if i == 0 { self.id.clone() } else { new_id() },
                name: format!("{name} – {label}"),
                rows,
                ..self.clone()
            })
            .collect()
    }

    /// Trims every model with a known loudness (dB) to their median, to the nearest half dB, and
    /// says how many were matched.
    pub fn match_levels(&mut self, loudness: &BTreeMap<String, f64>) -> usize {
        let mut known: Vec<f64> = self.rows.iter().filter_map(|r| loudness.get(&r.id).copied()).collect();

        if known.len() < 2 {
            return 0;
        }

        known.sort_by(f64::total_cmp);
        let middle = median_of(&known).unwrap_or(0.0);

        for row in &mut self.rows {
            if let Some(level) = loudness.get(&row.id) {
                row.trim_db = clamp_trim(((middle - level) * 2.0).round() / 2.0);
            }
        }

        known.len()
    }
}

fn median_of(sorted: &[f64]) -> Option<f64> {
    let mid = sorted.len() / 2;

    match sorted.len() {
        0 => None,
        n if n % 2 == 1 => Some(sorted[mid]),
        _ => Some((sorted[mid - 1] + sorted[mid]) / 2.0),
    }
}

/// How many characters every key starts with, cut back to a space so words stay whole.
fn shared_start(keys: &[&str]) -> usize {
    let first: Vec<char> = keys[0].chars().collect();
    let same = |a: char, b: char| a.to_lowercase().eq(b.to_lowercase());
    let shared = keys
        .iter()
        .map(|k| k.chars().zip(&first).take_while(|(a, b)| same(*a, **b)).count())
        .min()
        .unwrap_or(0);
    first[..shared].iter().rposition(|c| *c == ' ').map_or(0, |i| i + 1)
}

// ── Values in model names ───────────────────────────────────────────────────────

/// How a parameter is written in a model's name, before its number (`PARAM_REGEX`).
const NAME_TOKENS: [(&str, &[&str]); 9] = [
    ("gain", &["gain", "g"]),
    ("drive", &["drive", "d"]),
    ("treble", &["treble", "treb", "t"]),
    ("middle", &["middle", "mid", "m"]),
    ("bass", &["bass", "b"]),
    ("contour", &["contour", "c"]),
    ("presence", &["presence", "pres", "p"]),
    ("tone", &["tone", "t"]),
    ("level", &["level", "lvl", "l"]),
];

/// The first token of `tokens` at or after `from`: its start, its end and its number.
fn find_token(name: &[char], from: usize, tokens: &[&str]) -> Option<(usize, usize, i32)> {
    (from..name.len()).find_map(|start| {
        if start > 0 && name[start - 1].is_ascii_alphanumeric() {
            return None;
        }

        tokens.iter().find_map(|token| {
            let mut at = start;

            for c in token.chars() {
                if !name.get(at)?.eq_ignore_ascii_case(&c) {
                    return None;
                }

                at += 1;
            }

            while name.get(at).is_some_and(|c| c.is_whitespace()) {
                at += 1;
            }

            let minus = name.get(at) == Some(&'-');

            if minus || name.get(at) == Some(&'+') {
                at += 1;
            }

            let digits = name[at..].iter().take_while(|c| c.is_ascii_digit()).count();
            let end = at + digits;

            if !(1..=2).contains(&digits) || name.get(end).is_some_and(|c| c.is_ascii_alphanumeric()) {
                return None;
            }

            let n: i32 = name[at..end].iter().collect::<String>().parse().ok()?;
            Some((start, end, if minus { -n } else { n }))
        })
    })
}

/// The value a model's name gives for a parameter ("Gain 7", "G7"), as it is stored.
pub fn value_in_name(name: &str, param: &str) -> Option<f64> {
    let tokens = NAME_TOKENS.iter().find(|t| t.0 == param)?.1;
    let name: Vec<char> = name.chars().collect();
    let (_, _, n) = find_token(&name, 0, tokens)?;
    (n.abs() <= 10).then(|| f64::from(n) / 10.0)
}

/// A model's name with every parameter token taken out.
fn name_without_params(name: &str) -> String {
    let mut name: Vec<char> = name.chars().collect();

    for (_, tokens) in NAME_TOKENS {
        let mut from = 0;

        while let Some((start, end, _)) = find_token(&name, from, tokens) {
            name.splice(start..end, [' ']);
            from = start + 1;
        }
    }

    let words: String = name.iter().collect();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    words
        .trim_end_matches(|c: char| c.is_whitespace() || "-_|·,".contains(c))
        .to_string()
}

#[cfg(test)]
mod tests;
