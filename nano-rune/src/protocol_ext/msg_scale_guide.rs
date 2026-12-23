use super::*;

pub(super) fn apply(msg_type: &str, m: &Value, state: &mut ClientState) -> Option<bool> {
    Some(match msg_type {
        // ── Scale Guide ──────────────────────────────────────────────────
        "scaleGuideCatalog" => {
            let sg = &mut state.ext.scale_guide;
            sg.loaded = true;

            if let Some(keys) = m.get("keys").and_then(|v| v.as_array()) {
                let parsed: Vec<String> = keys
                    .iter()
                    .filter_map(|k| {
                        k.as_str()
                            .or_else(|| k.get("id").and_then(|x| x.as_str()))
                            .map(String::from)
                    })
                    .collect();

                if !parsed.is_empty() {
                    sg.keys = parsed;
                }
            }

            let parse_pairs = |key: &str| -> Vec<(String, String)> {
                m.get(key)
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|it| {
                                let id = it
                                    .get("id")
                                    .or_else(|| it.get("key"))
                                    .and_then(|x| x.as_str())?
                                    .to_string();
                                let name = it
                                    .get("name")
                                    .or_else(|| it.get("label"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or(&id)
                                    .to_string();
                                Some((id, name))
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let sc = parse_pairs("scales");

            if !sc.is_empty() {
                sg.scales = sc;
            }

            let ch = parse_pairs("chords");

            if !ch.is_empty() {
                sg.chords = ch;
            }

            let list = |key: &str| m.get(key).and_then(|v| v.as_array()).into_iter().flatten();
            let field = |v: &Value, key: &str| v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let progressions: Vec<_> = list("progressions")
                .map(|p| {
                    let numerals = p.get("numerals").and_then(|v| v.as_array()).into_iter().flatten();
                    let numerals = numerals.filter_map(|n| n.as_str().map(String::from)).collect();
                    (field(p, "id"), field(p, "name"), numerals)
                })
                .filter(|(id, _, _): &(String, String, Vec<String>)| !id.is_empty())
                .collect();

            if !progressions.is_empty() {
                sg.progressions = progressions;
            }

            let tunings: Vec<_> = list("tunings")
                .map(|t| (field(t, "id"), field(t, "name"), field(t, "instrument")))
                .filter(|(id, _, _)| !id.is_empty())
                .collect();

            if !tunings.is_empty() {
                sg.tunings = tunings;
            }

            true
        }
        "scaleGuideView" => {
            if let Some(view) = m.get("view").and_then(|v| v.as_object()) {
                let mut open_midis: Vec<i32> = Vec::new();

                if let Some(strings) = view.get("strings").and_then(|v| v.as_array()) {
                    let labels: Vec<String> = strings
                        .iter()
                        .filter_map(|s| {
                            s.get("name")
                                .or_else(|| s.get("label"))
                                .and_then(|x| x.as_str())
                                .map(String::from)
                        })
                        .collect();
                    open_midis = strings
                        .iter()
                        .map(|s| s.get("openMidi").and_then(|x| x.as_i64()).unwrap_or(40) as i32)
                        .collect();

                    if !labels.is_empty() {
                        state.ext.scale_guide.string_labels = labels;
                    }

                    if !open_midis.is_empty() {
                        state.ext.scale_open_midis = open_midis.clone();
                    }
                }

                let midis = if !open_midis.is_empty() {
                    open_midis
                } else {
                    state.ext.scale_open_midis.clone()
                };
                let sg = &mut state.ext.scale_guide;

                if let Some(fr) = view.get("frets").and_then(|v| v.as_i64()) {
                    sg.neck_frets = fr.clamp(12, 30) as i32;
                }

                if let Some(dots) = view
                    .get("dots")
                    .or_else(|| view.get("notes"))
                    .and_then(|v| v.as_array())
                {
                    sg.dots = dots
                        .iter()
                        .map(|d| {
                            let st = d.get("string").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                            let fr = d.get("fret").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                            let midi = d
                                .get("midi")
                                .and_then(|x| x.as_i64())
                                .map(|m| m as i32)
                                .unwrap_or_else(|| midis.get(st.max(0) as usize).copied().unwrap_or(40) + fr);
                            let degree = d
                                .get("degree")
                                .and_then(|x| {
                                    x.as_str()
                                        .map(String::from)
                                        .or_else(|| x.as_i64().map(|n| n.to_string()))
                                })
                                .unwrap_or_default();
                            ScaleGuideDot {
                                string: st,
                                fret: fr,
                                midi,
                                note: d
                                    .get("note")
                                    .or_else(|| d.get("name"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                interval: d.get("interval").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                degree,
                                is_root: d
                                    .get("root")
                                    .or_else(|| d.get("isRoot"))
                                    .and_then(|x| x.as_bool())
                                    .unwrap_or(false),
                                is_chord_tone: d
                                    .get("chordTone")
                                    .or_else(|| d.get("isChordTone"))
                                    .and_then(|x| x.as_bool())
                                    .unwrap_or(false),
                                finger: d.get("finger").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                                order: d.get("order").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                                in_position: d.get("inPosition").and_then(|x| x.as_bool()).unwrap_or(true),
                            }
                        })
                        .collect();
                }

                if let Some(sn) = view
                    .get("tones")
                    .or_else(|| view.get("scaleNotes"))
                    .and_then(|v| v.as_array())
                {
                    sg.scale_notes = sn
                        .iter()
                        .filter_map(|x| {
                            x.as_str()
                                .or_else(|| x.get("name").and_then(|n| n.as_str()))
                                .map(String::from)
                        })
                        .collect();
                    sg.tones = sn
                        .iter()
                        .filter_map(|x| {
                            let name = x.get("name").and_then(|n| n.as_str())?.to_string();
                            Some(ScaleGuideToneInfo {
                                name,
                                interval: x.get("interval").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                degree: x.get("degree").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                pitch_class: x.get("pitchClass").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                is_root: x.get("root").and_then(|v| v.as_bool()).unwrap_or(false),
                            })
                        })
                        .collect();
                }

                sg.flats = view.get("flats").and_then(|v| v.as_bool()).unwrap_or(false);

                let parse_shape = |sh: &Value| -> Option<ScaleGuideShape> {
                    let frets: Vec<i32> = sh
                        .get("frets")?
                        .as_array()?
                        .iter()
                        .filter_map(|x| x.as_i64().map(|n| n as i32))
                        .collect();
                    let fingers: Vec<i32> = sh
                        .get("fingers")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect())
                        .unwrap_or_default();
                    let barres: Vec<ScaleGuideBarre> = sh
                        .get("barres")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|b| {
                                    Some(ScaleGuideBarre {
                                        fret: b.get("fret")?.as_i64()? as i32,
                                        from_string: b.get("fromString")?.as_i64()? as i32,
                                        to_string: b.get("toString")?.as_i64()? as i32,
                                        finger: b.get("finger").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(ScaleGuideShape {
                        frets,
                        fingers,
                        barres,
                        position: sh.get("position").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                        caged: sh.get("caged").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    })
                };

                let parse_run_notes = |arr: &Value| -> Vec<ScaleGuideRunNote> {
                    arr.as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|n| {
                                    Some(ScaleGuideRunNote {
                                        string: n.get("string")?.as_i64()? as i32,
                                        fret: n.get("fret")?.as_i64()? as i32,
                                        tone: n.get("tone").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                        name: n.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                        interval: n.get("interval").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                        is_root: n.get("root").and_then(|v| v.as_bool()).unwrap_or(false),
                                        finger: n.get("finger").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                };

                let parse_run_steps = |arr: &Value| -> Vec<ScaleGuideRunStep> {
                    arr.as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|st| {
                                    Some(ScaleGuideRunStep {
                                        note: st.get("note")?.as_u64()? as usize,
                                        stroke: st.get("stroke").and_then(|v| v.as_str()).unwrap_or("down").to_string(),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                };

                sg.run = view.get("run").and_then(|r| r.as_object()).map(|r| ScaleGuideRun {
                    name: r.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    start: r.get("start").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    fret_from: r.get("fretFrom").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    fret_to: r.get("fretTo").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    notes: r.get("notes").map(&parse_run_notes).unwrap_or_default(),
                    steps: r.get("steps").map(&parse_run_steps).unwrap_or_default(),
                });

                sg.progression_run =
                    view.get("progressionRun")
                        .and_then(|r| r.as_object())
                        .map(|r| ScaleGuideProgRun {
                            name: r.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            slides: r.get("slides").and_then(|v| v.as_bool()).unwrap_or(false),
                            fret_from: r.get("fretFrom").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            fret_to: r.get("fretTo").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            notes: r.get("notes").map(&parse_run_notes).unwrap_or_default(),
                            steps: r.get("steps").map(&parse_run_steps).unwrap_or_default(),
                            bars: r
                                .get("bars")
                                .and_then(|v| v.as_array())
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|b| {
                                            Some(ScaleGuideProgBar {
                                                chord: b.get("chord")?.as_u64()? as usize,
                                                name: b.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                                numeral: b
                                                    .get("numeral")
                                                    .and_then(|v| v.as_str())
                                                    .unwrap_or("")
                                                    .to_string(),
                                                from: b.get("from").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                                                count: b.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                                                run: b.get("run").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                                fret_from: b.get("fretFrom").and_then(|v| v.as_i64()).unwrap_or(0)
                                                    as i32,
                                                fret_to: b.get("fretTo").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                            })
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                        });

                sg.shapes = view
                    .get("shapes")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(&parse_shape).collect())
                    .unwrap_or_default();

                if let Some(dc) = view
                    .get("scale")
                    .and_then(|s| s.get("diatonic"))
                    .or_else(|| view.get("diatonicChords"))
                    .and_then(|v| v.as_array())
                {
                    sg.diatonic_chords = dc
                        .iter()
                        .filter_map(|x| {
                            x.as_str()
                                .or_else(|| x.get("symbol").and_then(|s| s.as_str()))
                                .or_else(|| x.get("name").and_then(|s| s.as_str()))
                                .map(String::from)
                        })
                        .collect();
                    sg.diatonic_details = dc
                        .iter()
                        .filter_map(|x| {
                            let name = x
                                .get("name")
                                .or_else(|| x.get("symbol"))
                                .and_then(|s| s.as_str())?
                                .to_string();
                            let num = x.get("numeral").and_then(|s| s.as_str()).unwrap_or("").to_string();
                            let qual = x.get("quality").and_then(|s| s.as_str()).unwrap_or("maj").to_string();
                            let root = x.get("rootPitchClass").and_then(|s| s.as_i64()).unwrap_or(0) as i32;
                            Some((name, num, qual, root))
                        })
                        .collect();
                }

                if let Some(arp) = view.get("arpeggio").and_then(|v| v.as_object()) {
                    if let Some(sc) = arp.get("stringChoices").and_then(|v| v.as_array()) {
                        sg.arpeggio_string_choices = sc.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect();
                    }

                    if let Some(chosen) = arp.get("strings").and_then(|v| v.as_i64()) {
                        sg.arpeggio_view_strings = chosen as i32;
                    }
                }

                // A view with no progression or no shapes (another mode) leaves no strip or chord box.
                if !view.get("progression").is_some_and(|v| v.is_object()) {
                    sg.progression_chords.clear();
                    sg.progression_chord_items.clear();
                    sg.progression_step = 0;
                    sg.progression_anchor_step = 0;
                }

                if !view
                    .get("shapes")
                    .and_then(|v| v.as_array())
                    .is_some_and(|a| !a.is_empty())
                {
                    sg.current_chord_frets.clear();
                }

                if let Some(prog) = view.get("progression").and_then(|v| v.as_object()) {
                    if let Some(chords) = prog.get("chords").and_then(|v| v.as_array()) {
                        sg.progression_chords = chords
                            .iter()
                            .filter_map(|c| {
                                c.as_str()
                                    .or_else(|| c.get("name").and_then(|s| s.as_str()))
                                    .or_else(|| c.get("numeral").and_then(|s| s.as_str()))
                                    .map(String::from)
                            })
                            .collect();
                        sg.progression_chord_items = chords
                            .iter()
                            .filter_map(|c| {
                                let name = c.get("name").and_then(|s| s.as_str())?.to_string();
                                Some(ScaleGuideProgChord {
                                    name,
                                    numeral: c.get("numeral").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                                    root_pc: c.get("rootPitchClass").and_then(|s| s.as_i64()).unwrap_or(0) as i32,
                                    shape: c.get("shape").and_then(&parse_shape),
                                    position: c.get("position").and_then(|s| s.as_i64()).unwrap_or(0) as i32,
                                })
                            })
                            .collect();
                    }

                    if let Some(st) = prog.get("step").and_then(|v| v.as_i64()) {
                        sg.progression_step = st as i32;
                    }

                    if let Some(anchor) = prog.get("anchorStep").and_then(|v| v.as_i64()) {
                        sg.progression_anchor_step = anchor.max(0) as i32;
                    } else {
                        sg.progression_anchor_step = 0;
                    }
                }

                // The positions on offer, as the web UI's Position row (positionsView.ts) lists them.
                {
                    let mode = view
                        .get("mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or(sg.mode.as_str())
                        .to_string();
                    let list = |k: &str| view.get(k).and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    sg.position_titles = if mode == "chord" {
                        list("shapes")
                            .iter()
                            .enumerate()
                            .map(
                                |(i, sh)| match sh.get("caged").and_then(|v| v.as_str()).filter(|c| !c.is_empty()) {
                                    Some(c) => tr_args("common.shape3", &[("caged", &c)]),
                                    None => tr_args("common.shape2", &[("value", &(i + 1))]),
                                },
                            )
                            .collect()
                    } else if mode == "arpeggio" {
                        view.get("arpeggio")
                            .and_then(|a| a.get("runs"))
                            .and_then(|v| v.as_array())
                            .map(|runs| {
                                runs.iter()
                                    .enumerate()
                                    .map(|(i, r)| {
                                        let name = r.get("name").and_then(|v| v.as_str()).unwrap_or(tr("app.run"));

                                        match r.get("fretFrom").and_then(|v| v.as_i64()) {
                                            Some(f) => tr_args("app.fret2", &[("name", &name), ("value", &f)]),
                                            None => tr_args("app.run2", &[("value", &(i + 1))]),
                                        }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default()
                    } else {
                        list("positions")
                            .iter()
                            .enumerate()
                            .map(|(i, p)| {
                                match (
                                    p.get("fretFrom").and_then(|v| v.as_i64()),
                                    p.get("fretTo").and_then(|v| v.as_i64()),
                                ) {
                                    (Some(a), Some(b)) => tr_args(
                                        "app.positionFrets",
                                        &[("value", &(i + 1)), ("value2", &a), ("value3", &b)],
                                    ),
                                    _ => tr_args("app.position", &[("value", &(i + 1))]),
                                }
                            })
                            .collect()
                    };

                    sg.position_hints = if mode == "chord" {
                        list("shapes")
                            .iter()
                            .map(|sh| sh.get("caged").and_then(|v| v.as_str()).unwrap_or("").to_string())
                            .collect()
                    } else if mode == "arpeggio" {
                        view.get("arpeggio")
                            .and_then(|a| a.get("runs"))
                            .and_then(|v| v.as_array())
                            .map(|runs| {
                                runs.iter()
                                    .map(|r| r.get("start").and_then(|v| v.as_str()).unwrap_or("").to_string())
                                    .collect()
                            })
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    };

                    let max_pos = sg.position_titles.len() as i32;
                    let view_pos = view.get("position").and_then(|v| v.as_i64()).map(|p| p.max(0) as i32);
                    let anchor_pos = view
                        .get("progression")
                        .and_then(|p| p.get("anchorPosition"))
                        .and_then(|v| v.as_i64())
                        .map(|p| p.max(0) as i32);

                    if let Some(ap) = anchor_pos {
                        sg.position = ap;
                    } else if let Some(vp) = view_pos {
                        sg.position = vp.min(max_pos);
                    }

                    if let Some(vp) = view_pos {
                        sg.view_position = vp.min(max_pos);
                    } else {
                        sg.view_position = sg.position.min(max_pos);
                    }
                }

                if let Some(shapes) = view.get("shapes").and_then(|v| v.as_array()) {
                    let shape_idx = sg.view_position.saturating_sub(1).max(0) as usize;

                    if let Some(sh) = shapes.get(shape_idx).or_else(|| shapes.first())
                        && let Some(frets) = sh.get("frets").and_then(|v| v.as_array())
                    {
                        sg.current_chord_frets = frets.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect();
                    }
                }

                {
                    let s_of = |v: Option<&serde_json::Value>, k: &str| {
                        v.and_then(|o| o.get(k))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string()
                    };
                    let scale_o = view.get("scale").filter(|v| v.is_object());
                    let chord_o = view.get("chord").filter(|v| v.is_object());
                    sg.steps = s_of(scale_o, "steps");
                    let vmode = view
                        .get("mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or(sg.mode.as_str())
                        .to_string();
                    sg.summary_name = if vmode == "scale" {
                        s_of(scale_o, "name")
                    } else {
                        let (n, q) = (s_of(chord_o, "name"), s_of(chord_o, "quality"));

                        if q.is_empty() { n } else { format!("{n} · {q}") }
                    };
                    sg.progression_next = s_of(view.get("progression").filter(|v| v.is_object()), "next");
                    sg.arpeggio_advice = s_of(view.get("arpeggio").filter(|v| v.is_object()), "advice");
                    sg.tone_intervals = view
                        .get("tones")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().map(|x| s_of(Some(x), "interval")).collect())
                        .unwrap_or_default();
                }

                if let Some(sum) = view
                    .get("summary")
                    .or_else(|| view.get("scale").and_then(|s| s.get("formula")))
                    .or_else(|| view.get("chord").and_then(|s| s.get("formula")))
                    .or_else(|| view.get("arpeggio").and_then(|s| s.get("advice")))
                    .or_else(|| view.get("title"))
                    .and_then(|v| v.as_str())
                {
                    sg.summary_text = sum.to_string();
                }
            }

            true
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_keeps_numerals_and_instruments() {
        let mut st = ClientState::default();
        let catalog = json!({
            "progressions": [{ "id": "axis", "name": "Axis", "numerals": ["I", "V", "vi", "IV"] }],
            "tunings": [{ "id": "uke", "name": "High G", "instrument": "ukulele" }],
        });
        assert_eq!(apply("scaleGuideCatalog", &catalog, &mut st), Some(true));
        let sg = &st.ext.scale_guide;
        assert_eq!(sg.progressions[0].2.join(" "), "I V vi IV");
        assert_eq!(sg.tunings, [("uke".into(), "High G".into(), "ukulele".into())]);
    }
}
