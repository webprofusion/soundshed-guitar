use super::*;

// ── Missing models (WebView presets/missingResources.ts) ──

/// A model or IR a preset names that the library has lost, with what its provider needs to find it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MissingResource {
    pub resource_type: String,
    pub id: String,
    pub name: String,
    pub provider: String,
    pub provider_key: String,
    pub tone_id: String,
    pub model_id: String,
    pub category: String,
    pub creator: String,
}

impl MissingResource {
    /// Whether it can be downloaded again: a TONE3000 model with its tone and model ids.
    pub fn fetchable(&self) -> bool {
        self.provider == "tone3000" && !self.tone_id.is_empty() && !self.model_id.is_empty()
    }
}

fn json_text(v: Option<&serde_json::Value>, key: &str) -> String {
    v.and_then(|o| o.get(key))
        .and_then(|x| {
            x.as_str()
                .map(|s| s.trim().to_string())
                .or_else(|| x.as_i64().map(|n| n.to_string()))
        })
        .unwrap_or_default()
}

/// A file name as the web UI's `sanitizeFilename` makes it: runs of anything but letters,
/// digits, `-`, `_` and `.` become one `-`.
pub fn sanitize_resource_file_name(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    let src = if trimmed.is_empty() { fallback } else { trimmed };
    let mut out = String::with_capacity(src.len());
    let mut in_run = false;

    for c in src.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
            out.push(c);
            in_run = false;
        } else if !in_run {
            out.push('-');
            in_run = true;
        }
    }

    out
}

/// A licence id in its usual spelling ("CC BY" → "cc-by", "cco" → "cc0"), or "".
pub fn normalise_licence_id(raw: &str) -> String {
    let mut value = String::new();
    let mut in_run = false;

    for c in raw.trim().to_lowercase().chars() {
        if c.is_whitespace() || c == '_' {
            if !in_run {
                value.push('-');
            }

            in_run = true;
        } else {
            value.push(c);
            in_run = false;
        }
    }

    if value == "cco" || value == "cc-0" {
        "cc0".into()
    } else {
        value
    }
}

fn creative_commons_url(licence: &str) -> Option<&'static str> {
    app_config::CREATIVE_COMMONS
        .iter()
        .find(|(id, _)| *id == licence)
        .map(|(_, url)| *url)
}

/// The models of a tone as far as they have come, and in how many answers.
#[derive(Clone, Debug, Default)]
pub struct T3kModelsWanted {
    pub models: Vec<Tone3000Model>,
    pub answers: usize,
}

/// What a look-up of one file at TONE3000 was answered.
#[derive(Clone, Debug)]
pub enum T3kLookup {
    /// The models with its content, each with its tone's id.
    Models(Vec<(Tone3000Model, String)>),
    /// The tone; none when it is private or gone.
    Tone(Option<Box<Tone3000Tone>>),
    Failed(String),
}

/// The `importRemoteResource` request for one TONE3000 model, shaped as the web UI's import
/// (`tone3000SingleFileEntry` + `tone3000ResourceMetadata`): named "Tone - Model", filed under
/// `gear/tone` in the library folder, with the tone's licence, creator, source page, image and
/// group recorded, so the library groups it with the tone's other models and can fetch it again.
/// The engine downloads `url` itself.
pub fn tone3000_import_request(
    tone: &Tone3000Tone,
    model: &Tone3000Model,
    resource_type: &str,
    request_id: &str,
) -> serde_json::Value {
    let model_name = if model.name.trim().is_empty() {
        model.id.as_str()
    } else {
        model.name.as_str()
    };
    let extension = if resource_type == "ir" { ".wav" } else { ".nam" };
    let file_name = {
        let base = sanitize_resource_file_name(model_name, "resource");

        if base.to_lowercase().ends_with(extension) {
            base
        } else {
            format!("{base}{extension}")
        }
    };
    let gear = tone.gear.trim();
    let category = if gear.is_empty() { tone.category.as_str() } else { gear };
    let subfolder = format!(
        "{}/{}",
        sanitize_resource_file_name(if gear.is_empty() { "other" } else { gear }, "resource"),
        sanitize_resource_file_name(&tone.title, "tone"),
    );
    let source_url = format!("{}{}", app_config::LINK_TONE3000_TONES, tone.id);
    let licence = normalise_licence_id(&tone.license);

    let capture_scope = match gear {
        "amp" => "amp",
        "amp-cab" | "full-rig" => "amp+cab",
        "pedal" => "pedal",
        "outboard" => "outboard",
        "cab" => "cab",
        "space" => "room",
        _ => "",
    };

    let mut metadata = serde_json::Map::new();
    let mut put = |k: &str, v: &str| {
        metadata.insert(k.to_string(), serde_json::Value::String(v.to_string()));
    };
    put("provider", "tone3000");
    put("providerKey", &model.id);

    if !licence.is_empty() {
        put("licence", &licence);

        if let Some(url) = creative_commons_url(&licence) {
            put("licenceUrl", url);
        }
    }

    if !tone.creator.trim().is_empty() {
        put("creatorName", &tone.creator);
    }

    put("sourceUrl", &source_url);

    if !capture_scope.is_empty() {
        put("captureScope", capture_scope);
    }

    put("tone3000Category", gear);
    put("toneId", &tone.id);
    put("toneTitle", &tone.title);
    put("groupId", &tone.id);
    put("groupName", &tone.title);
    put("gear", gear);
    put("modelId", &model.id);
    put("modelName", &model.name);

    if !model.download_url.is_empty() {
        put("modelUrl", &model.download_url);
    }

    put("imageUrl", &tone.thumbnail_url);
    put("architectureVersion", &model.architecture);
    let title = tone.title.trim();
    serde_json::json!({
        "requestId": request_id,
        "provider": "tone3000",
        "resourceType": resource_type,
        "resourceId": format!("tone3000:{}", model.id),
        "url": model.download_url,
        "name": if title.is_empty() { model_name.to_string() } else { format!("{title} - {model_name}") },
        "description": tone.description,
        "category": category,
        "subfolder": subfolder,
        "fileName": file_name,
        "source": "tone3000",
        "sourceId": model.id,
        "metadata": serde_json::Value::Object(metadata),
    })
}

/// Metadata-only import descriptor for `previewRemoteResource.keepAs` so closing the editor
/// while auditioning a TONE3000 capture promotes it cleanly into the library.
pub fn tone3000_preview_keep_as(tone: &Tone3000Tone, model: &Tone3000Model, resource_type: &str) -> serde_json::Value {
    let mut v = tone3000_import_request(tone, model, resource_type, "");

    if let Some(obj) = v.as_object_mut() {
        obj.remove("requestId");
        obj.remove("url");
    }

    v
}

/// The model and IR references anywhere in a preset's raw JSON (its graph and every scene's) whose
/// library entry, or its file, is gone and that no other library copy matches by source. Once each
/// by type and id. References by file path alone are left out: the UI cannot tell if the file is there.
pub fn find_missing_resources(
    raw: &serde_json::Value,
    resources: &HashMap<String, Vec<crate::model::LibraryResource>>,
) -> Vec<MissingResource> {
    fn walk(v: &serde_json::Value, out: &mut Vec<serde_json::Value>) {
        match v {
            serde_json::Value::Object(o) => {
                if o.contains_key("resourceId") && (o.contains_key("resourceType") || o.contains_key("type")) {
                    out.push(v.clone());
                }

                for c in o.values() {
                    walk(c, out);
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|c| walk(c, out)),
            _ => {}
        }
    }
    let mut refs = Vec::new();
    walk(raw, &mut refs);
    let mut out: Vec<MissingResource> = Vec::new();

    for r in &refs {
        let rtype = {
            let t = json_text(Some(r), "resourceType");

            if t.is_empty() { json_text(Some(r), "type") } else { t }
        };
        let id = json_text(Some(r), "resourceId");

        if (rtype != "nam" && rtype != "ir") || id.is_empty() || !json_text(Some(r), "filePath").is_empty() {
            continue;
        }

        let list = resources.get(&rtype).map(|v| v.as_slice()).unwrap_or(&[]);
        // As ClientState::find_library_resource: an exact id, else its "__" suffix alias.
        let existing = list.iter().find(|x| x.id == id).or_else(|| {
            id.rfind("__").and_then(|i| {
                let suffix = &id[i + 2..];
                let tail = format!("__{suffix}");
                list.iter().find(|x| x.id == suffix || x.id.ends_with(&tail))
            })
        });

        if existing.is_some_and(|x| !x.file_missing) {
            continue;
        }

        let source = r.get("source");
        let provider = json_text(source, "provider");
        let provider_key = json_text(source, "providerKey");
        let hash = {
            let h = json_text(source, "contentHash");

            if h.is_empty() { json_text(source, "hash") } else { h }
        };
        let matched = list.iter().filter(|x| !x.file_missing).any(|x| {
            (!provider.is_empty()
                && !provider_key.is_empty()
                && x.provider == provider
                && x.provider_key == provider_key)
                || (!hash.is_empty() && x.content_hash == hash)
        });

        if matched {
            continue;
        }

        let name = {
            let n = json_text(source, "name");

            if !n.is_empty() {
                n
            } else {
                existing.map(|x| x.name.clone()).unwrap_or_else(|| id.clone())
            }
        };
        let found = MissingResource {
            resource_type: rtype,
            name,
            provider,
            model_id: {
                let m = json_text(source, "modelId");

                if m.is_empty() { provider_key.clone() } else { m }
            },
            provider_key,
            tone_id: json_text(source, "toneId"),
            category: json_text(source, "category"),
            creator: json_text(source, "creatorName"),
            id,
        };

        // A scene may name the model without its source: take each detail from whichever copy has it.
        if let Some(prev) = out
            .iter_mut()
            .find(|m| m.resource_type == found.resource_type && m.id == found.id)
        {
            if prev.name == prev.id {
                prev.name = found.name;
            }

            for (dst, src) in [
                (&mut prev.provider, found.provider),
                (&mut prev.provider_key, found.provider_key),
                (&mut prev.tone_id, found.tone_id),
                (&mut prev.model_id, found.model_id),
                (&mut prev.category, found.category),
                (&mut prev.creator, found.creator),
            ] {
                if dst.is_empty() {
                    *dst = src;
                }
            }
        } else {
            out.push(found);
        }
    }

    out
}

// ── Resource slot categories (WebView resourceContext.ts + resourceBrowser/helpers.ts) ──

/// Whether an IR Cabinet sits up- or downstream of `node_id`: a NAM Amp then plays as an amp, not a full rig.
pub fn has_cab_ir_in_same_path(graph: &crate::model::SignalGraph, node_id: &str) -> bool {
    if graph.find_node(node_id).is_none() {
        return false;
    }

    let is_cab = |id: &str| {
        graph
            .find_node(id)
            .is_some_and(|n| n.node_type.eq_ignore_ascii_case(crate::model::GUID_IR_CAB))
    };

    for downstream in [true, false] {
        let mut seen: HashSet<&str> = HashSet::from([node_id]);
        let mut queue: Vec<&str> = vec![node_id];

        while let Some(cur) = queue.pop() {
            for e in &graph.edges {
                let (from, to) = if downstream { (&e.from, &e.to) } else { (&e.to, &e.from) };

                if from == cur && seen.insert(to.as_str()) {
                    if is_cab(to) {
                        return true;
                    }

                    queue.push(to.as_str());
                }
            }
        }
    }

    false
}

/// The library category a resource slot browses and steps through: "pedal", "amp" or "full-rig"
/// for NAM nodes, "cab" or "reverb" for IR slots; None where any resource fits.
pub fn resource_slot_category_hint(
    graph: &crate::model::SignalGraph,
    node: &crate::model::GraphNode,
    node_category: &str,
    resource_type: &str,
) -> Option<&'static str> {
    if resource_type == "nam" {
        if node.node_type.eq_ignore_ascii_case(crate::model::GUID_NAM_PEDAL) {
            return Some("pedal");
        }

        if node.node_type.eq_ignore_ascii_case(crate::model::GUID_NAM_AMP) {
            return Some(if has_cab_ir_in_same_path(graph, &node.id) {
                "amp"
            } else {
                "full-rig"
            });
        }

        return None;
    }

    if resource_type == "ir" {
        return match node_category.to_ascii_lowercase().as_str() {
            "reverb" => Some("reverb"),
            "cab" => Some("cab"),
            _ => None,
        };
    }

    None
}

/// Whether a resource's category answers a slot's hint, by the WebView's fuzzy rules.
pub fn category_matches_hint(category: &str, hint: &str) -> bool {
    let c = category.trim().to_ascii_lowercase();
    let h = if hint.eq_ignore_ascii_case("ir") {
        "cab".to_string()
    } else {
        hint.trim().to_ascii_lowercase()
    };

    if c.is_empty() || h.is_empty() {
        return false;
    }

    c == h
        || match h.as_str() {
            "pedal" => c.contains("pedal"),
            "full-rig" => c.contains("full-rig") || c.contains("full rig") || c.contains("fullrig"),
            "amp" => c.contains("amp") && !c.contains("full"),
            "cab" => c.contains("cab"),
            "reverb" => c.contains("reverb"),
            _ => false,
        }
}

/// The category a slot opens on: its hint, unless the loaded resource sits in another category,
/// which then wins so the loaded item stays in view. "all" when nothing matches.
pub fn resource_slot_category(list: &[crate::model::LibraryResource], hint: Option<&str>, current_id: &str) -> String {
    let Some(hint) = hint else { return "all".to_string() };
    let current_cat = list
        .iter()
        .find(|r| r.id == current_id)
        .map(|r| r.category.trim())
        .unwrap_or("");

    if !current_cat.is_empty() && !category_matches_hint(current_cat, hint) {
        return current_cat.to_string();
    }

    if list.iter().any(|r| category_matches_hint(&r.category, hint)) {
        hint.to_string()
    } else {
        "all".to_string()
    }
}

/// Whether `r` is in the picker category `cat` ("all", a hint, or an exact category name).
pub fn in_resource_category(r: &crate::model::LibraryResource, cat: &str) -> bool {
    cat.is_empty()
        || cat == "all"
        || r.category.trim().eq_ignore_ascii_case(cat)
        || category_matches_hint(&r.category, cat)
}

/// The resources prev/next step through on a slot: its category's, or every one if that is empty.
pub fn resource_slot_nav_list<'a>(
    list: &'a [crate::model::LibraryResource],
    hint: Option<&str>,
    current_id: &str,
) -> Vec<&'a crate::model::LibraryResource> {
    let cat = resource_slot_category(list, hint, current_id);
    let filtered: Vec<_> = list.iter().filter(|r| in_resource_category(r, &cat)).collect();

    if filtered.is_empty() {
        list.iter().collect()
    } else {
        filtered
    }
}

#[derive(Clone, Debug, Default)]
pub struct InstalledToneSharing {
    pub item_ids: HashSet<String>,
    pub pack_ids: HashSet<String>,
}

const INSTALLED_ITEM_PREFIX: &str = "tone-sharing-api:item:";

impl InstalledToneSharing {
    pub fn build(installed_packs: Option<&serde_json::Value>, presets: &[crate::model::PresetSummary]) -> Self {
        let mut out = Self::default();

        for record in installed_packs.and_then(|v| v.as_array()).into_iter().flatten() {
            let pack_id = record
                .get("packId")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .unwrap_or("");

            if !pack_id.is_empty() {
                out.pack_ids.insert(pack_id.to_string());
            }

            // A pack's presets, each to the item it is.
            let items = record.get("presetItems").and_then(|x| x.as_object());
            let items = items.into_iter().flat_map(|m| m.values()).filter_map(|v| v.as_str());
            out.item_ids
                .extend(items.map(str::trim).filter(|x| !x.is_empty()).map(String::from));

            let id = record.get("id").and_then(|x| x.as_str()).unwrap_or("");

            if record.get("source").and_then(|x| x.as_str()) == Some("toneSharingApi")
                && let Some(item_id) = id
                    .strip_prefix(INSTALLED_ITEM_PREFIX)
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
            {
                out.item_ids.insert(item_id.to_string());
            }
        }

        for preset in presets {
            if !preset.tone_sharing_item_id.is_empty() {
                out.item_ids.insert(preset.tone_sharing_item_id.clone());
            }

            if !preset.tone_sharing_pack_id.is_empty() {
                out.pack_ids.insert(preset.tone_sharing_pack_id.clone());
            }
        }

        out
    }

    /// Whether a feed entry (kind "pack", else an item) is installed.
    pub fn contains(&self, kind: &str, id: &str) -> bool {
        if kind.eq_ignore_ascii_case("pack") {
            self.pack_ids.contains(id)
        } else {
            self.item_ids.contains(id)
        }
    }
}
