use super::*;

pub(super) const FX_SEARCH_KEY: &str = "fxp/search";

#[derive(Clone)]
pub(crate) enum FxPickerKind {
    Catalog {
        effect_type: String,
    },
    Blend {
        blend_id: String,
        name: String,
        blend_category: String,
    },
    CustomWasm {
        id: String,
        name: String,
        category: String,
        mod_type: String,
        mod_id: String,
        default_params: serde_json::Map<String, serde_json::Value>,
    },
    Composite {
        name: String,
        ctype: String,
    },
}

/// The mark on an effect that needs a file, or that the user made.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FxBadge {
    Requires(String),
    Blend,
    Custom,
    Composite,
}

#[derive(Clone)]
pub(crate) struct FxPickerEntry {
    pub(super) key_id: String,
    pub(super) effect_type: String,
    pub(super) blend_id: String,
    pub(super) custom_effect_id: String,
    pub(super) name: String,
    pub(super) category: String,
    pub(super) subtitle: String,
    pub(super) description: String,
    pub(super) badge: Option<FxBadge>,
    pub(super) icon_name: String,
    /// A layout's picture, shown instead of the icon: what to cache it under, and its data URL.
    pub(super) picture: Option<(String, String)>,
    pub(super) accent: Color,
    pub(super) item_key: String,
    pub(super) kind: FxPickerKind,
}

pub(super) fn composite_depends_on(
    composites: &[crate::model_ext::CompositeDefinition],
    composite_id: &str,
    target_id: &str,
    visited: &mut HashSet<String>,
) -> bool {
    if composite_id == target_id {
        return true;
    }

    if !visited.insert(composite_id.to_string()) {
        return false;
    }

    let Some(def) = composites.iter().find(|c| c.id == composite_id) else {
        return false;
    };

    for child in &def.child_composite_ids {
        if composite_depends_on(composites, child, target_id, visited) {
            return true;
        }
    }

    false
}

/// A category's name as the FX library writes it (`categoryDisplayName`).
pub(super) fn fx_category_name(s: &AppState, category: &str) -> String {
    match s.assets.presentation.categories.get(category) {
        _ if category == "channel" => tr("common.channelStrip").to_string(),
        Some(c) => tr_text(&c.name).to_string(),
        None => category.to_string(),
    }
}

/// An effect's own icon, else the plain one: not its category's (`getFxEffectIcon`).
pub(super) fn fx_effect_icon(s: &AppState, effect_type: &str) -> String {
    let presentation = &s.assets.presentation;
    let guid = canonical_effect_type(effect_type).to_lowercase();
    presentation
        .effects_by_guid
        .get(&guid)
        .map(|e| e.icon.clone())
        .filter(|icon| !icon.is_empty())
        .unwrap_or_else(|| presentation.default_icon.clone())
}

fn layout_picture(s: &AppState, effect_type: &str, blend_id: &str) -> Option<(String, String)> {
    let lib = &s.client.ext.layout_library;
    let effect = effect_type.to_lowercase();
    let own = (!blend_id.is_empty()).then(|| format!("{effect}::{}", blend_id.to_lowercase()));
    let entry = own.into_iter().chain([effect]).find_map(|key| {
        let default = lib.defaults.get(&key)?;
        lib.by_effect_type.get(&key)?.iter().find(|e| e.layout_id == *default)
    })?;
    let url = &entry.layout.thumbnail_data_url;
    (!url.is_empty()).then(|| (entry.layout_id.clone(), url.clone()))
}

/// The category a composite is listed with the name, icon and colour of.
fn composite_category(s: &AppState, composite_type: &str, own: &str) -> String {
    let id = composite_type.trim_start_matches("composite:");
    let saved = s.client.ext.composites.iter().find(|c| c.id == id);
    let category = saved
        .map(|c| c.category.as_str())
        .filter(|c| !c.is_empty())
        .unwrap_or(own);

    if category.is_empty() || category == "composite" {
        "channel".to_string()
    } else {
        category.to_string()
    }
}

/// The categories that have something in them, by name.
pub(super) fn fx_categories(s: &AppState, entries: &[FxPickerEntry]) -> Vec<(String, String, usize)> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();

    for entry in entries {
        *counts.entry(entry.category.as_str()).or_default() += 1;
    }

    let mut out: Vec<_> = counts
        .into_iter()
        .map(|(id, n)| (id.to_string(), fx_category_name(s, id), n))
        .collect();
    out.sort_by(|a, b| compare_names(&a.1, &b.1));
    out
}

/// The open tab. One whose category has nothing in it now gives way to the first that has.
pub(super) fn open_fx_tab(s: &AppState, entries: &[FxPickerEntry]) -> String {
    let tab = &s.picker_category;

    if matches!(tab.as_str(), "favorites" | "recent") || entries.iter().any(|e| e.category == *tab) {
        return tab.clone();
    }

    fx_categories(s, entries)
        .into_iter()
        .next()
        .map(|c| c.0)
        .unwrap_or_default()
}

pub(super) fn collect_fx_picker_entries(s: &AppState) -> Vec<FxPickerEntry> {
    let allow_custom_fx = s.client.ext.feature_enabled("customEffects");
    let allow_experimental = s.client.ext.feature_enabled("experimentalEffects");
    let allow_pickup_match = s.client.ext.feature_enabled("pickupMatch");
    let allow_blends = s.client.ext.feature_enabled("blendTools");
    let editing_comp_id = if s.client.ext.composite_edit.active {
        s.client.ext.composite_edit.composite_id.as_str()
    } else {
        ""
    };
    let is_experimental = |et: &str| {
        et.eq_ignore_ascii_case(GUID_EQ_PITCH_TRACKING)
            || et.eq_ignore_ascii_case(GUID_TRANSPOSE_STFT)
            || et.eq_ignore_ascii_case(GUID_TRANSPOSE_HYBRID)
    };
    let creates_cycle = |cid: &str| {
        !editing_comp_id.is_empty()
            && composite_depends_on(&s.client.ext.composites, cid, editing_comp_id, &mut HashSet::new())
    };

    let mut entries = Vec::new();

    for eff in &s.client.catalog {
        if eff.catalog_hidden || is_mixer_type(&eff.effect_type) {
            continue;
        }

        // Raw NAM Blend is represented through saved blend definitions below (WebView catalog.ts).
        if eff.effect_type.eq_ignore_ascii_case(GUID_AMP_NAM_BLEND) {
            continue;
        }

        if eff.effect_type.eq_ignore_ascii_case(GUID_WASM_HOST) && !allow_custom_fx {
            continue;
        }

        if eff
            .effect_type
            .eq_ignore_ascii_case(crate::app_config::effect_guids::PICKUP_MATCH)
            && !allow_pickup_match
        {
            continue;
        }

        if !allow_experimental && is_experimental(&eff.effect_type) {
            continue;
        }

        if let Some(cid) = eff.effect_type.strip_prefix("composite:")
            && creates_cycle(cid)
        {
            continue;
        }

        let cat = if eff.effect_type.starts_with("composite:") {
            "composite".to_string()
        } else {
            s.assets.presentation.alias_category(&eff.category)
        };
        let composite = eff.effect_type.starts_with("composite:");
        let shown = if composite {
            composite_category(s, &eff.effect_type, &eff.category)
        } else {
            cat.clone()
        };
        let accent = s.assets.presentation.category_colour(&shown);
        let icon_name = if composite {
            s.assets.presentation.icon_for("", &shown)
        } else {
            fx_effect_icon(s, &eff.effect_type)
        };
        let badge = if composite {
            Some(FxBadge::Composite)
        } else {
            eff.requires_resource
                .then(|| FxBadge::Requires(eff.resource_type.clone()))
        };
        let item_key = fx_item_key(&eff.effect_type, "", "");
        entries.push(FxPickerEntry {
            key_id: format!("cat/{}", eff.effect_type),
            effect_type: eff.effect_type.clone(),
            blend_id: String::new(),
            custom_effect_id: String::new(),
            name: eff.name.clone(),
            subtitle: fx_category_name(s, &shown),
            category: cat,
            description: eff.description.clone(),
            badge,
            icon_name,
            picture: layout_picture(s, &eff.effect_type, ""),
            accent,
            item_key,
            kind: FxPickerKind::Catalog {
                effect_type: eff.effect_type.clone(),
            },
        });
    }

    // Saved NAM Blends (categorized through blendCategories / defaultBlendCategory)
    if allow_blends || !s.client.ext.blends.is_empty() {
        for blend in &s.client.ext.blends {
            let cat = s.assets.presentation.blend_category(&blend.category);
            let accent = s.assets.presentation.category_colour(&cat);
            let item_key = fx_item_key(GUID_AMP_NAM_BLEND, &blend.id, "");
            let bcat = if blend.category.is_empty() {
                "amp".to_string()
            } else {
                blend.category.clone()
            };
            entries.push(FxPickerEntry {
                key_id: format!("blend/{}", blend.id),
                effect_type: GUID_AMP_NAM_BLEND.to_string(),
                blend_id: blend.id.clone(),
                custom_effect_id: String::new(),
                name: if blend.name.is_empty() {
                    tr("common.customBlend").to_string()
                } else {
                    blend.name.clone()
                },
                subtitle: fx_category_name(s, &cat),
                category: cat,
                description: tr_args("common.namBlend2", &[("category", &blend.category)]),
                badge: Some(FxBadge::Blend),
                icon_name: fx_effect_icon(s, GUID_AMP_NAM_BLEND),
                picture: layout_picture(s, GUID_AMP_NAM_BLEND, &blend.id),
                accent,
                item_key,
                kind: FxPickerKind::Blend {
                    blend_id: blend.id.clone(),
                    name: blend.name.clone(),
                    blend_category: bcat,
                },
            });
        }
    }

    // Saved Custom WASM Effects
    if allow_custom_fx {
        for ce in &s.client.ext.custom_effects {
            let raw_cat = if ce.category.is_empty() {
                "utility"
            } else {
                ce.category.as_str()
            };
            let cat = s.assets.presentation.alias_category(raw_cat);
            let accent = s.assets.presentation.category_colour(&cat);
            let item_key = fx_item_key(GUID_WASM_HOST, "", &ce.id);
            entries.push(FxPickerEntry {
                key_id: format!("wasm/{}", ce.id),
                effect_type: GUID_WASM_HOST.to_string(),
                blend_id: String::new(),
                custom_effect_id: ce.id.clone(),
                name: if ce.name.is_empty() {
                    tr("common.customEffect").to_string()
                } else {
                    ce.name.clone()
                },
                subtitle: fx_category_name(s, &cat),
                category: cat,
                description: tr_args("effects.customWasm2", &[("description", &ce.description)]),
                badge: Some(FxBadge::Custom),
                icon_name: fx_effect_icon(s, GUID_WASM_HOST),
                picture: layout_picture(s, GUID_WASM_HOST, "").or_else(|| {
                    let own = &ce.thumbnail_data_url;
                    (!own.is_empty()).then(|| (ce.id.clone(), own.clone()))
                }),
                accent,
                item_key,
                kind: FxPickerKind::CustomWasm {
                    id: ce.id.clone(),
                    name: ce.name.clone(),
                    category: raw_cat.to_string(),
                    mod_type: if ce.module_resource_type.is_empty() {
                        "wasm".to_string()
                    } else {
                        ce.module_resource_type.clone()
                    },
                    mod_id: ce.wasm_resource_id.clone(),
                    default_params: ce.default_params.clone(),
                },
            });
        }
    }

    // Extra user-created Composite Effects not already registered in `catalog`
    for comp in &s.client.ext.composites {
        if creates_cycle(&comp.id) {
            continue;
        }

        let ctype = format!("composite:{}", comp.id);

        if s.client.catalog.iter().any(|e| e.effect_type == ctype) {
            continue;
        }

        let item_key = fx_item_key(&ctype, "", "");
        let shown = composite_category(s, &ctype, "");
        entries.push(FxPickerEntry {
            key_id: format!("comp/{}", comp.id),
            effect_type: ctype.clone(),
            blend_id: String::new(),
            custom_effect_id: String::new(),
            name: comp.name.clone(),
            subtitle: fx_category_name(s, &shown),
            category: "composite".to_string(),
            description: tr_args("common.composite", &[("name", &comp.description)]),
            badge: Some(FxBadge::Composite),
            icon_name: s.assets.presentation.icon_for("", &shown),
            picture: layout_picture(s, &ctype, ""),
            accent: s.assets.presentation.category_colour(&shown),
            item_key,
            kind: FxPickerKind::Composite {
                name: comp.name.clone(),
                ctype,
            },
        });
    }

    entries
}

pub(super) fn filter_fx_picker_entries(s: &AppState, entries: &[FxPickerEntry]) -> Vec<usize> {
    let query = s.picker_search.text.trim().to_lowercase();
    let mut visible: Vec<usize> = Vec::new();

    if !query.is_empty() {
        for (i, e) in entries.iter().enumerate() {
            if e.name.to_lowercase().contains(&query)
                || e.category.to_lowercase().contains(&query)
                || e.effect_type.to_lowercase().contains(&query)
                || e.description.to_lowercase().contains(&query)
                || e.subtitle.to_lowercase().contains(&query)
            {
                visible.push(i);
            }
        }

        visible.sort_by(|&a, &b| compare_names(&entries[a].name, &entries[b].name));
    } else if s.picker_category == "recent" {
        for rk in &s.client.ext.fx_recents {
            if let Some(idx) = entries.iter().position(|e| e.item_key == *rk)
                && !visible.contains(&idx)
            {
                visible.push(idx);
            }
        }
    } else if s.picker_category == "favorites" {
        for (i, e) in entries.iter().enumerate() {
            if s.client.ext.fx_favorites.iter().any(|f| f == &e.item_key) {
                visible.push(i);
            }
        }

        visible.sort_by(|&a, &b| compare_names(&entries[a].name, &entries[b].name));
    } else {
        let tab = open_fx_tab(s, entries);
        visible.extend((0..entries.len()).filter(|&i| entries[i].category == tab));

        visible.sort_by(|&a, &b| compare_names(&entries[a].name, &entries[b].name));
    }

    visible
}

pub(super) fn apply_fx_picker_entry(s: &mut AppState, target: &PickerTarget, entry: &FxPickerEntry) {
    apply_fx_picker_entry_keep_open(s, target, entry);
    s.effect_picker = None;
}

pub(crate) fn apply_fx_picker_entry_keep_open(s: &mut AppState, target: &PickerTarget, entry: &FxPickerEntry) {
    // Replacing a node with its own effect type is a no-op (WebView parity: do not reset params).
    if let (PickerTarget::ReplaceNode(nid), FxPickerKind::Catalog { effect_type }) = (target, &entry.kind)
        && s.client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(nid))
            .is_some_and(|n| n.node_type == *effect_type)
    {
        return;
    }

    // Snapshot existing node IDs so the newly inserted node is auto-selected once the engine replies.
    if matches!(target, PickerTarget::AppendEnd | PickerTarget::InsertOnEdge(_))
        && let Some(p) = &s.client.active_preset
    {
        s.pending_select_new_node = Some(p.graph.nodes.iter().map(|n| n.id.clone()).collect());
    }

    s.proto.record_fx_recent(&mut s.client, &entry.item_key);

    match &entry.kind {
        FxPickerKind::Catalog { effect_type } => match target {
            PickerTarget::AppendEnd => s.proto.add_node_end(&mut s.client, effect_type),
            PickerTarget::InsertOnEdge(edge) => s.proto.add_node_on_edge(&mut s.client, effect_type, edge),
            PickerTarget::ReplaceNode(nid) => s.proto.replace_node(&mut s.client, nid, effect_type),
        },
        FxPickerKind::Blend {
            blend_id,
            name,
            blend_category,
        } => {
            let opts = serde_json::json!({
                "config": { "blendId": blend_id },
                "label": name,
                "category": blend_category,
            });

            match target {
                PickerTarget::AppendEnd => s.proto.add_node_end_with(&mut s.client, GUID_AMP_NAM_BLEND, &opts),
                PickerTarget::InsertOnEdge(edge) => {
                    s.proto
                        .add_node_on_edge_with(&mut s.client, GUID_AMP_NAM_BLEND, edge, &opts)
                }
                PickerTarget::ReplaceNode(nid) => {
                    s.proto.replace_node_with(&mut s.client, nid, GUID_AMP_NAM_BLEND, &opts)
                }
            }

            s.client.set_toast(tr_args("effects.addedNamBlend", &[("name", &name)]));
        }
        FxPickerKind::CustomWasm {
            id,
            name,
            category,
            mod_type,
            mod_id,
            default_params,
        } => {
            let mut opts = serde_json::json!({
                "config": { "customEffectId": id },
                "label": name,
                "category": category,
                "resources": [{ "resourceType": mod_type, "resourceId": mod_id }],
            });

            if !default_params.is_empty() {
                opts["params"] = serde_json::Value::Object(default_params.clone());
            }

            match target {
                PickerTarget::AppendEnd => s.proto.add_node_end_with(&mut s.client, GUID_WASM_HOST, &opts),
                PickerTarget::InsertOnEdge(edge) => {
                    s.proto
                        .add_node_on_edge_with(&mut s.client, GUID_WASM_HOST, edge, &opts)
                }
                PickerTarget::ReplaceNode(nid) => s.proto.replace_node_with(&mut s.client, nid, GUID_WASM_HOST, &opts),
            }

            s.client
                .set_toast(tr_args("effects.addedCustomEffect", &[("name", &name)]));
        }
        FxPickerKind::Composite { name, ctype } => {
            match target {
                PickerTarget::AppendEnd => s.proto.add_node_end(&mut s.client, ctype),
                PickerTarget::InsertOnEdge(edge) => s.proto.add_node_on_edge(&mut s.client, ctype, edge),
                PickerTarget::ReplaceNode(nid) => s.proto.replace_node(&mut s.client, nid, ctype),
            }

            s.client
                .set_toast(tr_args("effects.addedComposite", &[("name", &name)]));
        }
    }
}

/// Enter in the search field: takes the first match, or nothing when nothing is searched for.
pub fn pick_first_effect_picker_item(s: &mut AppState) -> bool {
    let Some(target) = s.effect_picker.clone() else {
        return false;
    };

    if s.picker_search.text.trim().is_empty() {
        return false;
    }

    let entries = collect_fx_picker_entries(s);
    let visible = filter_fx_picker_entries(s, &entries);
    let Some(&first_idx) = visible.first() else {
        return false;
    };
    apply_fx_picker_entry(s, &target, &entries[first_idx]);
    true
}

/// Up and Down step through the effects, from the search field and back to it.
pub fn step_fx_picker_focus(s: &AppState, step: i32, tx: &mut rune::Tx) -> bool {
    let Some(focused) = tx.focused().filter(|_| s.effect_picker.is_some()) else {
        return false;
    };
    let entries = collect_fx_picker_entries(s);
    let keys: Vec<String> = filter_fx_picker_entries(s, &entries)
        .into_iter()
        .map(|i| format!("fxp/card/{}", entries[i].key_id))
        .collect();

    let next = match keys.iter().position(|k| k == focused) {
        Some(at) => at as i32 + step,
        None if focused == FX_SEARCH_KEY && step > 0 => 0,
        None => return false,
    };

    if next < 0 {
        tx.focus(FX_SEARCH_KEY, true);
    } else if let Some(key) = keys.get(next as usize) {
        tx.scroll_into_view(key.clone());
        tx.focus(key.clone(), true);
    }

    true
}
