#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model_ext::{PracticeLoopItem, ScaleGuideDot};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, fill_circle, icon_el, rotary_knob_editable, skinned_button, toggle_switch};
use rune::{
    Color, Cursor, Drag, El, LineCap, Phase, ScrollSpec, Shape, Tx, canvas, col, el, row, spacer, text, text_input,
};
use serde_json::json;

const CHROMATIC: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Full 5-section WebView Jam Panel (`jam-panel.html`):
/// 0 = Backing Tracks Search, 1 = Backing Favourites, 2 = Scale Guide, 3 = Riff Library, 4 = Practice Tool.
pub fn build_jam_page(s: &AppState, theme: &Theme) -> El {
    let nav = |idx: usize, icon: &str, label: &'static str| {
        let active = s.jam_section == idx;
        row()
            .key(format!("jam/nav/{idx}"))
            .w_full()
            .h(32.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { set_alpha(theme.accent(), 0.45) } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.jam_section = idx;
                if idx == 2 {
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                } else if idx == 3 {
                    s.proto.send("getRiffLibrary", json!({}));
                }
            })
            .child(icon_el(&s.assets, icon, 14.0, if active { theme.accent() } else { theme.text_secondary() }))
            .child(text(label).font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 })).color(if active { theme.accent() } else { theme.text() }))
    };

    let show_bt = s.client.ext.feature_enabled("jam");
    let show_riffs = s.client.ext.feature_enabled("riffLibrary");
    let show_pt = s.client.ext.feature_enabled("practiceTool");

    let mut sidebar = col()
        .w(196.0)
        .h_full()
        .padding(10.0)
        .gap(4.0)
        .fill(theme.surface());
    if show_bt {
        sidebar = sidebar
            .child(text("BACKING TRACKS").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(4.0))
            .child(nav(0, "ui-search", "Search Tracks"))
            .child(nav(1, "ui-heart", "Favourites"))
            .child(el().w_full().h(1.0).my(6.0).fill(theme.border()));
    }
    sidebar = sidebar
        .child(text("PRACTICE & TOOLS").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(4.0))
        .child(nav(2, "guitar", "Scale Guide"));
    if show_riffs {
        sidebar = sidebar.child(nav(3, "ui-tones", "Riff Library"));
    }
    if show_pt {
        sidebar = sidebar.child(nav(4, "ui-jam", "Practice Tool"));
    }

    let eff_sec = match s.jam_section {
        0 if show_bt => 0,
        1 if show_bt => 1,
        3 if show_riffs => 3,
        4 if show_pt => 4,
        _ => 2,
    };

    let main_view = match eff_sec {
        0 => build_backing_tracks_section(s, theme, false),
        1 => build_backing_tracks_section(s, theme, true),
        2 => build_scale_guide_section(s, theme),
        3 => build_riff_library_section(s, theme),
        _ => build_practice_tool_section(s, theme),
    };

    row()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(sidebar)
        .child(el().w(1.0).h_full().fill(theme.border()))
        .child(col().grow(1.0).min_w(0.0).h_full().min_h(0.0).child(main_view))
}

// ── Section 0 & 1: Backing Tracks Search & Favourites ──────────────────────────

fn build_backing_tracks_section(s: &AppState, theme: &Theme, favs_only: bool) -> El {
    let list = if favs_only {
        &s.client.ext.backing_favorites
    } else {
        &s.client.ext.backing_tracks
    };

    let mut content = col().w_full().gap(10.0);
    if !favs_only {
        let has_yt_key = !s.client.ext.setting_str("jam.youtubeApiKey", "").trim().is_empty();
        content = content.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .max_w(420.0)
                        .h(30.0)
                        .px(10.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(icon_el(&s.assets, "ui-search", 12.5, theme.text_muted()))
                        .child(
                            text_input(&s.jam_backing_search, theme.ui_font(11.5, 400.0))
                                .label("Search backing tracks")
                                .placeholder("e.g. A minor blues rock guitar backing track…", theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.jam_backing_search),
                        ),
                )
                .child(skinned_button("jam/bt-go", theme, &s.assets, ButtonLook::Primary, Some("ui-search"), Some("Search"), None, 30.0, 11.0, false, |s| {
                    let q = s.jam_backing_search.text.clone();
                    s.proto.fetch_backing_tracks(&mut s.client, &q);
                })),
        );
        if !has_yt_key {
            content = content.child(
                row()
                    .w_full()
                    .padding(10.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(text("YouTube API Key").font(theme.ui_font(10.5, 700.0)).color(theme.text_secondary()))
                    .child(
                        row()
                            .grow(1.0)
                            .h(26.0)
                            .px(8.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.youtube_api_key_edit, theme.ui_font(11.0, 400.0))
                                    .label("YouTube Data API v3 key")
                                    .placeholder("Paste YouTube Data API v3 key…", theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.youtube_api_key_edit),
                            ),
                    )
                    .child(skinned_button("jam/yt-save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save Key"), None, 26.0, 10.5, false, |s| {
                        let key = s.youtube_api_key_edit.text.trim().to_string();
                        if !key.is_empty() {
                            s.proto.set_app_setting(&mut s.client, "jam.youtubeApiKey", json!(key));
                            s.client.ext.backing_error.clear();
                            s.client.toast = Some("Saved YouTube API key".to_string());
                        }
                    })),
            );
        }
    }

    if s.client.ext.backing_loading {
        content = content.child(text("Searching backing tracks…").font(theme.ui_font(12.0, 500.0)).color(theme.text_muted()));
    } else if !s.client.ext.backing_error.is_empty() && !favs_only {
        content = content.child(text(format!("Search note: {}", s.client.ext.backing_error)).font(theme.ui_font(11.5, 500.0)).color(theme.warning()));
    }

    if list.is_empty() {
        let presets = [
            ("E Minor Metal Backing Track", "E minor · 130 BPM"),
            ("A Minor Slow Blues Backing Track", "A minor · 75 BPM"),
            ("G Major Classic Rock Jam Track", "G major · 115 BPM"),
            ("D Dorian Funk Fusion Groove", "D dorian · 105 BPM"),
        ];
        let mut quick = row().w_full().gap(8.0).wrap();
        for (q, sub) in presets {
            quick = quick.child(
                col()
                    .key(format!("jam/bt-q/{q}"))
                    .w(230.0)
                    .padding(12.0)
                    .gap(4.0)
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.jam_backing_search = rune::TextEdit::new(q);
                        s.proto.fetch_backing_tracks(&mut s.client, q);
                    })
                    .child(text(q).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                    .child(text(sub).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted())),
            );
        }
        content = content.child(
            col()
                .w_full()
                .gap(12.0)
                .child(text(if favs_only { "No favourite backing tracks pinned yet." } else { "Quick Jam Searches" }).font(theme.ui_font(12.0, 600.0)).color(theme.text_secondary()))
                .child(if favs_only { el() } else { quick }),
        );
    } else {
        for v in list {
            let v_fav = v.clone();
            let vid = v.video_id.clone();
            let is_fav = s.client.ext.backing_favorites.iter().any(|x| x.video_id == v.video_id);
            content = content.child(
                row()
                    .key(format!("jam/bt/{}", v.video_id))
                    .w_full()
                    .px(12.0)
                    .py(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(text(v.title.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.text()).truncate())
                            .child(text(v.channel.as_str()).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted())),
                    )
                    .child(skinned_button(&format!("jam/bt-fav/{}", v.video_id), theme, &s.assets, if is_fav { ButtonLook::Active } else { ButtonLook::Tool }, Some(if is_fav { "ui-heart-filled" } else { "ui-heart" }), None, Some(26.0), 26.0, 12.0, false, move |s| {
                        if let Some(pos) = s.client.ext.backing_favorites.iter().position(|x| x.video_id == v_fav.video_id) {
                            s.client.ext.backing_favorites.remove(pos);
                        } else {
                            s.client.ext.backing_favorites.push(v_fav.clone());
                        }
                        let fav_json: Vec<_> = s
                            .client
                            .ext
                            .backing_favorites
                            .iter()
                            .map(|f| json!({ "videoId": f.video_id, "title": f.title, "channel": f.channel, "thumbnailUrl": f.thumbnail_url }))
                            .collect();
                        s.proto.set_app_setting(&mut s.client, "jam.youtubeFavorites", json!(fav_json));
                    }))
                    .child(skinned_button(&format!("jam/bt-play/{}", v.video_id), theme, &s.assets, ButtonLook::Primary, Some("ui-play"), Some("Play"), None, 26.0, 10.5, false, move |s| {
                        s.proto.open_url(&format!("https://www.youtube.com/watch?v={vid}"));
                    })),
            );
        }
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

// ── Section 2: Scale Guide (Interactive Fretboard + Chord Wheel) ───────────────

fn build_scale_guide_section(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;

    let mode_btn = |id: &'static str, lbl: &'static str| {
        skinned_button(&format!("sg/m/{id}"), theme, &s.assets, if sg.mode == id { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 11.0, false, move |s| {
            s.client.ext.scale_guide.mode = id.to_string();
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
        })
    };

    // 12 chromatic keys strip
    let mut keys_row = row().w_full().gap(4.0).wrap();
    for k in &sg.keys {
        let active = sg.key == *k;
        let kc = k.clone();
        keys_row = keys_row.child(skinned_button(&format!("sg/k/{k}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(k.as_str()), Some(34.0), 26.0, 10.5, false, move |s| {
            s.client.ext.scale_guide.key = kc.clone();
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
        }));
    }

    // Scale / Chord selector chips (horizontally scrollable strip so fretboard stays in view)
    let mut pattern_row = row().w_full().min_w(0.0).gap(5.0).scroll_x();
    if sg.mode == "chord" {
        for (cid, cname) in &sg.chords {
            let active = sg.chord == *cid;
            let cid_c = cid.clone();
            pattern_row = pattern_row.child(skinned_button(&format!("sg/ch/{cid}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(cname.as_str()), None, 24.0, 10.5, false, move |s| {
                s.client.ext.scale_guide.chord = cid_c.clone();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }));
        }
    } else {
        for (sid, sname) in &sg.scales {
            let active = sg.scale == *sid;
            let sid_c = sid.clone();
            pattern_row = pattern_row.child(skinned_button(&format!("sg/sc/{sid}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(sname.as_str()), None, 24.0, 10.5, false, move |s| {
                s.client.ext.scale_guide.scale = sid_c.clone();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }));
        }
    }

    // Tuning, Capo & Position controls
    let mut tuning_row = row().w_full().center_y().gap(6.0).wrap();
    if !sg.tunings.is_empty() {
        tuning_row = tuning_row.child(text("TUNING").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()));
        for (tid, tname) in sg.tunings.iter().take(6) {
            let active = sg.tuning == *tid;
            let tid_c = tid.clone();
            tuning_row = tuning_row.child(skinned_button(&format!("sg/tun/{tid}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(tname.as_str()), None, 22.0, 9.5, false, move |s| {
                s.client.ext.scale_guide.tuning = tid_c.clone();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }));
        }
    }
    tuning_row = tuning_row
        .child(spacer())
        .child(text(format!("CAPO {}", sg.capo)).font(theme.ui_font(9.5, 700.0)).color(theme.text_secondary()))
        .child(skinned_button("sg/capo-", theme, &s.assets, ButtonLook::Tool, None, Some("−"), Some(22.0), 22.0, 10.5, sg.capo <= 0, |s| {
            s.client.ext.scale_guide.capo = (s.client.ext.scale_guide.capo - 1).clamp(0, 12);
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
        }))
        .child(skinned_button("sg/capo+", theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(22.0), 22.0, 10.5, sg.capo >= 12, |s| {
            s.client.ext.scale_guide.capo = (s.client.ext.scale_guide.capo + 1).clamp(0, 12);
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
        }))
        .child(text("POS").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()))
        .child({
            let pos_lbl = if sg.position <= 0 {
                "All".to_string()
            } else {
                format!("{}", sg.position)
            };
            skinned_button(
                "sg/pos",
                theme,
                &s.assets,
                if sg.position > 0 { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(pos_lbl.as_str()),
                None,
                22.0,
                9.5,
                false,
                |s| {
                    s.client.ext.scale_guide.position = (s.client.ext.scale_guide.position + 1) % 6;
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                },
            )
        });

    // Dots mode + Tuning + Left-handed + Listen
    let dots_btn = |id: &'static str, lbl: &'static str| {
        skinned_button(&format!("sg/d/{id}"), theme, &s.assets, if sg.dots_mode == id { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 24.0, 10.0, false, move |s| {
            s.client.ext.scale_guide.dots_mode = id.to_string();
        })
    };

    // Compute fretboard dots (use live engine `sg.dots` if present, otherwise instant local music theory calculation!)
    let dots = if !sg.dots.is_empty() {
        sg.dots.clone()
    } else {
        compute_local_scale_dots(&sg.key, &sg.scale, &sg.mode, &sg.chord)
    };

    // Progression & Arpeggio Style controls
    let mut prog_row = row().w_full().center_y().gap(5.0).wrap();
    prog_row = prog_row
        .child(text("PROGRESSION").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
        .child(skinned_button("sg/pr/none", theme, &s.assets, if sg.progression.is_empty() { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("None"), None, 22.0, 9.5, false, |s| {
            s.client.ext.scale_guide.progression.clear();
            s.client.ext.scale_guide.progression_step = 0;
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
            s.proto.save_scale_guide_settings(&mut s.client);
        }));
    for (pid, pname) in sg.progressions.iter().filter(|(id, _)| !id.is_empty()).take(8) {
        let active = sg.progression == *pid;
        let pid_c = pid.clone();
        prog_row = prog_row.child(skinned_button(&format!("sg/pr/{pid}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(pname.as_str()), None, 22.0, 9.5, false, move |s| {
            s.client.ext.scale_guide.progression = pid_c.clone();
            s.client.ext.scale_guide.progression_step = 0;
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
            s.proto.save_scale_guide_settings(&mut s.client);
        }));
    }
    if !sg.progression_chords.is_empty() {
        let count = sg.progression_chords.len() as i32;
        prog_row = prog_row
            .child(spacer())
            .child(skinned_button("sg/pr-prev", theme, &s.assets, ButtonLook::Tool, Some("ui-prev"), None, Some(22.0), 22.0, 10.0, false, move |s| {
                s.client.ext.scale_guide.progression_step = (s.client.ext.scale_guide.progression_step - 1).rem_euclid(count);
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }));
        for (idx, ch) in sg.progression_chords.iter().enumerate() {
            let active = sg.progression_step == idx as i32;
            prog_row = prog_row.child(skinned_button(&format!("sg/pr-s/{idx}"), theme, &s.assets, if active { ButtonLook::Primary } else { ButtonLook::Edged }, None, Some(ch.as_str()), None, 22.0, 9.5, false, move |s| {
                s.client.ext.scale_guide.progression_step = idx as i32;
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }));
        }
        prog_row = prog_row.child(skinned_button("sg/pr-next", theme, &s.assets, ButtonLook::Tool, Some("ui-next"), None, Some(22.0), 22.0, 10.0, false, move |s| {
            s.client.ext.scale_guide.progression_step = (s.client.ext.scale_guide.progression_step + 1) % count;
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
        }));
    }

    let arp_row = if sg.mode == "arpeggio" {
        let mut r = row()
            .w_full()
            .center_y()
            .gap(6.0)
            .wrap()
            .child(text("ARPEGGIO STYLE").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()));
        for (aid, albl) in [("sweep", "Sweep"), ("two", "2-Note / String"), ("box", "Box Position")] {
            let active = sg.arpeggio_style == aid;
            r = r.child(skinned_button(&format!("sg/arp/{aid}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(albl), None, 22.0, 9.5, false, move |s| {
                s.client.ext.scale_guide.arpeggio_style = aid.to_string();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
                s.proto.save_scale_guide_settings(&mut s.client);
            }));
        }
        r = r.child(skinned_button("sg/arp-slides", theme, &s.assets, if sg.arpeggio_slides { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Slides"), None, 22.0, 9.5, false, |s| {
            s.client.ext.scale_guide.arpeggio_slides = !s.client.ext.scale_guide.arpeggio_slides;
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
            s.proto.save_scale_guide_settings(&mut s.client);
        }));
        if !sg.arpeggio_string_choices.is_empty() {
            r = r.child(text("STRINGS").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()).pl(6.0));
            for &sc in &sg.arpeggio_string_choices {
                let active = sg.arpeggio_strings == sc;
                r = r.child(skinned_button(&format!("sg/as/{sc}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(&format!("{sc}")), Some(24.0), 22.0, 9.5, false, move |s| {
                    s.client.ext.scale_guide.arpeggio_strings = if active { 0 } else { sc };
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                    s.proto.save_scale_guide_settings(&mut s.client);
                }));
            }
        }
        r
    } else {
        el()
    };

    // Interactive Vector Fretboard (`#sg-neck`, N strings x 15 frets, supports Left-Handed flip!)
    let lh = sg.left_handed;
    let num_strings = sg.string_labels.len().clamp(4, 8);
    let neck_w = 880.0_f32;
    let neck_h = 222.0_f32;
    let pad_l = 44.0_f32;
    let pad_r = 18.0_f32;
    let pad_y = 24.0_f32;
    let pad_bottom = 42.0_f32;
    let frets = 15usize;
    let fret_w = (neck_w - pad_l - pad_r) / frets as f32;
    let str_gap = (neck_h - pad_y - pad_bottom) / (num_strings - 1).max(1) as f32;
    let strings_bottom = pad_y + (num_strings - 1) as f32 * str_gap;
    let strings_mid = pad_y + ((num_strings - 1) as f32 * 0.5) * str_gap;
    let fx = |v: f32| if lh { neck_w - v } else { v };

    let mut sh = Shape::new().view_box(neck_w, neck_h);
    // Fretboard nut
    let nut_x = fx(pad_l);
    sh = sh.line([nut_x, pad_y - 4.0], [nut_x, strings_bottom + 4.0], 5.0, LineCap::Butt, set_alpha(theme.text(), 0.72));
    // Fret wires & inlays
    for f in 1..=frets {
        let raw_x = pad_l + f as f32 * fret_w;
        let x = fx(raw_x);
        let mid_x = fx(raw_x - fret_w * 0.5);
        sh = sh.line([x, pad_y], [x, strings_bottom], 1.3, LineCap::Butt, set_alpha(theme.text(), 0.24));
        if matches!(f, 3 | 5 | 7 | 9 | 15) {
            sh = fill_circle(sh, [mid_x, strings_mid], 5.5, set_alpha(theme.text(), 0.14));
        } else if f == 12 {
            sh = fill_circle(sh, [mid_x, pad_y + str_gap * 1.5], 5.0, set_alpha(theme.text(), 0.16));
            sh = fill_circle(sh, [mid_x, strings_bottom - str_gap * 1.5], 5.0, set_alpha(theme.text(), 0.16));
        }
    }
    // Strings: visual row 0 (top) = thinnest (high e), visual row N-1 (bottom) = thickest (low E)
    for vis_row in 0..num_strings {
        let y = pad_y + vis_row as f32 * str_gap;
        let thick = 1.0 + vis_row as f32 * 0.42;
        sh = sh.line([fx(pad_l), y], [fx(neck_w - pad_r), y], thick, LineCap::Butt, set_alpha(theme.text_secondary(), 0.55));
    }

    let mut fretboard = el()
        .w(neck_w)
        .h(neck_h)
        .radius(10.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(canvas(sh).size(neck_w, neck_h));

    // String labels (left in right-handed, right in left-handed)
    for (st, lbl) in sg.string_labels.iter().take(num_strings).enumerate() {
        let vis_row = (num_strings - 1).saturating_sub(st);
        let y = pad_y + vis_row as f32 * str_gap - 8.0;
        let lx = if lh { neck_w - 22.0 } else { 10.0 };
        fretboard = fretboard.child(
            text(lbl.as_str())
                .font(theme.ui_font(10.5, 700.0))
                .color(theme.text_muted())
                .absolute(lx, y),
        );
    }

    // Fret numbers along bottom
    for f in [0usize, 3, 5, 7, 9, 12, 15] {
        let raw_x = if f == 0 { pad_l - 14.0 } else { pad_l + (f as f32 - 0.5) * fret_w };
        let x = fx(raw_x) - 5.0;
        fretboard = fretboard.child(
            text(format!("{f}"))
                .font(theme.ui_font(9.5, 600.0))
                .color(theme.text_muted())
                .absolute(x, strings_bottom + 18.0),
        );
    }

    // Clickable Note Dots on Fretboard
    for d in &dots {
        if d.fret < 0 || d.fret as usize > frets || d.string < 0 || d.string as usize >= num_strings {
            continue;
        }
        let raw_x = if d.fret == 0 {
            pad_l - 14.0
        } else {
            pad_l + (d.fret as f32 - 0.5) * fret_w
        };
        let x = fx(raw_x);
        let vis_row = (num_strings - 1).saturating_sub(d.string as usize);
        let y = pad_y + vis_row as f32 * str_gap;
        let fill = if d.is_root {
            theme.accent()
        } else if d.is_chord_tone {
            theme.warning()
        } else {
            theme.info_col()
        };
        let label = match sg.dots_mode.as_str() {
            "intervals" if !d.interval.is_empty() => d.interval.as_str(),
            "degrees" if !d.degree.is_empty() => d.degree.as_str(),
            _ => d.note.as_str(),
        };
        let midi = d.midi;
        let vol = sg.play_volume;
        fretboard = fretboard.child(
            el().key(format!("sg/dot/{}/{}", d.string, d.fret))
                .absolute(x - 11.0, y - 11.0)
                .size(22.0, 22.0)
                .radius(11.0)
                .center()
                .fill(fill)
                .border(1.5, Color::WHITE)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.proto.scale_guide_play_note(midi, vol);
                })
                .child(text(label).font(theme.ui_font(8.5, 800.0)).color(argb(0xFF12141A))),
        );
    }

    // Live Heard / Chord Wheel summary card
    let heard = &s.client.ext.tuner;
    let pretty_shape = {
        let raw = if sg.mode == "chord" { &sg.chord } else { &sg.scale };
        raw.split('_')
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut cs = w.chars();
                match cs.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), cs.as_str()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let pretty_mode = match sg.mode.as_str() {
        "chord" => "Chord",
        "arpeggio" => "Arpeggio",
        _ => "Scale",
    };
    let notes_str = if !sg.scale_notes.is_empty() {
        format!("Notes: {}", sg.scale_notes.join(" · "))
    } else {
        String::new()
    };
    // Clickable Diatonic Chord Pills (Scales mode -> jump to Chord mode)
    let mut diatonic_row = row().w_full().gap(5.0).wrap();
    if !sg.diatonic_details.is_empty() {
        diatonic_row = diatonic_row.child(text("DIATONIC:").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()));
        for (idx, (cname, numeral, quality, root_pc)) in sg.diatonic_details.iter().enumerate() {
            let q_c = quality.clone();
            let k_str = CHROMATIC[(*root_pc).rem_euclid(12) as usize].to_string();
            let lbl = if numeral.is_empty() { cname.clone() } else { format!("{numeral} ({cname})") };
            diatonic_row = diatonic_row.child(skinned_button(&format!("sg/dia/{idx}"), theme, &s.assets, ButtonLook::Tool, None, Some(&lbl), None, 20.0, 9.5, false, move |s| {
                s.client.ext.scale_guide.mode = "chord".to_string();
                s.client.ext.scale_guide.key = k_str.clone();
                s.client.ext.scale_guide.chord = q_c.clone();
                s.client.ext.scale_guide.progression.clear();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }));
        }
    } else if !sg.diatonic_chords.is_empty() {
        diatonic_row = diatonic_row.child(text(format!("Diatonic chords: {}", sg.diatonic_chords.join("  "))).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()));
    }

    // 12-spoke Chromatic Live Chord Wheel (`chordWheel.ts`)
    let wheel_sz = 92.0_f32;
    let wcx = wheel_sz * 0.5;
    let wcy = wheel_sz * 0.5;
    let root_pc = CHROMATIC.iter().position(|&n| n == sg.key).unwrap_or(0);
    let mut wsh = Shape::new().view_box(wheel_sz, wheel_sz);
    wsh = fill_circle(wsh, [wcx, wcy], 18.0, set_alpha(theme.text(), 0.06));
    let total_e: f32 = sg.live_chroma.iter().sum::<f32>().max(0.001);
    for i in 0..12usize {
        let pc = (root_pc + i) % 12;
        let ang = (i as f32 / 12.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let share = (sg.live_chroma[pc] / total_e).clamp(0.0, 1.0);
        let len = 18.0 + (share / 0.30).clamp(0.0, 1.0) * 22.0;
        let col = if i == 0 {
            theme.accent()
        } else if share > 0.10 {
            theme.warning()
        } else {
            set_alpha(theme.text_muted(), 0.35)
        };
        wsh = wsh.line(
            [wcx + ang.cos() * 18.0, wcy + ang.sin() * 18.0],
            [wcx + ang.cos() * len, wcy + ang.sin() * len],
            if share > 0.08 { 2.8 } else { 1.4 },
            LineCap::Round,
            col,
        );
    }
    let chord_wheel = el()
        .size(wheel_sz, wheel_sz)
        .center()
        .child(canvas(wsh).size(wheel_sz, wheel_sz))
        .child(text(sg.key.as_str()).font(theme.ui_font(11.0, 800.0)).color(theme.accent()));

    let summary_card = row()
        .w_full()
        .padding(12.0)
        .gap(16.0)
        .center_y()
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            col()
                .grow(1.0)
                .gap(5.0)
                .child(text(format!("{} {pretty_shape} ({pretty_mode})", sg.key)).font(theme.title_font(14.0)).color(theme.accent()))
                .child(text(if !sg.summary_text.is_empty() { sg.summary_text.clone() } else { "Click any fret dot to audition the note through your active guitar rig.".to_string() }).font(theme.ui_font(11.0, 400.0)).color(theme.text_secondary()))
                .child(if !notes_str.is_empty() {
                    text(notes_str).font(theme.ui_font(10.5, 600.0)).color(theme.text())
                } else {
                    el()
                })
                .child(diatonic_row),
        )
        .child(
            row()
                .padding(8.0)
                .gap(10.0)
                .center_y()
                .radius(8.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(chord_wheel)
                .child(
                    col()
                        .w(150.0)
                        .gap(3.0)
                        .child(text("CHORD WHEEL / LISTEN").font(theme.ui_font(8.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                        .child(text(if !heard.heard_chord.is_empty() { format!("Chord: {}", heard.heard_chord) } else if heard.detected { format!("Note: {}{}", heard.note_name, heard.octave) } else { "Play guitar to detect".to_string() }).font(theme.ui_font(11.5, 700.0)).color(theme.text()))
                        .child(if !heard.heard_key.is_empty() {
                            text(format!("Key: {}", heard.heard_key)).font(theme.ui_font(10.0, 500.0)).color(theme.accent())
                        } else {
                            el()
                        }),
                ),
        );

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("Scale Guide & Fretboard").font(theme.title_font(15.5)).color(theme.text()))
                .child(mode_btn("scale", "Scales"))
                .child(mode_btn("chord", "Chords"))
                .child(mode_btn("arpeggio", "Arpeggios"))
                .child(spacer())
                .child(skinned_button("sg/lh", theme, &s.assets, if sg.left_handed { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Left-Handed"), None, 26.0, 10.0, false, |s| {
                    s.client.ext.scale_guide.left_handed = !s.client.ext.scale_guide.left_handed;
                    s.proto.save_scale_guide_settings(&mut s.client);
                }))
                .child(skinned_button("sg/play", theme, &s.assets, ButtonLook::Primary, Some("ui-play"), Some("Play"), None, 26.0, 11.0, false, |s| {
                    s.proto.scale_guide_play(&s.client.ext.scale_guide);
                }))
                .child(skinned_button("sg/stop", theme, &s.assets, ButtonLook::Tool, Some("ui-stop"), None, Some(26.0), 26.0, 11.0, false, |s| {
                    s.proto.send("scaleGuide", json!({ "action": "stop" }));
                }))
                .child(skinned_button("sg/listen", theme, &s.assets, if sg.listen_enabled { ButtonLook::Active } else { ButtonLook::Edged }, Some("ui-tuner"), Some("Listen"), None, 26.0, 11.0, false, |s| {
                    let en = !s.client.ext.scale_guide.listen_enabled;
                    s.client.ext.scale_guide.listen_enabled = en;
                    s.proto.tuner_action("listen", json!({ "enabled": en, "chroma": en }));
                })),
        )
        .child(keys_row)
        .child(pattern_row)
        .child(prog_row)
        .child(arp_row)
        .child(tuning_row)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(text("DOTS").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
                .child(dots_btn("notes", "Notes"))
                .child(dots_btn("intervals", "Intervals"))
                .child(dots_btn("degrees", "Degrees"))
                .child(spacer())
                .child(text("Root").font(theme.ui_font(9.5, 700.0)).color(theme.accent()))
                .child(text("·").color(theme.text_muted()))
                .child(text("Chord Tone").font(theme.ui_font(9.5, 700.0)).color(theme.warning()))
                .child(text("·").color(theme.text_muted()))
                .child(text("Scale Tone").font(theme.ui_font(9.5, 700.0)).color(theme.info_col())),
        )
        .child(row().w_full().scroll_x().child(fretboard))
        .child(summary_card)
}

fn compute_local_scale_dots(key: &str, scale: &str, mode: &str, chord: &str) -> Vec<ScaleGuideDot> {
    let root_pc = CHROMATIC.iter().position(|&n| n == key).unwrap_or(4) as i32;
    let intervals: &[i32] = if mode == "chord" {
        match chord {
            "major" => &[0, 4, 7],
            "7" => &[0, 4, 7, 10],
            "maj7" => &[0, 4, 7, 11],
            "m7" => &[0, 3, 7, 10],
            "5" => &[0, 7],
            _ => &[0, 3, 7],
        }
    } else {
        match scale {
            "major_pentatonic" => &[0, 2, 4, 7, 9],
            "major" => &[0, 2, 4, 5, 7, 9, 11],
            "natural_minor" => &[0, 2, 3, 5, 7, 8, 10],
            "blues" => &[0, 3, 5, 6, 7, 10],
            "dorian" => &[0, 2, 3, 5, 7, 9, 10],
            "phrygian" => &[0, 1, 3, 5, 7, 8, 10],
            "lydian" => &[0, 2, 4, 6, 7, 9, 11],
            "mixolydian" => &[0, 2, 4, 5, 7, 9, 10],
            "harmonic_minor" => &[0, 2, 3, 5, 7, 8, 11],
            _ => &[0, 3, 5, 7, 10], // minor pentatonic
        }
    };
    let int_names = ["R", "b2", "2", "b3", "3", "4", "b5", "5", "b6", "6", "b7", "7"];
    // Standard tuning MIDI notes matching engine convention: string 0 = low E (40) .. string 5 = high e (64)
    let open_midi = [40, 45, 50, 55, 59, 64];
    let mut dots = Vec::new();
    for (st, &base) in open_midi.iter().enumerate() {
        for fret in 0..=15 {
            let midi = base + fret;
            let pc = midi % 12;
            let rel = (pc - root_pc + 12) % 12;
            if let Some(deg_idx) = intervals.iter().position(|&iv| iv == rel) {
                dots.push(ScaleGuideDot {
                    string: st as i32,
                    fret,
                    midi,
                    note: CHROMATIC[pc as usize].to_string(),
                    interval: int_names[rel as usize].to_string(),
                    degree: format!("{}", deg_idx + 1),
                    is_root: rel == 0,
                    is_chord_tone: matches!(rel, 3 | 4 | 7 | 10 | 11),
                    finger: 0,
                    order: deg_idx as i32,
                });
            }
        }
    }
    dots
}

// ── Section 3: Riff Library (`jam-panel.html` + `riffLibrary.ts`) ──────────────

fn build_riff_library_section(s: &AppState, theme: &Theme) -> El {
    let q = s.jam_riff_search.text.to_lowercase();
    let filtered: Vec<_> = s
        .client
        .ext
        .riffs
        .riffs
        .iter()
        .filter(|r| match s.jam_riff_filter {
            1 => r.favorite,
            2 => !r.used,
            _ => true,
        })
        .filter(|r| q.is_empty() || r.title.to_lowercase().contains(&q) || r.notes.to_lowercase().contains(&q))
        .collect();

    let fbtn = |idx: usize, lbl: &'static str| {
        skinned_button(&format!("riff/f/{idx}"), theme, &s.assets, if s.jam_riff_filter == idx { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| s.jam_riff_filter = idx)
    };

    let use_riff_preset = s.client.ext.riffs.use_preset_on_playback;
    let mut list = col().w_full().gap(8.0);
    for r in &filtered {
        let active_take_id = s
            .client
            .ext
            .riffs
            .selected_takes
            .get(&r.id)
            .cloned()
            .filter(|tid| r.takes.iter().any(|t| &t.id == tid))
            .unwrap_or_else(|| r.take_id.clone());
        let playing = s.client.ext.riffs.playing_take_id == active_take_id;
        let tid_play = active_take_id.clone();
        let tid_edit = active_take_id.clone();
        let tid_loop = active_take_id.clone();
        let tid_exp = active_take_id.clone();
        let rid_fav = r.id.clone();
        let rid_used = r.id.clone();
        let rid_del = r.id.clone();
        let title_edit = r.title.clone();
        let notes_edit = r.notes.clone();
        let tags_edit = r.tags.join(", ");
        let fav = r.favorite;
        let used = r.used;

        let mut take_chips = row().gap(4.0).wrap();
        if r.takes.len() > 1 {
            for (ti, tk) in r.takes.iter().enumerate() {
                let is_sel = tk.id == active_take_id;
                let rid_c = r.id.clone();
                let tid_c = tk.id.clone();
                take_chips = take_chips.child(skinned_button(
                    &format!("riff/tk/{}/{ti}", r.id),
                    theme,
                    &s.assets,
                    if is_sel { ButtonLook::Active } else { ButtonLook::Tool },
                    None,
                    Some(&format!("Take {}", ti + 1)),
                    None,
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        s.client.ext.riffs.selected_takes.insert(rid_c.clone(), tid_c.clone());
                    },
                ));
            }
        }

        list = list.child(
            col()
                .key(format!("riff/row/{}", r.id))
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(skinned_button(&format!("riff/play/{}", r.id), theme, &s.assets, if playing { ButtonLook::Active } else { ButtonLook::Primary }, Some(if playing { "ui-stop" } else { "ui-play" }), None, Some(28.0), 28.0, 12.0, false, move |s| {
                            if s.client.ext.riffs.playing_take_id == tid_play {
                                s.client.ext.riffs.playing_take_id.clear();
                                s.proto.send("stopDemoAudio", json!({}));
                            } else {
                                s.client.ext.riffs.playing_take_id = tid_play.clone();
                                s.proto.send("previewRiffTake", json!({ "takeId": tid_play, "useRiffPreset": s.client.ext.riffs.use_preset_on_playback }));
                            }
                        }))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(text(r.title.as_str()).font(theme.title_font(12.5)).color(theme.text()).truncate())
                                .child(text(format!("{:.0} BPM · {}/{} · {:.1}s{}", r.tempo_bpm, r.time_sig_num, r.time_sig_den, r.duration_sec, if r.takes.len() > 1 { format!(" · {} takes", r.takes.len()) } else { String::new() })).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted())),
                        )
                        .child({
                            let rid_edit = r.id.clone();
                            skinned_button(&format!("riff/edit/{}", r.id), theme, &s.assets, ButtonLook::Edged, Some("ui-edit"), Some("Trim/Edit"), None, 24.0, 9.5, false, move |s| {
                                s.client.ext.riffs.capture.editing_riff_id = rid_edit.clone();
                                s.client.ext.riffs.capture.editing_take_id = tid_edit.clone();
                                s.jam_riff_save_title = rune::TextEdit::new(&title_edit);
                                s.riff_save_tags = rune::TextEdit::new(&tags_edit);
                                s.riff_save_notes = rune::TextEdit::new(&notes_edit);
                                s.proto.send("loadRiffTakeForEdit", json!({ "takeId": tid_edit }));
                                s.jam_riff_capture_open = true;
                            })
                        })
                        .child(if s.client.ext.feature_enabled("looper") && s.client.ext.looper.available {
                            skinned_button(&format!("riff/loop/{}", r.id), theme, &s.assets, ButtonLook::Tool, Some("ui-loop"), None, Some(24.0), 24.0, 11.0, false, move |s| {
                                s.proto.send("addRiffAsLooperLayer", json!({ "takeId": tid_loop }));
                                s.client.toast = Some("Sent riff to Looper".to_string());
                            })
                        } else {
                            el()
                        })
                        .child(skinned_button(&format!("riff/used/{}", r.id), theme, &s.assets, if used { ButtonLook::Active } else { ButtonLook::Tool }, None, Some(if used { "Used" } else { "Unused" }), None, 24.0, 9.5, false, move |s| {
                            s.proto.send("markRiffUsed", json!({ "riffId": rid_used, "used": !used, "songTitle": "" }));
                        }))
                        .child(skinned_button(&format!("riff/fav/{}", r.id), theme, &s.assets, if fav { ButtonLook::Active } else { ButtonLook::Tool }, Some(if fav { "ui-heart-filled" } else { "ui-heart" }), None, Some(24.0), 24.0, 11.5, false, move |s| {
                            s.proto.send("setRiffFavorite", json!({ "riffId": rid_fav, "favorite": !fav }));
                        }))
                        .child(skinned_button(&format!("riff/exp/{}", r.id), theme, &s.assets, ButtonLook::Edged, None, Some("Export WAV"), None, 24.0, 10.0, false, move |s| {
                            s.proto.send("exportRiffTake", json!({ "takeId": tid_exp, "mode": "rendered" }));
                        }))
                        .child(skinned_button(&format!("riff/del/{}", r.id), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(24.0), 24.0, 11.5, false, move |s| {
                            s.proto.send("deleteRiff", json!({ "riffId": rid_del }));
                        })),
                )
                .child(if r.takes.len() > 1 { take_chips } else { el() }),
        );
    }
    if filtered.is_empty() {
        list = list.child(el().w_full().py(32.0).center().child(text("No riffs recorded yet. Click '● New Riff' or 'Import WAV' to start your Riff Library.").font(theme.ui_font(12.0, 500.0)).color(theme.text_muted())));
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("Riff Library").font(theme.title_font(15.5)).color(theme.text()))
                .child(spacer())
                .child(skinned_button("riff/use-p", theme, &s.assets, if use_riff_preset { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Use Riff Preset"), None, 26.0, 10.0, false, move |s| {
                    let next = !use_riff_preset;
                    s.client.ext.riffs.use_preset_on_playback = next;
                    s.proto.set_app_setting(&mut s.client, "riffLibrary.usePresetOnPlayback", json!(next));
                }))
                .child(skinned_button("riff/new", theme, &s.assets, ButtonLook::Primary, None, Some("● New Riff"), None, 28.0, 11.0, false, |s| {
                    s.client.ext.riffs.capture.editing_riff_id.clear();
                    s.client.ext.riffs.capture.editing_take_id.clear();
                    s.jam_riff_save_title = rune::TextEdit::new("New Riff");
                    s.riff_save_tags = rune::TextEdit::new("");
                    s.riff_save_notes = rune::TextEdit::new("");
                    s.jam_riff_capture_open = true;
                }))
                .child(skinned_button("riff/import", theme, &s.assets, ButtonLook::Edged, Some("ui-new"), Some("Import WAV…"), None, 28.0, 11.0, false, |s| {
                    s.proto.send("browseRiffImportFile", json!({ "tempoBpm": s.client.ext.metronome.bpm, "timeSigNum": 4, "timeSigDen": 4 }));
                })),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .max_w(280.0)
                        .h(28.0)
                        .px(8.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(icon_el(&s.assets, "ui-search", 12.0, theme.text_muted()))
                        .child(
                            text_input(&s.jam_riff_search, theme.ui_font(11.5, 400.0))
                                .label("Search riffs")
                                .placeholder("Search riffs…", theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.jam_riff_search),
                        ),
                )
                .child(fbtn(0, "All"))
                .child(fbtn(1, "Favourites"))
                .child(fbtn(2, "Unused")),
        )
        .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list))
}

// ── Section 4: Practice Tool (Waveform, Speed/Pitch, Stems, Smart Metronome) ───

fn build_practice_tool_section(s: &AppState, theme: &Theme) -> El {
    let pt = &s.client.ext.practice;
    let playing = pt.transport == "playing";

    // Waveform canvas
    let ww = 780.0_f32;
    let wh = 76.0_f32;
    let mid = wh * 0.5;
    let mut sh = Shape::new().view_box(ww, wh);
    sh = sh.line([0.0, mid], [ww, mid], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.14));
    if !pt.waveform_peaks.is_empty() {
        let n = pt.waveform_peaks.len().max(1);
        for (i, &pk) in pt.waveform_peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * ww;
            let amp = pk.clamp(0.0, 1.0) * (wh * 0.44);
            sh = sh.line([x, mid - amp], [x, mid + amp], 1.6, LineCap::Butt, theme.accent());
        }
    }
    if pt.duration_sec > 0.01 {
        if pt.loop_end_sec > pt.loop_start_sec {
            let ax = ((pt.loop_start_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
            let bx = ((pt.loop_end_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
            sh = sh.fill(
                vec![[ax, 0.0], [bx, 0.0], [bx, wh], [ax, wh]],
                set_alpha(theme.accent(), 0.20),
            );
            sh = sh.line([ax, 0.0], [ax, wh], 2.0, LineCap::Butt, theme.accent());
            sh = sh.line([bx, 0.0], [bx, wh], 2.0, LineCap::Butt, theme.accent());
        }
        let px = ((pt.position_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
        sh = sh.line([px, 0.0], [px, wh], 2.0, LineCap::Butt, Color::WHITE);
    }

    let speed_chip = |ratio: f64, lbl: &'static str| {
        let active = (pt.speed - ratio).abs() < 0.02;
        skinned_button(&format!("pt/spd/{lbl}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 24.0, 10.0, false, move |s| {
            s.client.ext.practice.speed = ratio;
            s.proto.practice_cmd("setPracticeToolSpeed", json!({ "ratio": ratio }));
        })
    };

    let sub_tab = |idx: usize, lbl: &'static str| {
        skinned_button(&format!("pt/sub/{idx}"), theme, &s.assets, if s.jam_practice_tab == idx { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| s.jam_practice_tab = idx)
    };

    let sub_body = match s.jam_practice_tab {
        0 => {
            // Loop A/B creation, activation, editing, and persistence
            let has_file = !pt.file_path.is_empty() && pt.duration_sec > 0.25;
            let a_sec = pt.loop_start_sec;
            let b_sec = pt.loop_end_sec;
            let mut lcol = col().w_full().gap(8.0).child(
                row()
                    .w_full()
                    .padding(10.0)
                    .gap(6.0)
                    .center_y()
                    .wrap()
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(skinned_button("pt/set-a", theme, &s.assets, ButtonLook::Edged, None, Some(&format!("Set A ({a_sec:.1}s)")), None, 24.0, 10.0, !has_file, |s| {
                        let pos = s.client.ext.practice.position_sec;
                        let dur = s.client.ext.practice.duration_sec;
                        s.client.ext.practice.loop_start_sec = pos;
                        if s.client.ext.practice.loop_end_sec <= pos + 0.25 {
                            s.client.ext.practice.loop_end_sec = (pos + 8.0).min(dur);
                        }
                        let a = s.client.ext.practice.loop_start_sec;
                        let b = s.client.ext.practice.loop_end_sec;
                        if b > a + 0.25 {
                            s.client.ext.practice.looping = true;
                            s.proto.practice_cmd("setPracticeToolLoopRegion", json!({ "startSec": a, "endSec": b, "restart": false }));
                        }
                    }))
                    .child(skinned_button("pt/set-b", theme, &s.assets, ButtonLook::Edged, None, Some(&format!("Set B ({b_sec:.1}s)")), None, 24.0, 10.0, !has_file, |s| {
                        let pos = s.client.ext.practice.position_sec;
                        if pos > s.client.ext.practice.loop_start_sec + 0.25 {
                            s.client.ext.practice.loop_end_sec = pos;
                            let a = s.client.ext.practice.loop_start_sec;
                            s.client.ext.practice.looping = true;
                            s.proto.practice_cmd("setPracticeToolLoopRegion", json!({ "startSec": a, "endSec": pos, "restart": false }));
                        }
                    }))
                    .child(skinned_button("pt/clr-ab", theme, &s.assets, ButtonLook::Tool, None, Some("Clear A/B"), None, 24.0, 10.0, b_sec <= a_sec, |s| {
                        s.client.ext.practice.loop_start_sec = 0.0;
                        s.client.ext.practice.loop_end_sec = 0.0;
                        s.client.ext.practice.active_loop_idx = None;
                        s.client.ext.practice.looping = false;
                        s.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                        s.proto.practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                    }))
                    .child(
                        row().w(140.0).h(24.0).px(8.0).center_y().radius(5.0).fill(theme.input()).border(1.0, theme.border()).child(
                            text_input(&s.practice_loop_name, theme.ui_font(11.0, 400.0))
                                .label("Loop name")
                                .placeholder("Loop name…", theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.practice_loop_name),
                        ),
                    )
                    .child(skinned_button("pt/save-ab", theme, &s.assets, ButtonLook::Primary, Some("ui-plus"), Some("Save Loop"), None, 24.0, 10.0, !has_file || b_sec <= a_sec + 0.25, |s| {
                        let name = s.practice_loop_name.text.trim().to_string();
                        let label = if name.is_empty() { format!("Loop {}", s.client.ext.practice.saved_loops.len() + 1) } else { name };
                        let a = s.client.ext.practice.loop_start_sec;
                        let b = s.client.ext.practice.loop_end_sec;
                        s.client.ext.practice.saved_loops.push(PracticeLoopItem { name: label, start_sec: a, end_sec: b });
                        s.proto.save_practice_loops(&mut s.client);
                        s.client.toast = Some("Saved practice loop".to_string());
                    })),
            );
            for (i, lp) in pt.saved_loops.iter().enumerate() {
                let start = lp.start_sec;
                let end = lp.end_sec;
                let is_active = pt.active_loop_idx == Some(i) && pt.looping;
                lcol = lcol.child(
                    row()
                        .key(format!("pt/lp/{i}"))
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(if is_active { theme.accent_tint() } else { theme.card() })
                        .border(1.0, if is_active { theme.accent() } else { theme.border() })
                        .child(text(lp.name.as_str()).font(theme.ui_font(11.5, 600.0)).color(if is_active { theme.accent() } else { theme.text() }).grow(1.0))
                        .child(text(format!("{start:.1}s – {end:.1}s")).font(theme.ui_font(10.5, 500.0)).color(theme.text_muted()))
                        .child(skinned_button(&format!("pt/lp-go/{i}"), theme, &s.assets, if is_active { ButtonLook::Active } else { ButtonLook::Primary }, Some(if is_active { "ui-stop" } else { "ui-play" }), Some(if is_active { "Active" } else { "Loop" }), None, 22.0, 10.0, false, move |s| {
                            if is_active {
                                s.client.ext.practice.active_loop_idx = None;
                                s.client.ext.practice.looping = false;
                                s.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                                s.proto.practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                            } else {
                                s.client.ext.practice.active_loop_idx = Some(i);
                                s.client.ext.practice.looping = true;
                                s.client.ext.practice.loop_start_sec = start;
                                s.client.ext.practice.loop_end_sec = end;
                                s.proto.practice_cmd("setPracticeToolLoopRegion", json!({ "startSec": start, "endSec": end, "restart": true }));
                            }
                        }))
                        .child(skinned_button(&format!("pt/lp-del/{i}"), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(22.0), 22.0, 10.0, false, move |s| {
                            if i < s.client.ext.practice.saved_loops.len() {
                                s.client.ext.practice.saved_loops.remove(i);
                                s.client.ext.practice.active_loop_idx = None;
                                s.proto.save_practice_loops(&mut s.client);
                            }
                        })),
                );
            }
            if pt.saved_loops.is_empty() {
                lcol = lcol.child(text("Set A & B points during playback and click Save Loop to store named practice sections.").font(theme.ui_font(11.0, 400.0)).color(theme.text_muted()));
            }
            lcol
        }
        1 => {
            let staves = pt.tab_staves.as_str();
            let mut sync_list = row().w_full().gap(5.0).wrap();
            for (si, (bar, _occ, _pos, ms)) in pt.tab_sync_points.iter().enumerate() {
                sync_list = sync_list.child(
                    el().px(6.0).py(2.0).radius(4.0).fill(theme.input()).border(1.0, theme.border())
                        .child(text(format!("Bar {} @ {:.2}s", bar + 1, ms / 1000.0)).font(theme.ui_font(9.5, 600.0)).color(theme.text_secondary())),
                );
                if si >= 15 {
                    break;
                }
            }
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(text(if pt.tab_file_name.is_empty() { "No tablature loaded (.gp, .gpx, .musicxml, .xml, .atex)".to_string() } else { format!("{} ({:.1} KB)", pt.tab_file_name, pt.tab_data_len as f64 / 1024.0) }).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                        .child(spacer())
                        .child(skinned_button("pt/open-tab", theme, &s.assets, ButtonLook::Primary, Some("ui-folder"), Some("Open Tab…"), None, 26.0, 11.0, false, |s| {
                            s.proto.practice_cmd("browsePracticeToolTab", json!({}));
                        })),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .wrap()
                        .child(text("VIEW").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()))
                        .child(skinned_button("pt/st-tab", theme, &s.assets, if staves == "tab" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Tab"), None, 22.0, 9.5, false, |s| {
                            s.client.ext.practice.tab_staves = "tab".to_string();
                            s.proto.set_app_setting(&mut s.client, "practiceTool.tabStaves", json!("tab"));
                        }))
                        .child(skinned_button("pt/st-both", theme, &s.assets, if staves == "scoretab" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Score + Tab"), None, 22.0, 9.5, false, |s| {
                            s.client.ext.practice.tab_staves = "scoretab".to_string();
                            s.proto.set_app_setting(&mut s.client, "practiceTool.tabStaves", json!("scoretab"));
                        }))
                        .child(skinned_button("pt/st-score", theme, &s.assets, if staves == "score" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Score"), None, 22.0, 9.5, false, |s| {
                            s.client.ext.practice.tab_staves = "score".to_string();
                            s.proto.set_app_setting(&mut s.client, "practiceTool.tabStaves", json!("score"));
                        }))
                        .child(spacer())
                        .child(skinned_button("pt/sync-add", theme, &s.assets, ButtonLook::Edged, Some("ui-plus"), Some("Mark Bar Sync"), None, 22.0, 9.5, pt.tab_file_name.is_empty(), |s| {
                            let next_bar = s.client.ext.practice.tab_sync_points.len() as i32;
                            let ms = s.client.ext.practice.position_sec * 1000.0;
                            s.client.ext.practice.tab_sync_points.push((next_bar, 0, 0.0, ms));
                        }))
                        .child(skinned_button("pt/sync-m", theme, &s.assets, ButtonLook::Tool, None, Some("-10ms"), None, 22.0, 9.5, pt.tab_sync_points.is_empty(), |s| {
                            for sp in &mut s.client.ext.practice.tab_sync_points {
                                sp.3 = (sp.3 - 10.0).max(0.0);
                            }
                        }))
                        .child(skinned_button("pt/sync-p", theme, &s.assets, ButtonLook::Tool, None, Some("+10ms"), None, 22.0, 9.5, pt.tab_sync_points.is_empty(), |s| {
                            for sp in &mut s.client.ext.practice.tab_sync_points {
                                sp.3 += 10.0;
                            }
                        })),
                )
                .child(if !pt.tab_error.is_empty() {
                    text(pt.tab_error.as_str()).font(theme.ui_font(10.5, 600.0)).color(theme.error())
                } else if !pt.tab_sync_points.is_empty() {
                    sync_list
                } else {
                    text("Load a Guitar Pro (.gp/.gpx), MusicXML, or alphaTex score and drop bar sync markers to follow playback.").font(theme.ui_font(10.5, 400.0)).color(theme.text_muted())
                })
        }
        2 => {
            // Stems & Beat (Smart Metronome + Quick Mix Macros + 6-Stem Separation Mixer)
            let sm = &pt.smart_metro;
            let mut stems_row = row().w_full().gap(8.0);
            for st in &pt.stems {
                let name = st.name.clone();
                let key = name.to_lowercase();
                let muted = st.muted;
                let solo = st.solo;
                let gain = st.gain;
                let k1 = key.clone();
                let k2 = key.clone();
                let k3 = key.clone();
                let k4 = key.clone();
                stems_row = stems_row.child(
                    col()
                        .key(format!("pt/stem/{key}"))
                        .grow(1.0)
                        .min_w(0.0)
                        .padding(8.0)
                        .gap(6.0)
                        .items_center()
                        .radius(8.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(text(name).font(theme.ui_font(10.5, 700.0)).color(theme.text()))
                        .child(
                            row()
                                .center_y()
                                .gap(4.0)
                                .child(skinned_button(&format!("pt/sg-/{key}"), theme, &s.assets, ButtonLook::Tool, None, Some("−"), Some(20.0), 20.0, 10.0, false, move |s| {
                                    let next = (gain - 0.1).clamp(0.0, 2.0);
                                    s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": k3, "gain": next }));
                                }))
                                .child(text(format!("{:.0}%", gain * 100.0)).font(theme.ui_font(10.0, 600.0)).color(theme.accent()))
                                .child(skinned_button(&format!("pt/sg+/{key}"), theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(20.0), 20.0, 10.0, false, move |s| {
                                    let next = (gain + 0.1).clamp(0.0, 2.0);
                                    s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": k4, "gain": next }));
                                })),
                        )
                        .child(
                            row()
                                .gap(4.0)
                                .child(skinned_button(&format!("pt/sm/{key}"), theme, &s.assets, if muted { ButtonLook::Unsaved } else { ButtonLook::Tool }, None, Some("M"), Some(24.0), 22.0, 9.5, false, move |s| {
                                    s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": k1, "muted": !muted }));
                                }))
                                .child(skinned_button(&format!("pt/ss/{key}"), theme, &s.assets, if solo { ButtonLook::Active } else { ButtonLook::Tool }, None, Some("S"), Some(24.0), 22.0, 9.5, false, move |s| {
                                    s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": k2, "solo": !solo }));
                                })),
                        ),
                );
            }
            let stems_busy = matches!(pt.stems_status.as_str(), "separating" | "downloading" | "running");
            let mut stems_col = col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .padding(10.0)
                        .gap(8.0)
                        .center_y()
                        .wrap()
                        .radius(8.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(text("SMART METRONOME").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
                        .child(toggle_switch("pt/sm-on", theme, sm.enabled, false, |s| {
                            let en = !s.client.ext.practice.smart_metro.enabled;
                            s.proto.practice_cmd("setPracticeToolSmartMetronome", json!({ "enabled": en }));
                        }))
                        .child(text(if sm.valid { format!("{:.1} BPM ({}/{})", sm.effective_bpm, sm.time_sig_num, sm.time_sig_den) } else { "Load track to detect beat grid".to_string() }).font(theme.ui_font(11.0, 600.0)).color(theme.accent()))
                        .child(skinned_button("pt/sm-half", theme, &s.assets, ButtonLook::Tool, None, Some("÷2"), None, 22.0, 9.5, !sm.valid, |s| {
                            s.proto.practice_cmd("setPracticeToolSmartMetronome", json!({ "halfTime": true }));
                        }))
                        .child(skinned_button("pt/sm-dbl", theme, &s.assets, ButtonLook::Tool, None, Some("×2"), None, 22.0, 9.5, !sm.valid, |s| {
                            s.proto.practice_cmd("setPracticeToolSmartMetronome", json!({ "doubleTime": true }));
                        }))
                        .child(skinned_button("pt/sm-n-", theme, &s.assets, ButtonLook::Tool, None, Some("◀ Beat"), None, 22.0, 9.5, !sm.valid, |s| {
                            s.proto.practice_cmd("setPracticeToolSmartMetronome", json!({ "nudgeBeats": -1 }));
                        }))
                        .child(skinned_button("pt/sm-n+", theme, &s.assets, ButtonLook::Tool, None, Some("Beat ▶"), None, 22.0, 9.5, !sm.valid, |s| {
                            s.proto.practice_cmd("setPracticeToolSmartMetronome", json!({ "nudgeBeats": 1 }));
                        }))
                        .child(skinned_button("pt/sm-re", theme, &s.assets, ButtonLook::Tool, None, Some("Reanalyze"), None, 22.0, 9.5, pt.file_path.is_empty(), |s| {
                            s.proto.practice_cmd("setPracticeToolSmartMetronome", json!({ "reanalyze": true }));
                        }))
                        .child(spacer())
                        .child(if stems_busy {
                            skinned_button("pt/cancel-stems", theme, &s.assets, ButtonLook::Unsaved, None, Some("Cancel"), None, 26.0, 10.5, false, |s| {
                                s.proto.practice_cmd("cancelPracticeToolStems", json!({}));
                            })
                        } else {
                            skinned_button("pt/split-stems", theme, &s.assets, ButtonLook::Primary, None, Some("Split into 6 Stems"), None, 26.0, 10.5, pt.file_path.is_empty(), |s| {
                                s.proto.practice_cmd("separatePracticeToolStems", json!({}));
                            })
                        })
                        .child(skinned_button("pt/reset-stems", theme, &s.assets, ButtonLook::Edged, None, Some("Reset Mix"), None, 26.0, 10.5, false, |s| {
                            s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                        })),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(text("QUICK MIX").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()))
                        .child(skinned_button("pt/qm-full", theme, &s.assets, ButtonLook::Edged, None, Some("Full Mix"), None, 22.0, 9.5, false, |s| {
                            s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                        }))
                        .child(skinned_button("pt/qm-nogtr", theme, &s.assets, ButtonLook::Edged, None, Some("No Guitar"), None, 22.0, 9.5, false, |s| {
                            s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                            s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": "guitar", "muted": true }));
                        }))
                        .child(skinned_button("pt/qm-gtr", theme, &s.assets, ButtonLook::Edged, None, Some("Guitar Only"), None, 22.0, 9.5, false, |s| {
                            s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                            s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": "guitar", "solo": true }));
                        }))
                        .child(skinned_button("pt/qm-rhy", theme, &s.assets, ButtonLook::Edged, None, Some("Drums + Bass"), None, 22.0, 9.5, false, |s| {
                            for st in ["guitar", "vocals", "piano", "other"] {
                                s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": st, "muted": true, "solo": false }));
                            }
                            for st in ["drums", "bass"] {
                                s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": st, "muted": false, "solo": false }));
                            }
                        })),
                );
            if stems_busy {
                let pct = (pt.stems_progress.clamp(0.0, 1.0) * 100.0) as i32;
                stems_col = stems_col.child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(text(if pt.stems_stage.is_empty() { format!("Separating stems… {pct}%") } else { format!("{} ({pct}%)", pt.stems_stage) }).font(theme.ui_font(10.5, 600.0)).color(theme.accent()))
                        .child(
                            el().grow(1.0)
                                .h(6.0)
                                .radius(3.0)
                                .fill(theme.input())
                                .child(el().w((pt.stems_progress.clamp(0.0, 1.0) as f32) * 320.0).h(6.0).radius(3.0).fill(theme.accent())),
                        ),
                );
            }
            stems_col.child(stems_row)
        }
        _ => {
            // Editable Practice Links (Add / Open / Remove, persisted to practiceTool.links)
            let mut lcol = col().w_full().gap(8.0).child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        row().w(180.0).h(26.0).px(8.0).center_y().radius(5.0).fill(theme.input()).border(1.0, theme.border()).child(
                            text_input(&s.jam_practice_link_title, theme.ui_font(11.0, 400.0))
                                .label("Link title")
                                .placeholder("Title (e.g. Lesson Tab)…", theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.jam_practice_link_title),
                        ),
                    )
                    .child(
                        row().grow(1.0).h(26.0).px(8.0).center_y().radius(5.0).fill(theme.input()).border(1.0, theme.border()).child(
                            text_input(&s.jam_practice_link_url, theme.ui_font(11.0, 400.0))
                                .label("Link URL")
                                .placeholder("https://…", theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.jam_practice_link_url),
                        ),
                    )
                    .child(skinned_button("pt/lnk-add", theme, &s.assets, ButtonLook::Primary, Some("ui-plus"), Some("Add Link"), None, 26.0, 10.0, s.jam_practice_link_url.text.trim().is_empty(), |s| {
                        let raw_url = s.jam_practice_link_url.text.trim().to_string();
                        if !raw_url.is_empty() {
                            let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
                                raw_url
                            } else {
                                format!("https://{raw_url}")
                            };
                            let title = s.jam_practice_link_title.text.trim().to_string();
                            let title = if title.is_empty() { url.clone() } else { title };
                            s.client.ext.practice.links.push((title, url));
                            s.jam_practice_link_title = rune::TextEdit::new("");
                            s.jam_practice_link_url = rune::TextEdit::new("");
                            s.proto.save_practice_links(&mut s.client);
                        }
                    })),
            );
            for (i, (t, u)) in pt.links.iter().enumerate() {
                let u_open = u.clone();
                lcol = lcol.child(
                    row()
                        .key(format!("pt/lnk/{i}"))
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(
                            col().grow(1.0).min_w(0.0)
                                .child(text(t.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.text()).truncate())
                                .child(text(u.as_str()).font(theme.ui_font(9.5, 400.0)).color(theme.text_muted()).truncate()),
                        )
                        .child(skinned_button(&format!("pt/lnk-open/{i}"), theme, &s.assets, ButtonLook::Edged, None, Some("Open ↗"), None, 22.0, 10.0, false, move |s| s.proto.open_url(&u_open)))
                        .child(skinned_button(&format!("pt/lnk-rm/{i}"), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(22.0), 22.0, 10.0, false, move |s| {
                            if i < s.client.ext.practice.links.len() {
                                s.client.ext.practice.links.remove(i);
                                s.proto.save_practice_links(&mut s.client);
                            }
                        })),
                );
            }
            if pt.links.is_empty() {
                lcol = lcol.child(text("Pin reference videos, chord charts, or lesson URLs for this practice session.").font(theme.ui_font(11.0, 400.0)).color(theme.text_muted()));
            }
            lcol
        }
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("Practice Tool").font(theme.title_font(15.5)).color(theme.text()))
                .child(text(if pt.title.is_empty() { "No track loaded" } else { pt.title.as_str() }).font(theme.ui_font(11.5, 500.0)).color(theme.text_muted()))
                .child(spacer())
                .child(skinned_button("pt/browse", theme, &s.assets, ButtonLook::Primary, Some("ui-new"), Some("Browse Audio…"), None, 28.0, 11.0, false, |s| {
                    s.proto.practice_cmd("browsePracticeToolFile", json!({}));
                })),
        )
        .child({
            let mut seek_overlay = row().absolute(0.0, 0.0).w_full().h(wh);
            if pt.duration_sec > 0.01 {
                let dur = pt.duration_sec;
                for seg in 0..32usize {
                    let target_sec = ((seg as f64 + 0.5) / 32.0) * dur;
                    seek_overlay = seek_overlay.child(
                        el().key(format!("pt/seek/{seg}"))
                            .grow(1.0)
                            .h(wh)
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| {
                                s.client.ext.practice.position_sec = target_sec;
                                s.proto.practice_cmd("seekPracticeToolFile", json!({ "seconds": target_sec }));
                            }),
                    );
                }
            }
            el().w_full()
                .h(wh)
                .radius(8.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(canvas(sh).w_full().h(wh))
                .child(seek_overlay)
        })
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(skinned_button("pt/play", theme, &s.assets, if playing { ButtonLook::Active } else { ButtonLook::Primary }, Some(if playing { "ui-stop" } else { "ui-play" }), Some(if playing { "Pause" } else { "Play" }), None, 28.0, 11.0, pt.file_path.is_empty(), move |s| {
                    s.proto.practice_cmd("setPracticeToolTransport", json!({ "action": if playing { "pause" } else { "play" } }));
                }))
                .child(skinned_button("pt/stop", theme, &s.assets, ButtonLook::Tool, Some("ui-stop"), None, Some(28.0), 28.0, 11.0, pt.file_path.is_empty(), |s| {
                    s.proto.practice_cmd("setPracticeToolTransport", json!({ "action": "stop" }));
                }))
                .child(skinned_button("pt/loop", theme, &s.assets, if pt.looping { ButtonLook::Active } else { ButtonLook::Edged }, Some("ui-loop"), Some("Loop"), None, 26.0, 10.5, pt.file_path.is_empty(), |s| {
                    let en = !s.client.ext.practice.looping;
                    s.client.ext.practice.looping = en;
                    s.proto.practice_cmd("setPracticeToolLooping", json!({ "enabled": en }));
                }))
                .child(text(format!("{:.1}s / {:.1}s", pt.position_sec, pt.duration_sec)).font(theme.ui_font(11.0, 600.0)).color(theme.text_secondary()))
                .child(spacer())
                .child(text("SPEED").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()))
                .child(speed_chip(0.5, "50%"))
                .child(speed_chip(0.75, "75%"))
                .child(speed_chip(0.85, "85%"))
                .child(speed_chip(1.0, "100%"))
                .child(text(format!("PITCH {:+}st", pt.pitch_st)).font(theme.ui_font(9.5, 700.0)).color(theme.text_secondary()))
                .child(skinned_button("pt/p-", theme, &s.assets, ButtonLook::Tool, None, Some("−"), Some(24.0), 24.0, 11.0, false, |s| {
                    let p = (s.client.ext.practice.pitch_st - 1).clamp(-12, 12);
                    s.client.ext.practice.pitch_st = p;
                    s.proto.practice_cmd("setPracticeToolPitch", json!({ "semitones": p }));
                }))
                .child(skinned_button("pt/p+", theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(24.0), 24.0, 11.0, false, |s| {
                    let p = (s.client.ext.practice.pitch_st + 1).clamp(-12, 12);
                    s.client.ext.practice.pitch_st = p;
                    s.proto.practice_cmd("setPracticeToolPitch", json!({ "semitones": p }));
                }))
                .child(skinned_button("pt/eq-btn", theme, &s.assets, if pt.eq_enabled { ButtonLook::Active } else { ButtonLook::Edged }, Some("ui-eq"), Some("EQ"), None, 26.0, 10.5, false, |s| {
                    s.practice_eq_modal_open = true;
                })),
        )
        .child({
            let mut sub_row = row().gap(6.0).child(sub_tab(0, "Loops")).child(sub_tab(1, "Tablature"));
            if s.client.ext.feature_enabled("practiceStems") {
                sub_row = sub_row.child(sub_tab(2, "Stems & Beat"));
            }
            sub_row.child(sub_tab(3, "Links"))
        })
        .child(sub_body)
}

/// Practice Tool 4-Band Backing Track EQ Modal (`practice-tool-eq-modal.html`).
pub fn build_practice_eq_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.practice_eq_modal_open {
        return el();
    }
    let pt = &s.client.ext.practice;
    let band_meta: [(&str, f64, f64, f64); 4] = [
        ("LOW", 20.0, 500.0, 100.0),
        ("LOW MID", 100.0, 2000.0, 400.0),
        ("HIGH MID", 500.0, 8000.0, 2000.0),
        ("HIGH", 2000.0, 16000.0, 8000.0),
    ];
    let mut bands_row = row().w_full().gap(10.0);
    for (i, &(lbl, fmin, fmax, fdef)) in band_meta.iter().enumerate() {
        let g = pt.eq_bands_db[i];
        let f = pt.eq_freqs[i];
        let q = pt.eq_qs[i];
        let q_def = if i == 0 || i == 3 { 0.707 } else { 1.0 };
        let fn_ = ((f / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let qn = ((q - 0.1) / 9.9).clamp(0.0, 1.0) as f32;
        let mut bcol = col()
            .grow(1.0)
            .min_w(0.0)
            .padding(10.0)
            .gap(8.0)
            .items_center()
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(text(lbl).font(theme.ui_font(9.5, 700.0).tracking(0.7)).color(theme.accent()))
            .child(rotary_knob_editable(
                s,
                &format!("pteq/g/{i}"),
                theme,
                42.0,
                ((g + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                0.5,
                "GAIN",
                &format!("{g:+.1} dB"),
                format!("{g:.1}"),
                None,
                move |s, n| {
                    s.client.ext.practice.eq_bands_db[i] = (-12.0 + (n as f64) * 24.0).clamp(-12.0, 12.0);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
                move |s, v| {
                    s.client.ext.practice.eq_bands_db[i] = v.clamp(-12.0, 12.0);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
            ))
            .child(rotary_knob_editable(
                s,
                &format!("pteq/f/{i}"),
                theme,
                40.0,
                fn_,
                ((fdef / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32,
                "FREQ",
                &if f >= 1000.0 { format!("{:.2} kHz", f / 1000.0) } else { format!("{f:.0} Hz") },
                format!("{f:.0}"),
                None,
                move |s, n| {
                    s.client.ext.practice.eq_freqs[i] = fmin * (fmax / fmin).powf(n as f64);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
                move |s, v| {
                    s.client.ext.practice.eq_freqs[i] = v.clamp(fmin, fmax);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
            ))
            .child(rotary_knob_editable(
                s,
                &format!("pteq/q/{i}"),
                theme,
                38.0,
                qn,
                (((q_def - 0.1_f64) / 9.9_f64).clamp(0.0, 1.0)) as f32,
                "Q",
                &format!("{q:.2}"),
                format!("{q:.2}"),
                None,
                move |s, n| {
                    s.client.ext.practice.eq_qs[i] = (0.1 + (n as f64) * 9.9).clamp(0.1, 10.0);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
                move |s, v| {
                    s.client.ext.practice.eq_qs[i] = v.clamp(0.1, 10.0);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
            ));
        if i == 0 || i == 3 {
            let shape = if i == 0 { pt.eq_low_shape } else { pt.eq_high_shape };
            bcol = bcol.child(skinned_button(&format!("pteq/sh/{i}"), theme, &s.assets, ButtonLook::Edged, None, Some(if shape == 0 { "Shelf" } else { "Bell" }), None, 22.0, 9.5, false, move |s| {
                if i == 0 {
                    s.client.ext.practice.eq_low_shape = 1 - s.client.ext.practice.eq_low_shape;
                } else {
                    s.client.ext.practice.eq_high_shape = 1 - s.client.ext.practice.eq_high_shape;
                }
                s.proto.send_practice_eq(&s.client.ext.practice);
            }));
        }
        bands_row = bands_row.child(bcol);
    }

    let card = col()
        .key("pteq/card")
        .w(560.0)
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("Backing Track EQ").font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(toggle_switch("pteq/en", theme, pt.eq_enabled, true, |s| {
                    s.client.ext.practice.eq_enabled = !s.client.ext.practice.eq_enabled;
                    s.proto.send_practice_eq(&s.client.ext.practice);
                }))
                .child(spacer())
                .child(skinned_button("pteq/flat", theme, &s.assets, ButtonLook::Edged, None, Some("Reset Flat"), None, 24.0, 10.0, false, |s| {
                    s.client.ext.practice.eq_bands_db = [0.0; 4];
                    s.client.ext.practice.eq_freqs = [100.0, 400.0, 2000.0, 8000.0];
                    s.client.ext.practice.eq_qs = [0.707, 1.0, 1.0, 0.707];
                    s.proto.send_practice_eq(&s.client.ext.practice);
                }))
                .child(skinned_button("pteq/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| {
                    s.practice_eq_modal_open = false;
                })),
        )
        .child(bands_row);

    el().key("pteq/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| s.practice_eq_modal_open = false)
        .child(card)
}

/// Riff Capture & Trim Modal (`riff-capture-modal.html`).
pub fn build_riff_capture_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let c = &s.client.ext.riffs.capture;
    let is_editing = !c.editing_riff_id.is_empty();
    let wf_w = 484.0_f32;
    let wf_h = 68.0_f32;
    let mid = wf_h * 0.5;
    let sr = c.start_ratio.clamp(0.0, 0.99);
    let er = c.end_ratio.clamp(sr + 0.01, 1.0);
    let sx = (sr as f32) * wf_w;
    let ex = (er as f32) * wf_w;

    let mut wsh = Shape::new().view_box(wf_w, wf_h);
    wsh = wsh.line([0.0, mid], [wf_w, mid], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.14));
    if !c.waveform_peaks.is_empty() {
        let n = c.waveform_peaks.len().max(1);
        for (i, &pk) in c.waveform_peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * wf_w;
            let amp = pk.clamp(0.0, 1.0) * (wf_h * 0.44);
            let inside = x >= sx && x <= ex;
            wsh = wsh.line([x, mid - amp], [x, mid + amp], 1.6, LineCap::Butt, if inside { theme.accent() } else { set_alpha(theme.text_muted(), 0.32) });
        }
    }
    if sx > 0.5 {
        wsh = wsh.fill(vec![[0.0, 0.0], [sx, 0.0], [sx, wf_h], [0.0, wf_h]], argb(0x66000000));
    }
    if ex < wf_w - 0.5 {
        wsh = wsh.fill(vec![[ex, 0.0], [wf_w, 0.0], [wf_w, wf_h], [ex, wf_h]], argb(0x66000000));
    }
    wsh = wsh.line([sx, 0.0], [sx, wf_h], 2.0, LineCap::Butt, theme.accent());
    wsh = wsh.line([ex, 0.0], [ex, wf_h], 2.0, LineCap::Butt, theme.accent());

    let trim_wf = el()
        .w(wf_w)
        .h(wf_h)
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(canvas(wsh).size(wf_w, wf_h))
        .child(
            el().key("rcap/trim-start")
                .absolute((sx - 6.0).clamp(0.0, wf_w - 12.0), 0.0)
                .size(12.0, wf_h)
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
                    if d.phase == Phase::Move || d.phase == Phase::Up {
                        let nr = (sr + (d.dx / wf_w) as f64).clamp(0.0, s.client.ext.riffs.capture.end_ratio - 0.01);
                        s.client.ext.riffs.capture.start_ratio = nr;
                        if d.phase == Phase::Up {
                            let er_now = s.client.ext.riffs.capture.end_ratio;
                            s.proto.send("setRiffPreviewRegion", json!({ "startRatio": nr, "endRatio": er_now, "repeat": true }));
                        }
                    }
                })
                .child(el().absolute(4.0, 4.0).size(4.0, wf_h - 8.0).radius(2.0).fill(theme.accent())),
        )
        .child(
            el().key("rcap/trim-end")
                .absolute((ex - 6.0).clamp(0.0, wf_w - 12.0), 0.0)
                .size(12.0, wf_h)
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
                    if d.phase == Phase::Move || d.phase == Phase::Up {
                        let nr = (er + (d.dx / wf_w) as f64).clamp(s.client.ext.riffs.capture.start_ratio + 0.01, 1.0);
                        s.client.ext.riffs.capture.end_ratio = nr;
                        if d.phase == Phase::Up {
                            let sr_now = s.client.ext.riffs.capture.start_ratio;
                            s.proto.send("setRiffPreviewRegion", json!({ "startRatio": sr_now, "endRatio": nr, "repeat": true }));
                        }
                    }
                })
                .child(el().absolute(4.0, 4.0).size(4.0, wf_h - 8.0).radius(2.0).fill(theme.accent())),
        );

    let trim_sec_a = sr * c.full_duration_sec;
    let trim_sec_b = er * c.full_duration_sec;

    let card = col()
        .key("riff-cap/card")
        .w(520.0)
        .padding(18.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(text(if is_editing { "Edit & Trim Riff" } else { "Record New Riff" }).font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("rcap/close", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(26.0), 26.0, 13.0, false, |s| s.jam_riff_capture_open = false)),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .wrap()
                .child(text("BPM").font(theme.ui_font(9.5, 700.0)).color(theme.modal_text_muted()))
                .child(skinned_button("rcap/bpm-", theme, &s.assets, ButtonLook::Tool, None, Some("−5"), Some(28.0), 24.0, 10.0, false, |s| {
                    s.client.ext.riffs.capture.tempo_bpm = (s.client.ext.riffs.capture.tempo_bpm - 5.0).clamp(40.0, 260.0);
                }))
                .child(text(format!("{:.0}", c.tempo_bpm)).font(theme.ui_font(12.0, 700.0)).color(theme.accent()))
                .child(skinned_button("rcap/bpm+", theme, &s.assets, ButtonLook::Tool, None, Some("+5"), Some(28.0), 24.0, 10.0, false, |s| {
                    s.client.ext.riffs.capture.tempo_bpm = (s.client.ext.riffs.capture.tempo_bpm + 5.0).clamp(40.0, 260.0);
                }))
                .child(text("BARS").font(theme.ui_font(9.5, 700.0)).color(theme.modal_text_muted()))
                .child(skinned_button("rcap/bars", theme, &s.assets, ButtonLook::Edged, None, Some(&format!("{}", c.bars)), None, 24.0, 10.0, false, |s| {
                    s.client.ext.riffs.capture.bars = match s.client.ext.riffs.capture.bars {
                        2 => 4,
                        4 => 8,
                        8 => 16,
                        _ => 2,
                    };
                }))
                .child(text("COUNT-IN").font(theme.ui_font(9.5, 700.0)).color(theme.modal_text_muted()))
                .child(skinned_button("rcap/ci", theme, &s.assets, ButtonLook::Edged, None, Some(&format!("{}", c.count_in_bars)), None, 24.0, 10.0, false, |s| {
                    s.client.ext.riffs.capture.count_in_bars = (s.client.ext.riffs.capture.count_in_bars + 1) % 3;
                }))
                .child(skinned_button("rcap/click", theme, &s.assets, if c.click_enabled { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Click"), None, 24.0, 10.0, false, |s| {
                    s.client.ext.riffs.capture.click_enabled = !s.client.ext.riffs.capture.click_enabled;
                })),
        )
        .child(trim_wf)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text(format!("Trim: {:.2}s – {:.2}s ({:.0}%–{:.0}%)", trim_sec_a, trim_sec_b, sr * 100.0, er * 100.0)).font(theme.ui_font(10.0, 500.0)).color(theme.modal_text_secondary()))
                .child(spacer())
                .child(skinned_button("rcap/trim-apply", theme, &s.assets, ButtonLook::Tool, None, Some("Crop Audio"), None, 22.0, 9.5, !c.has_audio || (sr <= 0.001 && er >= 0.999), move |s| {
                    s.proto.send("trimCapturedRiff", json!({ "startRatio": sr, "endRatio": er }));
                }))
                .child(skinned_button("rcap/trim-rst", theme, &s.assets, ButtonLook::Tool, None, Some("Reset Trim"), None, 22.0, 9.5, false, |s| {
                    s.client.ext.riffs.capture.start_ratio = 0.0;
                    s.client.ext.riffs.capture.end_ratio = 1.0;
                })),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(skinned_button("rcap/arm", theme, &s.assets, if c.armed { ButtonLook::Unsaved } else { ButtonLook::Edged }, None, Some(if c.armed { "Armed…" } else { "Arm (Wait Note)" }), None, 28.0, 11.0, c.active, |s| {
                    let c = &s.client.ext.riffs.capture;
                    s.proto.send("armRiffCapture", json!({
                        "tempoBpm": c.tempo_bpm,
                        "timeSigNum": c.time_sig_num,
                        "timeSigDen": c.time_sig_den,
                        "bars": c.bars,
                        "countInBars": c.count_in_bars,
                        "metronomeClickEnabled": c.click_enabled,
                        "patternType": "click",
                    }));
                }))
                .child(skinned_button("rcap/rec", theme, &s.assets, if c.active || c.armed { ButtonLook::Unsaved } else { ButtonLook::Primary }, None, Some(if c.active { "■ Stop" } else { "● Record" }), None, 28.0, 11.5, false, |s| {
                    let active = s.client.ext.riffs.capture.active || s.client.ext.riffs.capture.armed;
                    if active {
                        s.proto.send("stopRiffCapture", json!({ "canceled": false }));
                    } else {
                        let c = &s.client.ext.riffs.capture;
                        s.proto.send("startRiffCapture", json!({
                            "tempoBpm": c.tempo_bpm,
                            "timeSigNum": c.time_sig_num,
                            "timeSigDen": c.time_sig_den,
                            "bars": c.bars,
                            "countInBars": c.count_in_bars,
                            "metronomeClickEnabled": c.click_enabled,
                            "patternType": "click",
                        }));
                    }
                }))
                .child(spacer())
                .child(skinned_button("rcap/prev", theme, &s.assets, ButtonLook::Edged, Some("ui-play"), Some("Preview"), None, 28.0, 11.0, !c.has_audio, move |s| {
                    s.proto.send("previewCapturedRiff", json!({ "startRatio": sr, "endRatio": er, "repeat": true }));
                })),
        )
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(10.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.jam_riff_save_title, theme.ui_font(12.0, 500.0))
                        .label("Riff title")
                        .placeholder("Riff title…", theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.jam_riff_save_title),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    row().grow(1.0).h(28.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                        text_input(&s.riff_save_tags, theme.ui_font(11.0, 400.0))
                            .label("Riff tags")
                            .placeholder("Tags (comma-separated)…", theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.riff_save_tags),
                    ),
                )
                .child(
                    row().grow(1.0).h(28.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                        text_input(&s.riff_save_notes, theme.ui_font(11.0, 400.0))
                            .label("Riff notes")
                            .placeholder("Notes…", theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.riff_save_notes),
                    ),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button("rcap/save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some(if is_editing { "Update Riff" } else { "Save Riff" }), None, 28.0, 11.5, !c.has_audio, move |s| {
                    let title = s.jam_riff_save_title.text.trim().to_string();
                    let tags: Vec<String> = s.riff_save_tags.text.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                    let notes = s.riff_save_notes.text.trim().to_string();
                    let cap = &s.client.ext.riffs.capture;
                    if !cap.editing_riff_id.is_empty() {
                        s.proto.send("updateRiff", json!({
                            "riffId": cap.editing_riff_id,
                            "takeId": cap.editing_take_id,
                            "title": if title.is_empty() { "Untitled Riff" } else { &title },
                            "tags": tags,
                            "notes": notes,
                            "tempoBpm": cap.tempo_bpm,
                            "trimStartRatio": cap.start_ratio,
                            "trimEndRatio": cap.end_ratio,
                        }));
                    } else {
                        s.proto.send("saveRiffTake", json!({
                            "title": if title.is_empty() { "New Riff" } else { &title },
                            "categories": [],
                            "tags": tags,
                            "notes": notes,
                            "favorite": false,
                            "tempoBpm": cap.tempo_bpm,
                            "timeSigNum": cap.time_sig_num,
                            "timeSigDen": cap.time_sig_den,
                            "bars": cap.bars,
                            "metronomeClickEnabled": cap.click_enabled,
                            "presetId": s.client.active_preset_id,
                            "presetName": s.client.preset_title(),
                            "trimStartRatio": cap.start_ratio,
                            "trimEndRatio": cap.end_ratio,
                        }));
                    }
                    s.jam_riff_capture_open = false;
                })),
        );

    el().key("riff-cap/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| s.jam_riff_capture_open = false)
        .child(card)
}
