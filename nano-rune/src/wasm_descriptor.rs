//! What a Custom Effect's module says of itself: its name, controls and files, which the engine
//! keeps in the node's config (`buildWasmNodeEffectInfo` in `presetV2.ts`).

use crate::model::*;
use serde_json::Value;
use std::borrow::Cow;

type Fields = Vec<(String, String)>;

/// The id and field of a `param.<id>.<field>` key, with the engine's rule for an id.
fn split_key<'a>(key: &'a str, prefix: &str) -> Option<(&'a str, &'a str)> {
    let (id, field) = key.strip_prefix(prefix)?.split_once('.')?;
    let valid = id.len() <= 32
        && id.starts_with(|c: char| c.is_ascii_alphabetic())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    (valid && !field.is_empty()).then_some((id, field))
}

fn field<'a>(fields: &'a Fields, name: &str) -> Option<&'a str> {
    let found = fields.iter().rev().find(|(key, _)| key == name)?;
    Some(found.1.as_str())
}

fn number(fields: &Fields, name: &str, fallback: f64) -> f64 {
    field(fields, name)
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
}

fn title(fields: &Fields, id: &str) -> String {
    ["title", "name"]
        .iter()
        .filter_map(|name| field(fields, name))
        .find(|v| !v.is_empty())
        .unwrap_or(id)
        .to_string()
}

fn parameter(id: &str, fields: &Fields) -> EffectParamInfo {
    let labels: Vec<String> = field(fields, "labels")
        .unwrap_or_default()
        .split('|')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();

    let unit = match field(fields, "unit") {
        Some(unit) if !unit.is_empty() => unit,
        _ if !labels.is_empty() => "enum",
        _ => "",
    };

    let min_value = number(fields, "min", 0.0);
    let advanced = field(fields, "advanced").unwrap_or_default().trim().to_lowercase();
    EffectParamInfo {
        key: id.to_string(),
        name: title(fields, id),
        unit: unit.to_string(),
        group: field(fields, "group").unwrap_or_default().to_string(),
        min_value,
        max_value: number(fields, "max", 1.0).max(min_value),
        default_value: number(fields, "default", 0.0),
        step: number(fields, "step", if labels.is_empty() { 0.0 } else { 1.0 }),
        advanced: ["1", "true", "yes", "on"].contains(&advanced.as_str()),
        labels,
        ..Default::default()
    }
}

/// `base` with the module's own name, controls and files added; none when the config says nothing.
fn described(base: &EffectTypeInfo, descriptor: &str) -> Option<EffectTypeInfo> {
    let parsed: Value = serde_json::from_str(descriptor).ok()?;
    let mut info = base.clone();
    // By id, in the order each id first appears.
    let mut params: Vec<(String, Fields)> = Vec::new();
    let mut files: Vec<(String, Fields)> = Vec::new();

    for entry in parsed.as_array().filter(|a| !a.is_empty())? {
        let text = |name: &str| entry.get(name).and_then(Value::as_str).unwrap_or_default();
        let (key, value) = (text("key"), text("value"));

        match key {
            "effect.name" | "effect.title" if !value.is_empty() => info.name = value.to_string(),
            "effect.description" if !value.is_empty() => info.description = value.to_string(),
            _ => {}
        }

        for (prefix, groups) in [("param.", &mut params), ("resource.", &mut files)] {
            let Some((id, name)) = split_key(key, prefix) else {
                continue;
            };
            let at = groups.iter().position(|(known, _)| known == id).unwrap_or_else(|| {
                groups.push((id.to_string(), Vec::new()));
                groups.len() - 1
            });
            groups[at].1.push((name.to_string(), value.to_string()));
        }
    }

    // The host's own controls come last, and a module can't take the id of one.
    let mut parameters: Vec<EffectParamInfo> = params
        .iter()
        .filter(|(id, _)| base.find_param(id).is_none())
        .map(|(id, fields)| parameter(id, fields))
        .collect();
    parameters.append(&mut info.parameters);
    info.parameters = parameters;

    let own = files
        .iter()
        .filter(|(id, _)| !base.exposed_resources.iter().any(|r| r.resource_id == *id));
    // The module itself is slot 0.
    let own = (1..)
        .zip(own)
        .map(|(resource_index, (id, fields))| ExposedResourceInfo {
            resource_id: id.clone(),
            display_name: title(fields, id),
            resource_type: field(fields, "type")
                .filter(|t| !t.is_empty())
                .unwrap_or("blob")
                .to_string(),
            resource_index,
        });
    info.exposed_resources.extend(own);
    Some(info)
}

impl ClientState {
    /// The catalogue's entry for a node; for a Custom Effect, with what its module adds.
    pub fn node_effect_info(&self, node: &GraphNode) -> Option<Cow<'_, EffectTypeInfo>> {
        let base = self.find_effect_type(&node.node_type)?;

        if !base
            .effect_type
            .eq_ignore_ascii_case(crate::app_config::effect_guids::WASM_HOST)
        {
            return Some(Cow::Borrowed(base));
        }

        let own = node.config.get("wasmGuestDescriptor").and_then(|d| described(base, d));
        Some(own.map_or(Cow::Borrowed(base), Cow::Owned))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn host() -> EffectTypeInfo {
        EffectTypeInfo {
            name: "Custom Effect".into(),
            parameters: vec![EffectParamInfo {
                key: "mix".into(),
                ..Default::default()
            }],
            exposed_resources: vec![ExposedResourceInfo {
                resource_id: "module".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn describe(entries: &[(&str, &str)]) -> Option<EffectTypeInfo> {
        let entries: Vec<Value> = entries.iter().map(|(k, v)| json!({ "key": k, "value": v })).collect();
        described(&host(), &Value::from(entries).to_string())
    }

    #[test]
    fn module_controls_come_before_the_hosts() {
        let info = describe(&[
            ("effect.name", "Legion"),
            ("param.channel.title", "Channel"),
            ("param.channel.max", "3"),
            ("param.channel.labels", "Green | Red"),
            ("param.drive.min", "2"),
            ("param.drive.max", "1"),
            ("param.drive.advanced", "Yes"),
            ("param.mix.title", "Taken"),
        ])
        .unwrap();
        let keys: Vec<&str> = info.parameters.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["channel", "drive", "mix"]);
        assert_eq!(info.name, "Legion");
        let channel = &info.parameters[0];
        assert_eq!(
            (channel.unit.as_str(), channel.step, channel.max_value),
            ("enum", 1.0, 3.0)
        );
        assert_eq!(channel.labels, ["Green", "Red"]);
        let drive = &info.parameters[1];
        assert_eq!(
            (drive.name.as_str(), drive.max_value, drive.advanced),
            ("drive", 2.0, true)
        );
    }

    #[test]
    fn module_files_follow_the_module() {
        let info = describe(&[
            ("resource.table.title", "Table"),
            ("resource.table.type", "ir"),
            ("resource.module.title", "Taken"),
            ("resource.extra.required", "1"),
        ])
        .unwrap();
        let files: Vec<(&str, &str, i32)> = info
            .exposed_resources
            .iter()
            .skip(1)
            .map(|r| (r.display_name.as_str(), r.resource_type.as_str(), r.resource_index))
            .collect();
        assert_eq!(files, [("Table", "ir", 1), ("extra", "blob", 2)]);
    }

    #[test]
    fn numbered_keys_and_bad_configs_add_nothing() {
        assert_eq!(describe(&[("param.0.id", "drive")]).unwrap().parameters.len(), 1);
        assert!(describe(&[]).is_none());
        assert!(described(&host(), "not json").is_none());
    }
}
