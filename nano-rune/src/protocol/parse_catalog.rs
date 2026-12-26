use super::*;

pub(super) fn parse_effect_type(v: &Value) -> Option<EffectTypeInfo> {
    let obj = v.as_object()?;
    let effect_type = obj.get("type")?.as_str()?.to_string();
    let name = obj
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or(&effect_type)
        .to_string();
    let category = obj
        .get("category")
        .and_then(|x| x.as_str())
        .unwrap_or("utility")
        .to_string();
    let requires_resource = obj.get("requiresResource").and_then(|x| x.as_bool()).unwrap_or(false);
    let resource_type = obj
        .get("resourceType")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let mut parameters = Vec::new();

    if let Some(arr) = obj.get("parameters").and_then(|x| x.as_array()) {
        for pv in arr {
            let Some(p) = pv.as_object() else { continue };
            let key = p
                .get("key")
                .or_else(|| p.get("id"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();

            if key.is_empty() {
                continue;
            }

            let (vw_key, vw_vals) = if let Some(vw) = p.get("visibleWhen").and_then(|x| x.as_object()) {
                let k = vw
                    .get("param")
                    .or_else(|| vw.get("key"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let vals = vw
                    .get("values")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|n| n.as_i64().map(|i| i as i32)).collect())
                    .unwrap_or_default();
                (k, vals)
            } else {
                (String::new(), Vec::new())
            };
            parameters.push(EffectParamInfo {
                name: p.get("name").and_then(|x| x.as_str()).unwrap_or(&key).to_string(),
                key,
                unit: p.get("unit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                group: p.get("group").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                min_value: p
                    .get("min")
                    .or_else(|| p.get("minValue"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(0.0),
                max_value: p
                    .get("max")
                    .or_else(|| p.get("maxValue"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(1.0),
                default_value: p
                    .get("default")
                    .or_else(|| p.get("defaultValue"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(0.0),
                step: p.get("step").and_then(|x| x.as_f64()).unwrap_or(0.0),
                advanced: p.get("advanced").and_then(|x| x.as_bool()).unwrap_or(false),
                log_taper: p.get("logTaper").and_then(|x| x.as_bool()).unwrap_or(false)
                    || p.get("taper").and_then(|x| x.as_str()) == Some("log"),
                labels: p
                    .get("labels")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|l| l.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default(),
                label_info: p
                    .get("labelInfo")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|li| ParamLabelInfo {
                                group: li.get("group").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                subgroup: li.get("subgroup").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                icon: li.get("icon").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                detail: li.get("detail").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                control: p.get("control").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                visible_when_key: vw_key,
                visible_when_values: vw_vals,
            });
        }
    }

    let presets = obj
        .get("presets")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|v| parse_effect_preset(v, "factory")).collect())
        .unwrap_or_default();
    let exposed_resources = obj
        .get("exposedResources")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|rv| {
                    let ro = rv.as_object()?;
                    Some(ExposedResourceInfo {
                        resource_id: ro.get("resourceId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        display_name: ro
                            .get("displayName")
                            .and_then(|x| x.as_str())
                            .unwrap_or(tr("common.resource"))
                            .to_string(),
                        resource_type: ro
                            .get("resourceType")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        resource_index: ro.get("resourceIndex").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let catalog_hidden = obj.get("catalogHidden").and_then(|x| x.as_bool()).unwrap_or(false);
    let description = obj
        .get("description")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    Some(EffectTypeInfo {
        effect_type,
        name,
        category,
        requires_resource,
        resource_type,
        parameters,
        presets,
        exposed_resources,
        catalog_hidden,
        description,
    })
}

pub(super) fn parse_library_resource(rtype: &str, v: &Value) -> Option<LibraryResource> {
    let obj = v.as_object()?;
    let id = obj.get("id")?.as_str()?.to_string();
    let meta = obj.get("metadata").and_then(|x| x.as_object());
    let str_field = |k: &str| {
        obj.get(k)
            .and_then(|x| x.as_str())
            .or_else(|| meta.and_then(|m| m.get(k)).and_then(|x| x.as_str()))
            .unwrap_or("")
            .to_string()
    };
    let meta_str = |k: &str| {
        meta.and_then(|m| m.get(k))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let tone_id = {
        let t = meta_str("toneId");

        if t.is_empty() { meta_str("groupId") } else { t }
    };
    let (pack_key, pack_title) = if !tone_id.is_empty() {
        let t = meta_str("toneTitle");
        (
            format!("tone:{tone_id}"),
            if t.is_empty() { meta_str("groupName") } else { t },
        )
    } else {
        let archive = meta_str("factoryArchiveKey");

        if archive.is_empty() {
            (String::new(), String::new())
        } else {
            let title = archive
                .replace(['-', '_'], " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            (format!("archive:{archive}"), title)
        }
    };
    let in_app_data = obj.get("inAppData").and_then(|x| x.as_bool());
    let provider = ["provider", "archiveProvider", "source"]
        .iter()
        .map(|k| meta_str(k))
        .find(|p| !p.is_empty())
        .unwrap_or_default();
    let origin = resource_origin(
        &provider,
        &meta_str("origin"),
        &str_field("filePath"),
        in_app_data.unwrap_or(false),
    )
    .to_string();
    // Who made it (`ResourceCreator` in ResourceIndex.cpp): a provider only when it is somebody.
    let creator = ["creatorName", "authorUsername", "modeledBy", "creator"]
        .iter()
        .map(|k| str_field(k).trim().to_string())
        .find(|c| !c.is_empty())
        .or_else(|| {
            Some(meta_str("provider")).filter(|p| {
                !p.eq_ignore_ascii_case("local")
                    && !p.eq_ignore_ascii_case("tone3000")
                    && !crate::ui::library::row::is_factory_provider(p)
            })
        })
        .unwrap_or_default();
    Some(LibraryResource {
        pack_key,
        pack_title,
        name: obj.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string(),
        id,
        resource_type: obj
            .get("resourceType")
            .and_then(|x| x.as_str())
            .unwrap_or(rtype)
            .to_string(),
        category: str_field("category"),
        creator,
        architecture: str_field("architecture"),
        architecture_version: str_field("architectureVersion"),
        gear: str_field("gear"),
        tone_type: str_field("toneType"),
        file_path: str_field("filePath"),
        image_url: str_field("imageUrl"),
        tags: obj
            .get("tags")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|t| t.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default(),
        favorite: obj.get("favorite").and_then(|x| x.as_bool()).unwrap_or(false),
        input_level_dbu: obj
            .get("inputLevelDbu")
            .and_then(|x| x.as_f64())
            .or_else(|| meta.and_then(|m| m.get("inputLevelDbu")).and_then(|x| x.as_f64())),
        output_level_dbu: obj
            .get("outputLevelDbu")
            .and_then(|x| x.as_f64())
            .or_else(|| meta.and_then(|m| m.get("outputLevelDbu")).and_then(|x| x.as_f64())),
        file_missing: obj.get("fileMissing").and_then(|x| x.as_bool()).unwrap_or(false),
        sample_rate: obj
            .get("sampleRate")
            .and_then(|x| x.as_i64())
            .or_else(|| meta.and_then(|m| m.get("sampleRate")).and_then(|x| x.as_i64()))
            .unwrap_or(0) as i32,
        // The engine's library broadcast sends `fileSizeBytes` (PluginControllerBroadcast.cpp).
        size_bytes: obj
            .get("fileSizeBytes")
            .or_else(|| obj.get("sizeBytes"))
            .or_else(|| obj.get("fileSize"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0),
        modified_ms: obj
            .get("modifiedMs")
            .or_else(|| obj.get("updatedAt"))
            .or_else(|| obj.get("createdAt"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0),
        content_hash: str_field("contentHash"),
        provider: meta
            .and_then(|m| m.get("provider"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        provider_key: meta
            .and_then(|m| m.get("providerKey"))
            .and_then(|x| {
                x.as_str()
                    .map(String::from)
                    .or_else(|| x.as_i64().map(|n| n.to_string()))
            })
            .unwrap_or_default(),
        esr: obj
            .get("esr")
            .and_then(|x| x.as_f64())
            .or_else(|| meta.and_then(|m| m.get("esr")).and_then(|x| x.as_f64())),
        in_app_data,
        in_use: obj.get("inUse").and_then(|x| x.as_bool()).unwrap_or(false),
        origin,
        description: obj
            .get("description")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        metadata: crate::protocol_ext::meta_pairs(obj.get("metadata")).into(),
        file_hash: obj
            .get("hash")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        used_by: crate::protocol_ext::parse_uses(obj.get("usedByItems")).into(),
    })
}

pub(super) fn parse_global_chain(v: &Value, gc: &mut GlobalChainConfig) {
    if let Some(n) = v
        .get("inputGain")
        .or_else(|| v.get("inputGainDb"))
        .and_then(|x| x.as_f64())
    {
        gc.input_gain_db = n;
    }

    if let Some(s) = v.get("inputMode").and_then(|x| x.as_str()) {
        gc.input_mode = s.to_string();
    }

    if let Some(b) = v
        .get("outputGain")
        .or_else(|| v.get("outputGainDb"))
        .and_then(|x| x.as_f64())
    {
        gc.output_gain_db = b;
    }

    if let Some(lim) = v.get("limiterEnabled").and_then(|x| x.as_bool()) {
        gc.limiter_enabled = lim;
    }

    for section in ["preChainGraph", "postChainGraph", "pre", "post"] {
        if let Some(nodes) = v.get(section).and_then(|s| s.get("nodes")).and_then(|n| n.as_array()) {
            for node in nodes {
                let id = node.get("id").and_then(|x| x.as_str()).unwrap_or("");
                let en = node
                    .get("enabled")
                    .and_then(|x| x.as_bool())
                    .or_else(|| node.get("bypassed").and_then(|x| x.as_bool()).map(|b| !b))
                    .unwrap_or(true);
                let params = node.get("params").and_then(|x| x.as_object());
                let pnum = |k: &str| params.and_then(|p| p.get(k)).and_then(|x| x.as_f64());

                match id {
                    "global_input" | "global-input" | "input" => {
                        if let Some(g) = pnum("gain") {
                            gc.input_gain_db = g;
                        }
                    }
                    "global_gate" | "global-gate" | "gate" => {
                        gc.gate_enabled = en;

                        if let Some(t) = pnum("threshold") {
                            gc.gate_threshold_db = t;
                        }

                        if let Some(a) = pnum("attack") {
                            gc.gate_attack_ms = a;
                        }

                        if let Some(h) = pnum("hold") {
                            gc.gate_hold_ms = h;
                        }

                        if let Some(r) = pnum("release") {
                            gc.gate_release_ms = r;
                        }

                        if let Some(hy) = pnum("hysteresis") {
                            gc.gate_hysteresis_db = hy;
                        }

                        if let Some(rg) = pnum("range") {
                            gc.gate_range_db = rg;
                        }

                        if let Some(sl) = pnum("stereoLink") {
                            gc.gate_stereo_link = sl >= 0.5;
                        }

                        if let Some(md) = pnum("mode") {
                            gc.gate_mode = md.round() as i32;
                        }

                        if let Some(sw) = pnum("swell") {
                            gc.gate_swell_ms = sw;
                        }
                    }
                    "global_pickup" | "global-pickup" | "pickup" => {
                        gc.pickup_enabled = en;

                        if let Some(po) = params {
                            for (k, pv) in po {
                                if let Some(f) = pv.as_f64() {
                                    gc.pickup_params.insert(k.clone(), f);
                                }
                            }
                        }
                    }
                    "global_transpose" | "global-transpose" | "transpose" => {
                        if let Some(s) = pnum("semitones") {
                            gc.transpose_semitones = if en { s } else { 0.0 };
                        }
                    }
                    "global_eq" | "global-eq" | "eq" => {
                        gc.eq_enabled = en;

                        if let Some(g) = pnum("lowGain") {
                            gc.eq_bands[0].gain_db = g;
                        }

                        if let Some(f) = pnum("lowFreq") {
                            gc.eq_bands[0].freq_hz = f;
                        }

                        if let Some(q) = pnum("lowQ") {
                            gc.eq_bands[0].q = q;
                        }

                        if let Some(s) = pnum("lowShape") {
                            gc.eq_low_shape = s.round() as i32;
                        }

                        if let Some(g) = pnum("lowMidGain") {
                            gc.eq_bands[1].gain_db = g;
                        }

                        if let Some(f) = pnum("lowMidFreq") {
                            gc.eq_bands[1].freq_hz = f;
                        }

                        if let Some(q) = pnum("lowMidQ") {
                            gc.eq_bands[1].q = q;
                        }

                        if let Some(g) = pnum("highMidGain") {
                            gc.eq_bands[2].gain_db = g;
                        }

                        if let Some(f) = pnum("highMidFreq") {
                            gc.eq_bands[2].freq_hz = f;
                        }

                        if let Some(q) = pnum("highMidQ") {
                            gc.eq_bands[2].q = q;
                        }

                        if let Some(g) = pnum("highGain") {
                            gc.eq_bands[3].gain_db = g;
                        }

                        if let Some(f) = pnum("highFreq") {
                            gc.eq_bands[3].freq_hz = f;
                        }

                        if let Some(q) = pnum("highQ") {
                            gc.eq_bands[3].q = q;
                        }

                        if let Some(s) = pnum("highShape") {
                            gc.eq_high_shape = s.round() as i32;
                        }
                    }
                    "global_doubler" | "global-doubler" | "doubler" => {
                        gc.doubler_enabled = en;

                        if let Some(d) = pnum("time").or_else(|| pnum("delay")) {
                            gc.doubler_delay_ms = d;
                        }

                        if let Some(mx) = pnum("mix") {
                            gc.doubler_mix = mx;
                        }

                        if let Some(dt) = pnum("detune") {
                            gc.doubler_detune = dt;
                        }
                    }
                    "global_output" | "global-output" | "output" => {
                        if let Some(g) = pnum("gain") {
                            gc.output_gain_db = g;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
