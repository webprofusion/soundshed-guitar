use super::*;

/// Decode named, decimal (`&#NNN;`), and hexadecimal (`&#xHHH;`) HTML entities.
pub fn decode_html_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(semi_rel) = raw[i + 1..].find(';')
            && semi_rel <= 12
        {
            let ent = &raw[i + 1..i + 1 + semi_rel];

            let decoded = match ent {
                "amp" => Some("&".to_string()),
                "quot" => Some("\"".to_string()),
                "apos" => Some("'".to_string()),
                "lt" => Some("<".to_string()),
                "gt" => Some(">".to_string()),
                "nbsp" => Some(" ".to_string()),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string()),
                _ if ent.starts_with('#') => ent[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string()),
                _ => None,
            };

            if let Some(s) = decoded {
                out.push_str(&s);
                i += 2 + semi_rel;
                continue;
            }
        }

        let Some(ch) = raw[i..].chars().next() else {
            break;
        };
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

pub(super) fn sync_settings_to_ext(settings: &serde_json::Map<String, Value>, state: &mut ClientState) {
    if let Some(pc) = settings
        .get(app_config::PERFORMANCE_PADS_PAD_COUNT)
        .and_then(|v| v.as_u64())
        && matches!(pc, 4 | 6 | 8)
    {
        state.ext.setlists.pad_count = pc as usize;
    }

    if let Some(pm) = settings.get(app_config::PERFORMANCE_PADS_MODE).and_then(|v| v.as_str()) {
        state.ext.setlists.effects_mode = pm == "effects" && state.ext.feature_enabled("effectsPerformancePads");
    }

    if let Some(assign) = settings
        .get(app_config::PERFORMANCE_PADS_ASSIGNMENTS)
        .and_then(|v| v.as_object())
    {
        let mut parsed = std::collections::HashMap::new();

        for (pid, arr_v) in assign {
            if let Some(arr) = arr_v.as_array() {
                let mut list: Vec<EffectPadAssignment> = arr
                    .iter()
                    .filter_map(|av| {
                        Some(EffectPadAssignment {
                            pad_index: av.get("padIndex").and_then(|x| x.as_u64())? as usize,
                            node_id: av.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            effect_type: av.get("effectType").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            label: av.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        })
                    })
                    .collect();
                list.sort_by_key(|a| a.pad_index);
                parsed.insert(pid.clone(), list);
            }
        }

        state.ext.setlists.effect_assignments = parsed;
    }

    if let Some(b) = settings
        .get(app_config::RIFF_LIBRARY_USE_PRESET_ON_PLAYBACK)
        .and_then(|v| v.as_bool())
    {
        state.ext.riffs.use_preset_on_playback = b;
    }

    if let Some(st) = settings
        .get(app_config::PRACTICE_TOOL_TAB_STAVES)
        .and_then(|v| v.as_str())
        && !st.is_empty()
    {
        state.ext.practice.tab_staves = st.to_string();
    }

    if let Some(bg) = settings
        .get(app_config::UI_VISUALIZER_BACKGROUND_IMAGE)
        .and_then(|v| v.as_str())
    {
        if bg.is_empty() || is_valid_ui_background_url(bg) {
            state.ext.visualizer_bg_image = bg.to_string();
        }
    } else if settings
        .get(app_config::UI_VISUALIZER_BACKGROUND_IMAGE)
        .is_some_and(|v| v.is_null())
    {
        state.ext.visualizer_bg_image.clear();
    }

    if let Some(tok) = settings
        .get(app_config::TONE3000_OAUTH_ACCESS_TOKEN)
        .and_then(|v| v.as_str())
    {
        if !tok.is_empty() && (state.ext.t3k_oauth.status.is_empty() || state.ext.t3k_oauth.status == "disconnected") {
            state.ext.t3k_oauth.status = "connected".to_string();
        } else if tok.is_empty() && state.ext.t3k_oauth.status == "connected" {
            state.ext.t3k_oauth.status = "disconnected".to_string();
            state.ext.t3k_oauth.username.clear();
        }
    }

    if let Some(u) = settings
        .get(app_config::TONE3000_OAUTH_USERNAME)
        .and_then(|v| v.as_str())
        && !u.is_empty()
    {
        state.ext.t3k_oauth.username = u.to_string();
    }

    if let Some(arr) = settings
        .get(app_config::SCALE_GUIDE_PROGRESSIONS)
        .and_then(|v| v.as_array())
    {
        state.ext.scale_guide.user_progressions = arr
            .iter()
            .filter_map(|entry| {
                let id = entry.get("id").and_then(|x| x.as_str())?.trim().to_string();

                if id.is_empty() {
                    return None;
                }

                let name = entry
                    .get("name")
                    .and_then(|x| x.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(tr("common.myProgression"))
                    .to_string();
                let chords: Vec<String> = entry
                    .get("chords")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|c| c.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();

                if chords.is_empty() {
                    return None;
                }

                Some((id, name, chords))
            })
            .collect();
    }

    // A whole percent, as visualizerBackground.ts keeps it; null puts the default back.
    if let Some(fade) = settings.get(app_config::UI_VISUALIZER_BACKGROUND_FADE) {
        let pct = fade
            .as_f64()
            .unwrap_or(app_config::UI_VISUALIZER_BACKGROUND_FADE_DEFAULT as f64)
            .round()
            .clamp(0.0, app_config::UI_VISUALIZER_BACKGROUND_FADE_MAX as f64);
        state.ext.visualizer_bg_fade = pct / 100.0;
    }

    if let Some(sgv) = settings.get(app_config::SCALE_GUIDE_VIEW).and_then(|v| v.as_object()) {
        let sg = &mut state.ext.scale_guide;

        if let Some(m) = sgv.get("mode").and_then(|v| v.as_str()) {
            sg.mode = m.to_string();
        }

        // A pitch class.
        if let Some(pc) = sgv.get("key").and_then(|v| v.as_i64()) {
            sg.set_key_pitch_class(pc.clamp(0, 11) as i32);
        }

        if let Some(sc) = sgv.get("scale").and_then(|v| v.as_str()) {
            sg.scale = sc.to_string();
        }

        if let Some(ch) = sgv.get("chord").and_then(|v| v.as_str()) {
            sg.chord = ch.to_string();
        }

        // "b:" and a built-in's id, "u:" and the user's own, or none.
        if let Some(pr) = sgv.get("progression").and_then(|v| v.as_str()) {
            sg.progression = match pr.strip_prefix("b:") {
                Some(id) => id.to_string(),
                None if pr.starts_with("u:") => pr.to_string(),
                None => String::new(),
            };
        }

        if let Some(tu) = sgv.get("tuning").and_then(|v| v.as_str()) {
            sg.tuning = tu.to_string();
        }

        if let Some(cp) = sgv.get("capo").and_then(|v| v.as_i64()) {
            sg.capo = cp.clamp(0, 12) as i32;
        }

        if let Some(lb) = sgv.get("labels").and_then(|v| v.as_str()) {
            sg.set_labels_setting(lb);
        }

        if let Some(pos) = sgv.get("position").and_then(|v| v.as_i64()) {
            sg.position = pos.clamp(0, 99) as i32;

            if sg.progression_run.is_none() {
                sg.view_position = sg.position;
            }
        }

        if let Some(vol) = sgv.get("playVolume").and_then(|v| v.as_f64()) {
            sg.play_volume = (vol / 100.0).clamp(0.0, 1.0);
        }

        if let Some(lh) = sgv.get("leftHanded").and_then(|v| v.as_bool()) {
            sg.left_handed = lh;
        }

        if let Some(le) = sgv.get("listenEverywhere").and_then(|v| v.as_bool()) {
            sg.listen_all_positions = le;
        }

        if let Some(as_) = sgv.get("arpeggioStyle").and_then(|v| v.as_str()) {
            sg.arpeggio_style = as_.to_string();
        }

        if let Some(astr) = sgv.get("arpeggioStrings").and_then(|v| v.as_i64()) {
            sg.arpeggio_strings = astr.clamp(0, 8) as i32;
        }

        if let Some(asl) = sgv.get("arpeggioSlides").and_then(|v| v.as_bool()) {
            sg.arpeggio_slides = asl;
        }
    }
}

pub(super) fn parse_blend_library(
    arr: &[Value],
    resources: &std::collections::HashMap<String, Vec<crate::model::LibraryResource>>,
) -> Vec<BlendDefinition> {
    let nam_list = resources.get("nam");
    arr.iter()
        .filter_map(|bv| {
            let id = bv.get("id").and_then(|x| x.as_str())?.to_string();
            let mappings = bv
                .get("modelMappings")
                .and_then(|x| x.as_array())
                .map(|ma| {
                    ma.iter()
                        .enumerate()
                        .map(|(index, mv)| {
                            let mut params = std::collections::BTreeMap::new();

                            if let Some(po) = mv.get("parameters").and_then(|x| x.as_object()) {
                                for (k, pv) in po {
                                    if let Some(f) = pv.as_f64() {
                                        params.insert(k.clone(), f);
                                    }
                                }
                            }

                            let rid = mv.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let name = mv
                                .get("name")
                                .and_then(|x| x.as_str())
                                .filter(|s| !s.is_empty())
                                .map(String::from)
                                .or_else(|| {
                                    nam_list.and_then(|list| list.iter().find(|r| r.id == rid).map(|r| r.name.clone()))
                                })
                                .unwrap_or_else(|| {
                                    if rid.is_empty() {
                                        tr("common.model").to_string()
                                    } else {
                                        rid.clone()
                                    }
                                });
                            let parameter_id = mv.get("parameterId").and_then(|x| x.as_str()).unwrap_or("").to_string();

                            // An older blend has one parameter for each model, by its id and value.
                            if mv.get("parameters").is_none()
                                && !parameter_id.is_empty()
                                && let Some(v) = mv.get("parameterValue").and_then(|x| x.as_f64())
                            {
                                params.insert(parameter_id.clone(), v);
                            }

                            let parameter_value = crate::blend_mix::sweep_position(
                                mv.get("parameterValue").and_then(|x| x.as_f64()),
                                &parameter_id,
                                &params,
                                index,
                                ma.len(),
                            );
                            BlendModelMapping {
                                resource_id: rid,
                                name,
                                parameter_id,
                                parameter_value,
                                parameters: params,
                                level_trim_db: mv.get("levelTrimDb").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let parameters = bv
                .get("parameters")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default();
            let models = bv
                .get("models")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default();
            Some(BlendDefinition {
                id,
                name: bv
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or(tr("common.blend"))
                    .to_string(),
                category: bv.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                mode: bv
                    .get("blendMode")
                    .and_then(|x| x.as_str())
                    .unwrap_or("interpolate")
                    .to_string(),
                factory: bv.get("factory").and_then(|x| x.as_bool()).unwrap_or(false),
                parameters,
                models,
                tone_group_id: bv.get("toneGroupId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                tone_group_title: bv
                    .get("toneGroupTitle")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                model_mappings: mappings,
            })
        })
        .collect()
}

pub(super) fn parse_composite_library(arr: &[Value]) -> Vec<CompositeDefinition> {
    arr.iter()
        .filter_map(|cv| {
            let id = cv.get("id").and_then(|x| x.as_str())?.to_string();
            let exposed_params = cv
                .get("exposedParams")
                .and_then(|x| x.as_array())
                .map(|pa| {
                    pa.iter()
                        .map(|pv| CompositeExposedParam {
                            param_id: pv.get("paramId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            display_name: pv
                                .get("displayName")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("app.param"))
                                .to_string(),
                            node_id: pv.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            node_param_key: pv
                                .get("nodeParamKey")
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            min_value: pv.get("minValue").and_then(|x| x.as_f64()),
                            max_value: pv.get("maxValue").and_then(|x| x.as_f64()),
                            default_value: pv.get("defaultValue").and_then(|x| x.as_f64()),
                            unit: pv.get("unit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            curve: pv.get("curve").and_then(|x| x.as_str()).unwrap_or("linear").to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let exposed_resources = cv
                .get("exposedResources")
                .and_then(|x| x.as_array())
                .map(|ra| {
                    ra.iter()
                        .map(|rv| CompositeExposedResource {
                            resource_id: rv.get("resourceId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            display_name: rv
                                .get("displayName")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.resource"))
                                .to_string(),
                            node_id: rv.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            resource_type: rv
                                .get("resourceType")
                                .and_then(|x| x.as_str())
                                .unwrap_or("nam")
                                .to_string(),
                            resource_index: rv.get("resourceIndex").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                            allow_browse_file: rv.get("allowBrowseFile").and_then(|x| x.as_bool()).unwrap_or(true),
                            raw: rv.clone(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let inner_nodes = cv
                .get("innerGraph")
                .and_then(|g| g.get("nodes"))
                .and_then(|n| n.as_array());
            let node_count = inner_nodes
                .map(|a| {
                    a.iter()
                        .filter(|n| {
                            let nid = n.get("id").and_then(|x| x.as_str()).unwrap_or("");
                            let ntype = n.get("type").and_then(|x| x.as_str()).unwrap_or("");
                            nid != crate::model::INPUT_NODE_ID
                                && nid != crate::model::OUTPUT_NODE_ID
                                && ntype != "input"
                                && ntype != "output"
                                && !crate::model::is_splitter_type(ntype)
                                && !crate::model::is_mixer_type(ntype)
                        })
                        .count()
                })
                .unwrap_or(0);
            let child_composite_ids = inner_nodes
                .map(|nodes| {
                    nodes
                        .iter()
                        .filter_map(|n| n.get("type").and_then(|t| t.as_str()))
                        .filter_map(|t| t.strip_prefix("composite:"))
                        .map(|cid| cid.to_string())
                        .collect()
                })
                .unwrap_or_default();
            Some(CompositeDefinition {
                id,
                name: cv
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or(tr("common.composite3"))
                    .to_string(),
                category: cv
                    .get("category")
                    .and_then(|x| x.as_str())
                    .unwrap_or("channel")
                    .to_string(),
                description: cv.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                author: cv.get("author").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                tags: cv
                    .get("tags")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                    .unwrap_or_default(),
                exposed_params,
                exposed_resources,
                node_count,
                child_composite_ids,
            })
        })
        .collect()
}

pub(super) fn parse_custom_effect_library(arr: &[Value]) -> Vec<CustomEffectEntry> {
    arr.iter()
        .filter_map(|ev| {
            let id = ev.get("id").and_then(|x| x.as_str())?.to_string();
            Some(CustomEffectEntry {
                id,
                name: ev
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or(tr("common.customEffect"))
                    .to_string(),
                category: ev
                    .get("category")
                    .and_then(|x| x.as_str())
                    .unwrap_or("utility")
                    .to_string(),
                description: ev.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                origin: ev.get("origin").and_then(|x| x.as_str()).unwrap_or("local").to_string(),
                wasm_resource_id: ev
                    .get("moduleResourceId")
                    .or_else(|| ev.get("wasmResourceId"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                module_resource_type: ev
                    .get("moduleResourceType")
                    .and_then(|x| x.as_str())
                    .unwrap_or("wasm")
                    .to_string(),
                base_effect_type: ev
                    .get("baseEffectType")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                default_params: ev
                    .get("defaultParams")
                    .and_then(|x| x.as_object())
                    .map(|o| {
                        o.iter()
                            .filter(|(_, v)| v.is_number())
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect()
                    })
                    .unwrap_or_default(),
                tags: ev
                    .get("tags")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                    .unwrap_or_default(),
                descriptor_summary: ev
                    .get("descriptorSummary")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                thumbnail_data_url: ev.str_opt("thumbnailDataUrl").unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// Validates `ui-backgrounds/<16-hex>.<png|jpg|gif|webp>` (matches WebView `visualizerBackground.ts`).
pub fn is_valid_ui_background_url(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("ui-backgrounds/") else {
        return false;
    };
    let Some((stem, ext)) = rest.split_once('.') else {
        return false;
    };
    stem.len() == 16
        && stem.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        && matches!(ext, "png" | "jpg" | "gif" | "webp")
}

pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());

    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b'~' {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synced(key: &str, value: Value) -> ClientState {
        let mut state = ClientState::default();
        sync_settings_to_ext(&[(key.to_string(), value)].into_iter().collect(), &mut state);
        state
    }

    #[test]
    fn the_background_fade_is_a_whole_percent() {
        let fade = |v: Value| {
            synced(app_config::UI_VISUALIZER_BACKGROUND_FADE, v)
                .ext
                .visualizer_bg_fade
        };
        assert_eq!(fade(json!(45)), 0.45);
        assert_eq!(fade(json!(1)), 0.01);
        assert_eq!(fade(json!(200)), 0.9);
        assert_eq!(fade(Value::Null), 0.3);
    }

    #[test]
    fn the_scale_guide_reads_what_the_web_ui_stores() {
        let view = json!({
            "mode": "chord", "key": 9, "scale": "dorian", "chord": "min7", "progression": "b:blues",
            "tuning": "dadgad", "labels": "degree", "position": 3, "capo": 2, "leftHanded": true,
            "listenEverywhere": true, "arpeggioStyle": "two", "arpeggioStrings": 5, "arpeggioSlides": true,
            "playVolume": 60,
        });
        let mut state = synced(app_config::SCALE_GUIDE_VIEW, view.clone());
        assert_eq!(state.ext.scale_guide.progression, "blues");
        // And stores the same again.
        ProtocolClient::new(None).save_scale_guide_settings(&mut state);
        assert_eq!(state.ext.app_settings[app_config::SCALE_GUIDE_VIEW], view);
    }
}
