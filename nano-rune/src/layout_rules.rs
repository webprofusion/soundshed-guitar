//! Which layout an effect shows: the user's rules in `ui.effectLayoutPreferences` and the layout
//! library's defaults (`core/ui/ts/layoutPreferences.ts`). Both UIs read and write the same rules,
//! so they are stored exactly as the WebView stores them.

use crate::layouts::{
    LayoutLibrary, LayoutLibraryEntry, available_layouts_for_node, lookup_keys_for_node, rule_key_for_node,
};
use crate::model::{ClientState, GraphNode};
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

/// Stands for the standard controls where a rule names a layout.
pub const STANDARD_LAYOUT_ID: &str = "__standard__";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutPreferenceRule {
    pub id: String,
    pub lookup_key: String,
    pub scope: String, // "effectType" | "keyword" | "preset"
    pub layout_id: String,
    /// Lower case; only on a keyword rule.
    pub keyword: String,
    /// Only on a preset rule.
    pub preset_id: String,
    pub preset_name: String,
    /// An ISO 8601 date, as the WebView writes; empty when unknown.
    pub created_at: String,
}

impl LayoutPreferenceRule {
    pub fn new(lookup_key: &str, scope: &str, layout_id: &str) -> Self {
        Self {
            id: new_id("layoutpref"),
            lookup_key: lookup_key.to_string(),
            scope: scope.to_string(),
            layout_id: layout_id.to_string(),
            created_at: iso_now(),
            ..Self::default()
        }
    }

    pub fn to_json(&self) -> Value {
        let mut obj = json!({
            "id": self.id,
            "lookupKey": self.lookup_key,
            "scope": self.scope,
            "layoutId": self.layout_id,
            "createdAt": if self.created_at.is_empty() { iso_now() } else { self.created_at.clone() },
        });

        for (key, value) in [
            ("keyword", &self.keyword),
            ("presetId", &self.preset_id),
            ("presetName", &self.preset_name),
        ] {
            if !value.is_empty() {
                obj[key] = json!(value);
            }
        }

        obj
    }

    /// A rule for `layout_id` of this one's scope, as a wider one would lose to it.
    pub fn in_place(&self, lookup_key: &str, layout_id: &str) -> Self {
        Self {
            keyword: self.keyword.clone(),
            preset_id: self.preset_id.clone(),
            preset_name: self.preset_name.clone(),
            ..Self::new(lookup_key, &self.scope, layout_id)
        }
    }

    /// True when the two rules answer the same question, so only one of them can stand.
    pub fn same_target(&self, other: &Self) -> bool {
        self.lookup_key.eq_ignore_ascii_case(&other.lookup_key)
            && self.scope == other.scope
            && self.keyword == other.keyword
            && self.preset_id == other.preset_id
    }
}

/// The stored rules, leaving out any that cannot apply.
pub fn parse_preference_rules(val: Option<&Value>) -> Vec<LayoutPreferenceRule> {
    let text = |item: &Value, key: &str| {
        item.get(key)
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    val.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let scope = text(item, "scope");
            let rule = LayoutPreferenceRule {
                id: Some(text(item, "id"))
                    .filter(|id| !id.is_empty())
                    .unwrap_or_else(|| new_id("layoutpref")),
                lookup_key: text(item, "lookupKey"),
                layout_id: text(item, "layoutId"),
                keyword: if scope == "keyword" {
                    text(item, "keyword").to_lowercase()
                } else {
                    String::new()
                },
                preset_id: if scope == "preset" {
                    text(item, "presetId")
                } else {
                    String::new()
                },
                preset_name: text(item, "presetName"),
                created_at: text(item, "createdAt"),
                scope,
            };

            let usable = match rule.scope.as_str() {
                "effectType" => true,
                "keyword" => !rule.keyword.is_empty(),
                "preset" => !rule.preset_id.is_empty(),
                _ => false,
            };

            (usable && !rule.lookup_key.is_empty() && !rule.layout_id.is_empty()).then_some(rule)
        })
        .collect()
}

/// `rules` with `rule` in it, in place of the one that answered the same question.
pub fn with_rule(mut rules: Vec<LayoutPreferenceRule>, rule: LayoutPreferenceRule) -> Vec<LayoutPreferenceRule> {
    rules.retain(|r| !r.same_target(&rule));
    rules.push(rule);
    rules
}

/// The rule that makes `node` show `layout_id`, which was just saved for it. Saving makes it the
/// library's default, which any rule that fits still beats. None when no rule hides it.
pub fn rule_for_saved(
    rules: &[LayoutPreferenceRule],
    node: &GraphNode,
    match_text: &str,
    preset_id: &str,
    layout_id: &str,
) -> Option<LayoutPreferenceRule> {
    let &decided = matching_rules(rules, node, match_text, preset_id).first()?;
    (decided.layout_id != layout_id).then(|| decided.in_place(&rule_key_for_node(node), layout_id))
}

pub fn rules_to_json(rules: &[LayoutPreferenceRule]) -> Value {
    Value::Array(rules.iter().map(LayoutPreferenceRule::to_json).collect())
}

/// Where a choice of layout came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutSource {
    Preset,
    Keyword,
    EffectType,
    LibraryDefault,
    None,
}

#[derive(Clone, Debug)]
pub struct LayoutChoice<'a> {
    pub source: LayoutSource,
    /// The rule that decided, when one did.
    pub rule: Option<&'a LayoutPreferenceRule>,
    /// The layout to draw; None for the standard controls.
    pub entry: Option<&'a LayoutLibraryEntry>,
}

/// The rules that fit `node`, in the order they are tried: for its blend first, then its effect
/// type, a rule for the open preset, those whose keyword is in `match_text` (the longest first),
/// then a rule for the effect.
fn matching_rules<'a>(
    rules: &'a [LayoutPreferenceRule],
    node: &GraphNode,
    match_text: &str,
    preset_id: &str,
) -> Vec<&'a LayoutPreferenceRule> {
    let mut out = Vec::new();

    for key in lookup_keys_for_node(node) {
        let own = |scope: &'static str| {
            let key = key.clone();
            rules
                .iter()
                .filter(move |r| r.scope == scope && r.lookup_key.eq_ignore_ascii_case(&key))
        };
        let mut keywords: Vec<_> = own("keyword").filter(|r| match_text.contains(&r.keyword)).collect();
        keywords.sort_by_key(|r| std::cmp::Reverse(r.keyword.len()));
        out.extend(own("preset").filter(|r| !preset_id.is_empty() && r.preset_id == preset_id));
        out.extend(keywords);
        out.extend(own("effectType"));
    }

    out
}

/// The library's own default for `node`, when that layout exists.
fn library_default<'a>(lib: &'a LayoutLibrary, node: &GraphNode) -> Option<&'a LayoutLibraryEntry> {
    lookup_keys_for_node(node).iter().find_map(|key| {
        let id = lib.defaults.get(key)?;
        lib.by_effect_type.get(key)?.iter().find(|e| &e.layout_id == id)
    })
}

/// Decides what `node` shows: the first rule that fits it, or without any the library's default.
pub fn resolve_layout_choice<'a>(
    lib: &'a LayoutLibrary,
    rules: &'a [LayoutPreferenceRule],
    node: &GraphNode,
    match_text: &str,
    preset_id: &str,
) -> LayoutChoice<'a> {
    if let Some(&rule) = matching_rules(rules, node, match_text, preset_id).first() {
        return LayoutChoice {
            source: match rule.scope.as_str() {
                "preset" => LayoutSource::Preset,
                "keyword" => LayoutSource::Keyword,
                _ => LayoutSource::EffectType,
            },
            rule: Some(rule),
            entry: available_layouts_for_node(lib, node)
                .into_iter()
                .find(|e| e.layout_id == rule.layout_id && rule.layout_id != STANDARD_LAYOUT_ID),
        };
    }

    let entry = library_default(lib, node);
    LayoutChoice {
        source: if entry.is_some() {
            LayoutSource::LibraryDefault
        } else {
            LayoutSource::None
        },
        rule: None,
        entry,
    }
}

/// The layout the effect header's "Custom layout" stands for: the first rule that fits `node` and
/// names a layout it has, else the library's default, else the first layout there is. While a
/// custom layout shows, that one (`customLayoutEntryFor`).
pub fn custom_layout_for<'a>(
    lib: &'a LayoutLibrary,
    rules: &[LayoutPreferenceRule],
    node: &GraphNode,
    match_text: &str,
    preset_id: &str,
) -> Option<&'a LayoutLibraryEntry> {
    let available = available_layouts_for_node(lib, node);
    matching_rules(rules, node, match_text, preset_id)
        .into_iter()
        .find_map(|r| available.iter().find(|e| e.layout_id == r.layout_id).copied())
        .or_else(|| library_default(lib, node))
        .or_else(|| available.first().copied())
}

/// The layout `node` shows, or None for the standard controls.
pub fn resolve_layout_for_node<'a>(
    client: &'a ClientState,
    rules: &'a [LayoutPreferenceRule],
    node: &GraphNode,
    preset_id: &str,
) -> Option<&'a LayoutLibraryEntry> {
    // Building the text costs a library search, and most effects have no layout to choose.
    if available_layouts_for_node(&client.ext.layout_library, node).is_empty() {
        return None;
    }

    let text = layout_match_text(client, node);
    resolve_layout_choice(&client.ext.layout_library, rules, node, &text, preset_id).entry
}

/// The lower-case text keyword rules are looked for in: the node's names, the models or IRs it
/// loads and its effect's name (`buildNodeLayoutMatchText`).
pub fn layout_match_text(client: &ClientState, node: &GraphNode) -> String {
    let mut parts = vec![client.node_display_name(node), node.title.clone(), node.label.clone()];

    for i in 0..node.resources.len().max(1) {
        if let Some(r) = node.resource_at(i) {
            parts.push(if !r.file_path.is_empty() {
                std::path::Path::new(&r.file_path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            } else {
                client
                    .find_library_resource(&r.resource_type, &r.resource_id)
                    .map(|l| l.name.clone())
                    .unwrap_or_else(|| r.resource_id.clone())
            });
        }
    }

    if let Some(info) = client.find_effect_type(&node.node_type) {
        parts.push(info.name.clone());
    }

    parts.retain(|p| !p.trim().is_empty());
    parts.join(" ").to_lowercase()
}

/// Words of `match_text` worth offering as a make or model keyword, at most six.
pub fn suggest_layout_keywords(match_text: &str) -> Vec<String> {
    const STOP: [&str; 18] = [
        "the",
        "and",
        "amp",
        "amplifier",
        "model",
        "nam",
        "ir",
        "cab",
        "cabinet",
        "wav",
        "mix",
        "channel",
        "clean",
        "lead",
        "rhythm",
        "high",
        "low",
        "gain",
    ];
    let mut out: Vec<String> = Vec::new();

    for token in match_text
        .to_lowercase()
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '+'))
    {
        let known = STOP.contains(&token) || out.iter().any(|t| t == token);

        if token.len() >= 3 && !known && !token.bytes().all(|b| b.is_ascii_digit()) {
            out.push(token.to_string());
        }

        if out.len() == 6 {
            break;
        }
    }

    out
}

/// `prefix-<milliseconds in base 36>-<six more characters>`, unlike any made before it.
pub fn new_id(prefix: &str) -> String {
    use std::hash::{BuildHasher, Hasher};
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    // Each RandomState has a seed of its own.
    let tail = std::hash::RandomState::new().build_hasher().finish() % 36u64.pow(6);
    format!("{prefix}-{}-{:0>6}", base36(ms), base36(tail))
}

fn base36(mut n: u64) -> String {
    let mut out = Vec::new();

    while n > 0 || out.is_empty() {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
    }

    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// Now, as JavaScript's `Date.toISOString()` writes it.
pub fn iso_now() -> String {
    iso_from_ms(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    )
}

fn iso_from_ms(ms: u64) -> String {
    let (days, day_ms) = (ms / 86_400_000, ms % 86_400_000);
    // Days since 0000-03-01, so a leap day ends its year (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    let secs = day_ms / 1000;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        day_ms % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::parse_layout_library;

    fn library() -> LayoutLibrary {
        parse_layout_library(&json!({
            "defaults": { "amp": "base" },
            "byEffectType": {
                "amp": [
                    { "layoutId": "base", "layout": { "name": "Base" } },
                    { "layoutId": "other", "layout": { "name": "Other" } }
                ],
                "amp::Twin": [{ "layoutId": "blend", "layout": { "name": "Blend" } }]
            }
        }))
    }

    fn node() -> GraphNode {
        GraphNode {
            node_type: "amp".into(),
            ..Default::default()
        }
    }

    fn rule(scope: &str, layout: &str, keyword: &str, preset: &str) -> LayoutPreferenceRule {
        LayoutPreferenceRule {
            keyword: keyword.into(),
            preset_id: preset.into(),
            ..LayoutPreferenceRule::new("amp", scope, layout)
        }
    }

    #[test]
    fn dates_are_written_as_javascript_writes_them() {
        assert_eq!(iso_from_ms(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_from_ms(951_782_400_000), "2000-02-29T00:00:00.000Z");
        assert_eq!(iso_from_ms(1_798_026_401_234), "2026-12-23T11:46:41.234Z");
    }

    #[test]
    fn a_rule_keeps_only_the_fields_of_its_scope() {
        let stored = json!([
            { "id": "a", "lookupKey": "amp", "scope": "effectType", "layoutId": "base", "keyword": "stray", "presetId": "p" },
            { "id": "b", "lookupKey": "amp", "scope": "keyword", "layoutId": "base", "keyword": " Twin " },
            { "id": "c", "lookupKey": "amp", "scope": "keyword", "layoutId": "base" },
            { "id": "d", "lookupKey": "amp", "scope": "other", "layoutId": "base" },
            { "id": "e", "lookupKey": "amp", "scope": "preset", "layoutId": "base", "presetId": "p",
              "createdAt": "2026-01-02T03:04:05.006Z" }
        ]);
        let rules = parse_preference_rules(Some(&stored));
        assert_eq!(rules.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["a", "b", "e"]);
        assert!(rules[0].keyword.is_empty() && rules[0].preset_id.is_empty());
        assert_eq!(rules[1].keyword, "twin");
        let out = rules[2].to_json();
        assert_eq!(out["createdAt"], "2026-01-02T03:04:05.006Z");
        assert!(rules[0].to_json().get("keyword").is_none());
        assert!(rules[0].to_json()["createdAt"].is_string());
    }

    #[test]
    fn the_most_specific_rule_decides() {
        let lib = library();
        let mut rules = vec![rule("effectType", "base", "", "")];
        rules = with_rule(rules, rule("keyword", "other", "vox", ""));
        rules = with_rule(rules, rule("keyword", STANDARD_LAYOUT_ID, "vox ac30", ""));
        rules = with_rule(rules, rule("preset", "other", "", "p1"));
        let pick = |text: &str, preset: &str| {
            let c = resolve_layout_choice(&lib, &rules, &node(), text, preset);
            (c.source, c.entry.map(|e| e.layout_id.clone()))
        };
        assert_eq!(pick("vox ac30", "p1"), (LayoutSource::Preset, Some("other".into())));
        assert_eq!(pick("vox ac30", "p2"), (LayoutSource::Keyword, None));
        assert_eq!(pick("vox night", ""), (LayoutSource::Keyword, Some("other".into())));
        assert_eq!(pick("fender", ""), (LayoutSource::EffectType, Some("base".into())));

        let replaced = with_rule(rules.clone(), rule("keyword", "base", "vox", ""));
        assert_eq!(replaced.len(), rules.len());
    }

    #[test]
    fn a_saved_layout_takes_the_place_of_the_rule_that_hides_it() {
        let saved = |rules: &[LayoutPreferenceRule], preset: &str| {
            rule_for_saved(rules, &node(), "vox ac30", preset, "new").map(|r| (r.scope, r.keyword, r.preset_id))
        };
        // The library's default shows it already.
        assert_eq!(saved(&[], "p1"), None);
        assert_eq!(saved(&[rule("effectType", "new", "", "")], "p1"), None);

        let rules = vec![
            rule("effectType", "base", "", ""),
            rule("keyword", STANDARD_LAYOUT_ID, "vox", ""),
            rule("preset", "other", "", "p1"),
        ];
        assert_eq!(saved(&rules, "p1"), Some(("preset".into(), "".into(), "p1".into())));
        assert_eq!(saved(&rules, "p2"), Some(("keyword".into(), "vox".into(), "".into())));

        let after = with_rule(
            rules.clone(),
            rule_for_saved(&rules, &node(), "vox ac30", "p1", "new").unwrap(),
        );
        assert_eq!(after.len(), rules.len());
        assert_eq!(saved(&after, "p1"), None);

        // A rule for the effect hides a blend's layout; the blend gets one of its own.
        let mut blend = node();
        blend.config.insert("blendId".into(), "Twin".into());
        let own = rule_for_saved(&rules[..1], &blend, "", "", "new").unwrap();
        assert_eq!(own.lookup_key, "amp::Twin");
    }

    #[test]
    fn a_rule_for_the_effect_beats_a_default_for_the_blend() {
        let mut lib = library();
        lib.defaults.insert("amp::twin".into(), "blend".into());
        let mut n = node();
        n.config.insert("blendId".into(), "Twin".into());
        let none = resolve_layout_choice(&lib, &[], &n, "", "");
        assert_eq!(none.source, LayoutSource::LibraryDefault);
        assert_eq!(none.entry.unwrap().layout_id, "blend");
        let rules = [rule("effectType", "other", "", "")];
        let c = resolve_layout_choice(&lib, &rules, &n, "", "");
        assert_eq!(c.entry.unwrap().layout_id, "other");
    }

    #[test]
    fn keywords_leave_out_common_words_and_numbers() {
        assert_eq!(
            suggest_layout_keywords("Vox AC30 clean amp 1965 vox [tb] top-boost"),
            ["vox", "ac30", "top", "boost"]
        );
    }

    #[test]
    fn ids_differ() {
        assert_ne!(new_id("x"), new_id("x"));
        assert_eq!(base36(35), "z");
        assert_eq!(base36(36), "10");
    }
}
