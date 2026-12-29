use super::*;

/// The draft's name, or its effect's when it has none.
pub(super) fn draft_name(ld: &crate::app_state::LayoutDesignerState) -> String {
    match str_at(&ld.doc, "/name").trim() {
        "" => ld.fallback_name.clone(),
        name => name.to_string(),
    }
}

pub fn request_close_layout_designer(s: &mut AppState) {
    // A save under way that has all of it is waited for.
    if s.layout_designer.saving && is_as_sent(&s.layout_designer) {
        s.layout_designer.close_after_save = true;
        return;
    }

    if draft_changed(&s.layout_designer) {
        let name = draft_name(&s.layout_designer);
        s.ask_to_save(
            tr_args("presets.saveTheChangesTo", &[("name", &name)]),
            crate::app_state::SaveFirst::Layout,
            crate::app_state::ConfirmAction::DiscardLayoutDesigner,
        );
    } else {
        s.layout_designer.open = false;
    }
}

/// Empties the draft and lays it out afresh, which can be undone.
pub fn reset_layout_designer_in_place(s: &mut AppState) {
    select(s, crate::app_state::LayoutPick::Layout);
    let params = main_params(draft_params(s));
    edit(s, "", |doc| *doc = reset_draft(doc, &params));
    s.layout_designer.fitted = true;
    s.client.set_toast(tr("layouts.layoutResetToDefault").to_string());
}

/// `name` as a copy's name, apart from every name in `taken` (`duplicateLayout`): "X (copy)",
/// "X (copy 2)".
fn copy_name(name: &str, taken: &[String]) -> String {
    let trimmed = name.trim();
    let base = trimmed
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once("(copy"))
        .filter(|(_, n)| n.is_empty() || (n.starts_with(' ') && n[1..].bytes().all(|b| b.is_ascii_digit())))
        .map(|(b, _)| b.trim())
        .unwrap_or(trimmed);
    let base = if base.is_empty() { tr("common.layout") } else { base };
    let mut out = tr_args("common.copy", &[("forkedFrom", &base)]);
    let mut n = 2;

    while taken.iter().any(|t| t.trim() == out) {
        out = tr_args("layouts.copy", &[("base", &base), ("value", &n)]);
        n += 1;
    }

    out
}

/// A copy's name for the draft in the designer, apart from the effect's other layouts.
pub(super) fn draft_copy_name(s: &AppState) -> String {
    let doc = &s.layout_designer.doc;
    copy_name(str_at(doc, "/name"), &names_taken(s, str_at(doc, "/effectType")))
}

/// The names of an effect's layouts, its blends' included.
fn names_taken(s: &AppState, effect_type: &str) -> Vec<String> {
    let et = effect_type.to_lowercase();
    s.client
        .ext
        .layout_library
        .by_effect_type
        .iter()
        .filter(|(key, _)| key.split("::").next() == Some(et.as_str()))
        .flat_map(|(_, entries)| entries.iter().map(|e| e.layout.name.clone()))
        .collect()
}

/// `name` for a new layout, with a number after it when a layout in `taken` has it already.
fn new_name(name: &str, taken: &[String]) -> String {
    let free = |out: &String| !taken.iter().any(|t| t.trim().eq_ignore_ascii_case(out));
    std::iter::once(name.to_string())
        .chain((2..).map(|n| format!("{name} {n}")))
        .find(free)
        .unwrap_or_default()
}

/// Opens the layout designer on an effect's layout, or on a new one when `layout_id` is empty or
/// unknown. A factory layout opens as a copy, as it cannot be changed.
pub fn open_layout_designer_for(s: &mut AppState, effect_type: &str, blend_id: &str, layout_id: &str) {
    open_layout_designer(s, effect_type, blend_id, layout_id, false);
}

/// Opens the layout designer from an effect, on one of its layouts, a copy of one, or a new one when
/// `layout_id` is empty. The effect shows what is saved there.
pub fn open_layout_designer_from(s: &mut AppState, node: &crate::model::GraphNode, layout_id: &str, as_copy: bool) {
    let blend = crate::layouts::node_blend_id(node);
    open_layout_designer(s, &node.node_type, &blend, layout_id, as_copy);
    s.layout_designer.shown_on = Some((node.clone(), s.client.active_preset_id.clone()));
}

/// Opens the layout designer on a copy of a layout.
pub fn open_layout_copy(s: &mut AppState, effect_type: &str, blend_id: &str, layout_id: &str) {
    open_layout_designer(s, effect_type, blend_id, layout_id, true);
}

fn open_layout_designer(s: &mut AppState, effect_type: &str, blend_id: &str, layout_id: &str, as_copy: bool) {
    // Under the blend first, then the effect: a blend can show either's layouts.
    let et = effect_type.to_lowercase();
    let keys = [format!("{et}::{}", blend_id.to_lowercase()), et];
    let entry = keys
        .iter()
        .filter(|_| !layout_id.is_empty())
        .filter_map(|k| s.client.ext.layout_library.by_effect_type.get(k))
        .flatten()
        .find(|e| e.layout_id == layout_id)
        .cloned();

    match entry {
        Some(entry) => {
            let mut doc = entry.layout.raw_json.clone();

            for (key, plain) in [
                ("/effectType", effect_type),
                ("/layoutId", entry.layout_id.as_str()),
                ("/name", entry.layout.name.as_str()),
            ] {
                if str_at(&doc, key).is_empty() {
                    put(&mut doc, key, Some(json!(plain)));
                }
            }

            if as_copy || entry.is_factory {
                let name = copy_name(str_at(&doc, "/name"), &names_taken(s, effect_type));
                super::layout_save::as_copy(&mut doc, &name);
            }

            open_draft(s, doc, blend_id, false);

            if entry.is_factory && !as_copy {
                s.client.set_toast(tr("layouts.factoryLayoutsStayAsThey").to_string());
            }
        }
        None => {
            let params = main_params(layout_params(s, effect_type, blend_id));
            let mut doc = default_layout(&params, effect_type);
            put(
                &mut doc,
                "/layoutId",
                Some(json!(crate::layout_rules::new_id("layout"))),
            );
            open_draft(s, doc, blend_id, false);
            // Named after its effect, and its blend.
            let name = json!(new_name(&s.layout_designer.fallback_name, &names_taken(s, effect_type)));
            let ld = &mut *s.layout_designer;
            put(&mut ld.doc, "/name", Some(name.clone()));
            put(&mut ld.saved_doc, "/name", Some(name));
        }
    }
}

/// Saves the blend being edited, with its models, as a .namz (`blendArchive.ts`).
pub(super) fn export_blend_as_namz(s: &mut AppState) {
    if let Some(blend) = super::blend_editor_run::current(s) {
        write_blend_archive(s, blend);
    }
}

/// Saves a blend with its models as a .namz file; the engine asks where.
pub fn export_blend(s: &mut AppState, blend: &BlendDefinition) {
    let stored = s.client.ext.blend_docs.iter().find(|b| str_at(b, "/id") == blend.id);
    let doc = stored
        .cloned()
        .unwrap_or_else(|| super::blend_edit_state::blend_json(blend));
    write_blend_archive(s, doc);
}

fn write_blend_archive(s: &mut AppState, mut blend: serde_json::Value) {
    if str_at(&blend, "/name").is_empty() {
        blend["name"] = json!("blend");
    }

    let models: Vec<String> = blend["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    let mut resources = Vec::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();

    for id in &models {
        let Some(lr) = s.client.find_library_resource("nam", id) else {
            continue;
        };
        let mut file_name = std::path::Path::new(&lr.file_path)
            .file_name()
            .and_then(|x| x.to_str())
            .unwrap_or("model.nam")
            .to_string();

        // Two models can have files of one name.
        if files.iter().any(|f| f.0 == format!("resources/{file_name}")) {
            file_name = format!("{}-{file_name}", files.len());
        }

        resources.push(json!({
            "id": id,
            "name": lr.name,
            "fileName": file_name,
            "hash": lr.content_hash,
            "category": lr.category,
            "type": "nam",
        }));

        if !lr.file_path.is_empty()
            && let Ok(bytes) = std::fs::read(&lr.file_path)
        {
            files.push((format!("resources/{file_name}"), bytes));
        }
    }

    let safe_name: String = str_at(&blend, "/name")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let doc = json!({ "formatVersion": 1, "blend": blend, "resources": resources });
    let doc_bytes = serde_json::to_vec_pretty(&doc).unwrap_or_default();
    let mut entries: Vec<(&str, &[u8])> = vec![("blend.json", &doc_bytes)];
    entries.extend(files.iter().map(|f| (f.0.as_str(), f.1.as_slice())));
    let archive = crate::protocol_ext::write_namz_archive(&entries);
    s.proto.save_blend_archive(&format!("{safe_name}.namz"), &archive);
}

#[cfg(test)]
mod tests {
    use super::{copy_name, new_name};

    #[test]
    fn a_new_layout_is_named_after_its_effect_and_counted_up() {
        assert_eq!(new_name("Delay", &[]), "Delay");
        assert_eq!(new_name("Delay", &["Delay".into()]), "Delay 2");
        assert_eq!(new_name("Delay", &["delay ".into(), "Delay 2".into()]), "Delay 3");
    }

    #[test]
    fn a_copy_of_a_copy_counts_up_instead_of_nesting() {
        let first = copy_name("Crow", &[]);
        assert_ne!(first, "Crow");
        let second = copy_name("Crow", std::slice::from_ref(&first));
        assert_ne!(second, first);
        assert_eq!(copy_name(&first, &["Crow".into(), first.clone()]), second);
        assert_eq!(
            copy_name(&second, &[first.clone(), second.clone()])
                .matches("(copy")
                .count(),
            1
        );
    }
}
