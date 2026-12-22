use super::*;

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
    pub(super) badge: Option<&'static str>,
    pub(super) icon_name: String,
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
        let accent = s.assets.presentation.category_colour(&cat);
        let icon_name = s.assets.presentation.icon_for(&eff.effect_type, &cat);
        let badge = if eff.requires_resource {
            if eff.resource_type.eq_ignore_ascii_case("nam") {
                Some("NAM")
            } else if eff.resource_type.eq_ignore_ascii_case("ir") {
                Some(tr("common.ir"))
            } else {
                Some(tr_upper("common.file2"))
            }
        } else {
            None
        };
        let item_key = fx_item_key(&eff.effect_type, "", "");
        entries.push(FxPickerEntry {
            key_id: format!("cat/{}", eff.effect_type),
            effect_type: eff.effect_type.clone(),
            blend_id: String::new(),
            custom_effect_id: String::new(),
            name: eff.name.clone(),
            subtitle: cat.to_uppercase(),
            category: cat,
            description: eff.description.clone(),
            badge,
            icon_name,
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
                subtitle: tr("common.namBlend").to_string(),
                category: cat,
                description: tr_args("common.namBlend2", &[("category", &blend.category)]),
                badge: Some("NAM"),
                icon_name: "fx-amp".to_string(),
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
                subtitle: tr("effects.customWasm").to_string(),
                category: cat,
                description: tr_args("effects.customWasm2", &[("description", &ce.description)]),
                badge: None,
                icon_name: "ui-effect".to_string(),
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
    let comp_accent = s.assets.presentation.category_colour("composite");

    for comp in &s.client.ext.composites {
        if creates_cycle(&comp.id) {
            continue;
        }

        let ctype = format!("composite:{}", comp.id);

        if s.client.catalog.iter().any(|e| e.effect_type == ctype) {
            continue;
        }

        let item_key = fx_item_key(&ctype, "", "");
        entries.push(FxPickerEntry {
            key_id: format!("comp/{}", comp.id),
            effect_type: ctype.clone(),
            blend_id: String::new(),
            custom_effect_id: String::new(),
            name: comp.name.clone(),
            subtitle: tr_upper("common.composite3").to_string(),
            category: "composite".to_string(),
            description: tr_args("common.composite", &[("name", &comp.description)]),
            badge: None,
            icon_name: "ui-layout".to_string(),
            accent: comp_accent,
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
        for (i, e) in entries.iter().enumerate() {
            if s.picker_category != "all" && e.category != s.picker_category {
                continue;
            }

            visible.push(i);
        }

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

/// Picks the first visible FX Library item (used when pressing Enter in the FX Library).
pub fn pick_first_effect_picker_item(s: &mut AppState) -> bool {
    let Some(target) = s.effect_picker.clone() else {
        return false;
    };
    let entries = collect_fx_picker_entries(s);
    let visible = filter_fx_picker_entries(s, &entries);
    let Some(&first_idx) = visible.first() else {
        return false;
    };
    apply_fx_picker_entry(s, &target, &entries[first_idx]);
    true
}
