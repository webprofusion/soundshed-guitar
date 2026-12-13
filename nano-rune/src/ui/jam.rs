#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model_ext::ScaleGuideDot;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, fill_circle, icon_el, skinned_button, toggle_switch};
use rune::{
    Color, Cursor, El, LineCap, ScrollSpec, Shape, canvas, col, el, row, spacer, text, text_input,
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

    let sidebar = col()
        .w(196.0)
        .h_full()
        .padding(10.0)
        .gap(4.0)
        .fill(theme.surface())
        .child(text("BACKING TRACKS").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(4.0))
        .child(nav(0, "ui-search", "Search Tracks"))
        .child(nav(1, "ui-heart", "Favourites"))
        .child(el().w_full().h(1.0).my(6.0).fill(theme.border()))
        .child(text("PRACTICE & TOOLS").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()).px(8.0).py(4.0))
        .child(nav(2, "guitar", "Scale Guide"))
        .child(nav(3, "ui-tones", "Riff Library"))
        .child(nav(4, "ui-jam", "Practice Tool"));

    let main_view = match s.jam_section {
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

    // Scale / Chord selector chips (full catalog, wrapped cleanly)
    let mut pattern_row = row().w_full().gap(5.0).wrap();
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

    // Interactive Vector Fretboard (`#sg-neck`, N strings x 15 frets)
    // Engine convention: string 0 = lowest pitch string (bottom of visual fretboard), string N-1 = highest string (top).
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

    let mut sh = Shape::new().view_box(neck_w, neck_h);
    // Fretboard nut
    let nut_x = pad_l;
    sh = sh.line([nut_x, pad_y - 4.0], [nut_x, strings_bottom + 4.0], 5.0, LineCap::Butt, set_alpha(theme.text(), 0.72));
    // Fret wires & inlays
    for f in 1..=frets {
        let x = pad_l + f as f32 * fret_w;
        sh = sh.line([x, pad_y], [x, strings_bottom], 1.3, LineCap::Butt, set_alpha(theme.text(), 0.24));
        if matches!(f, 3 | 5 | 7 | 9 | 15) {
            sh = fill_circle(sh, [x - fret_w * 0.5, strings_mid], 5.5, set_alpha(theme.text(), 0.14));
        } else if f == 12 {
            sh = fill_circle(sh, [x - fret_w * 0.5, pad_y + str_gap * 1.5], 5.0, set_alpha(theme.text(), 0.16));
            sh = fill_circle(sh, [x - fret_w * 0.5, strings_bottom - str_gap * 1.5], 5.0, set_alpha(theme.text(), 0.16));
        }
    }
    // Strings: visual row 0 (top) = thinnest (high e), visual row N-1 (bottom) = thickest (low E)
    for vis_row in 0..num_strings {
        let y = pad_y + vis_row as f32 * str_gap;
        let thick = 1.0 + vis_row as f32 * 0.42;
        sh = sh.line([pad_l, y], [neck_w - pad_r, y], thick, LineCap::Butt, set_alpha(theme.text_secondary(), 0.55));
    }

    let mut fretboard = el()
        .w(neck_w)
        .h(neck_h)
        .radius(10.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(canvas(sh).size(neck_w, neck_h));

    // String labels on left: string_labels[0] = lowest string (bottom), string_labels[N-1] = highest string (top).
    for (st, lbl) in sg.string_labels.iter().take(num_strings).enumerate() {
        let vis_row = (num_strings - 1).saturating_sub(st);
        let y = pad_y + vis_row as f32 * str_gap - 8.0;
        fretboard = fretboard.child(
            text(lbl.as_str())
                .font(theme.ui_font(10.5, 700.0))
                .color(theme.text_muted())
                .absolute(10.0, y),
        );
    }

    // Fret numbers along bottom
    for f in [0usize, 3, 5, 7, 9, 12, 15] {
        let x = if f == 0 { pad_l - 16.0 } else { pad_l + (f as f32 - 0.5) * fret_w - 5.0 };
        fretboard = fretboard.child(
            text(format!("{f}"))
                .font(theme.ui_font(9.5, 600.0))
                .color(theme.text_muted())
                .absolute(x, strings_bottom + 18.0),
        );
    }

    // Clickable Note Dots on Fretboard (string 0 = bottom low E, string N-1 = top high e!)
    for d in &dots {
        if d.fret < 0 || d.fret as usize > frets || d.string < 0 || d.string as usize >= num_strings {
            continue;
        }
        let x = if d.fret == 0 {
            pad_l - 14.0
        } else {
            pad_l + (d.fret as f32 - 0.5) * fret_w
        };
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
    let diatonic_str = if !sg.diatonic_chords.is_empty() {
        format!("Diatonic chords: {}", sg.diatonic_chords.join("  "))
    } else {
        String::new()
    };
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
                .gap(4.0)
                .child(text(format!("{} {pretty_shape} ({pretty_mode})", sg.key)).font(theme.title_font(14.0)).color(theme.accent()))
                .child(text(if !sg.summary_text.is_empty() { sg.summary_text.clone() } else { "Click any fret dot to audition the note through your active guitar rig.".to_string() }).font(theme.ui_font(11.0, 400.0)).color(theme.text_secondary()))
                .child(if !notes_str.is_empty() {
                    text(notes_str).font(theme.ui_font(10.5, 600.0)).color(theme.text())
                } else {
                    el()
                })
                .child(if !diatonic_str.is_empty() {
                    text(diatonic_str).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted())
                } else {
                    el()
                }),
        )
        .child(
            col()
                .w(210.0)
                .padding(8.0)
                .gap(3.0)
                .radius(8.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(text("LIVE PITCH LISTENER").font(theme.ui_font(8.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                .child(text(if !heard.heard_chord.is_empty() { format!("Chord: {}", heard.heard_chord) } else if heard.detected { format!("Note: {}{}", heard.note_name, heard.octave) } else { "Play guitar to detect key/chord".to_string() }).font(theme.ui_font(11.5, 700.0)).color(theme.text())),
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

    let mut list = col().w_full().gap(8.0);
    for r in &filtered {
        let playing = s.client.ext.riffs.playing_take_id == r.take_id;
        let tid_play = r.take_id.clone();
        let rid_fav = r.id.clone();
        let rid_del = r.id.clone();
        let tid_exp = r.take_id.clone();
        let fav = r.favorite;
        list = list.child(
            row()
                .key(format!("riff/row/{}", r.id))
                .w_full()
                .padding(10.0)
                .gap(10.0)
                .center_y()
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(skinned_button(&format!("riff/play/{}", r.id), theme, &s.assets, if playing { ButtonLook::Active } else { ButtonLook::Primary }, Some(if playing { "ui-stop" } else { "ui-play" }), None, Some(28.0), 28.0, 12.0, false, move |s| {
                    if s.client.ext.riffs.playing_take_id == tid_play {
                        s.client.ext.riffs.playing_take_id.clear();
                        s.proto.send("stopDemoAudio", json!({}));
                    } else {
                        s.client.ext.riffs.playing_take_id = tid_play.clone();
                        s.proto.send("previewRiffTake", json!({ "takeId": tid_play }));
                    }
                }))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(text(r.title.as_str()).font(theme.title_font(12.5)).color(theme.text()).truncate())
                        .child(text(format!("{:.0} BPM · {}/{} · {:.1}s", r.tempo_bpm, r.time_sig_num, r.time_sig_den, r.duration_sec)).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted())),
                )
                .child(skinned_button(&format!("riff/fav/{}", r.id), theme, &s.assets, if fav { ButtonLook::Active } else { ButtonLook::Tool }, Some(if fav { "ui-heart-filled" } else { "ui-heart" }), None, Some(24.0), 24.0, 11.5, false, move |s| {
                    s.proto.send("setRiffFavorite", json!({ "riffId": rid_fav, "favorite": !fav }));
                }))
                .child(skinned_button(&format!("riff/exp/{}", r.id), theme, &s.assets, ButtonLook::Edged, None, Some("Export WAV"), None, 24.0, 10.0, false, move |s| {
                    s.proto.send("exportRiffTake", json!({ "takeId": tid_exp, "mode": "rendered" }));
                }))
                .child(skinned_button(&format!("riff/del/{}", r.id), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(24.0), 24.0, 11.5, false, move |s| {
                    s.proto.send("deleteRiff", json!({ "riffId": rid_del }));
                })),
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
                .child(skinned_button("riff/new", theme, &s.assets, ButtonLook::Primary, None, Some("● New Riff"), None, 28.0, 11.0, false, |s| s.jam_riff_capture_open = true))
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
            let mut lcol = col().w_full().gap(6.0);
            for (i, lp) in pt.saved_loops.iter().enumerate() {
                let start = lp.start_sec;
                let end = lp.end_sec;
                lcol = lcol.child(
                    row()
                        .key(format!("pt/lp/{i}"))
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(text(lp.name.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.text()).grow(1.0))
                        .child(text(format!("{start:.1}s – {end:.1}s")).font(theme.ui_font(10.5, 500.0)).color(theme.text_muted()))
                        .child(skinned_button(&format!("pt/lp-go/{i}"), theme, &s.assets, ButtonLook::Primary, Some("ui-play"), Some("Loop"), None, 22.0, 10.0, false, move |s| {
                            s.client.ext.practice.looping = true;
                            s.client.ext.practice.loop_start_sec = start;
                            s.client.ext.practice.loop_end_sec = end;
                            s.proto.practice_cmd("setPracticeToolLoopRegion", json!({ "startSec": start, "endSec": end, "restart": true }));
                            s.proto.practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
                        })),
                );
            }
            if pt.saved_loops.is_empty() {
                lcol = lcol.child(text("Load an audio track and mark loop sections for focused slow-down practice.").font(theme.ui_font(11.5, 500.0)).color(theme.text_muted()));
            }
            lcol
        }
        1 => {
            col()
                .w_full()
                .padding(12.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(text(if pt.tab_file_name.is_empty() { "No tablature loaded (.gp, .gpx, .xml, .tex)" } else { pt.tab_file_name.as_str() }).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                        .child(spacer())
                        .child(skinned_button("pt/open-tab", theme, &s.assets, ButtonLook::Primary, None, Some("Open Tab…"), None, 26.0, 11.0, false, |s| {
                            s.proto.practice_cmd("browsePracticeToolTab", json!({}));
                        })),
                )
        }
        2 => {
            // Stems & Beat (Smart Metronome + 6-Stem Separation Mixer)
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
                        .gap(10.0)
                        .center_y()
                        .radius(8.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(text("SMART METRONOME").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
                        .child(toggle_switch("pt/sm-on", theme, sm.enabled, false, |s| {
                            let en = !s.client.ext.practice.smart_metro.enabled;
                            s.proto.practice_cmd("setPracticeToolSmartMetronome", json!({ "enabled": en }));
                        }))
                        .child(text(if sm.valid { format!("{:.1} BPM ({}/{})", sm.effective_bpm, sm.time_sig_num, sm.time_sig_den) } else { "Load track to detect beat grid".to_string() }).font(theme.ui_font(11.0, 600.0)).color(theme.accent()))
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
            let mut lcol = col().w_full().gap(6.0);
            for (i, (t, u)) in pt.links.iter().enumerate() {
                let u_open = u.clone();
                lcol = lcol.child(
                    row()
                        .key(format!("pt/lnk/{i}"))
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(text(t.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.text()).grow(1.0))
                        .child(skinned_button(&format!("pt/lnk-open/{i}"), theme, &s.assets, ButtonLook::Edged, None, Some("Open"), None, 22.0, 10.0, false, move |s| s.proto.open_url(&u_open))),
                );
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
                                s.proto.practice_cmd("seekPracticeToolFile", json!({ "positionSec": target_sec }));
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
                })),
        )
        .child(row().gap(6.0).child(sub_tab(0, "Loops")).child(sub_tab(1, "Tablature")).child(sub_tab(2, "Stems & Beat")).child(sub_tab(3, "Links")))
        .child(sub_body)
}

/// Riff Capture Modal (`riff-capture-modal.html`).
pub fn build_riff_capture_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let c = &s.client.ext.riffs.capture;
    let card = col()
        .key("riff-cap/card")
        .w(480.0)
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
                .child(text("Record New Riff").font(theme.title_font(14.5)).color(theme.modal_text()))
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
                .child(skinned_button("rcap/prev", theme, &s.assets, ButtonLook::Edged, Some("ui-play"), Some("Preview"), None, 28.0, 11.0, !c.has_audio, |s| {
                    s.proto.send("previewCapturedRiff", json!({}));
                })),
        )
        .child(
            row()
                .w_full()
                .h(32.0)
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
                .justify_end()
                .gap(8.0)
                .child(skinned_button("rcap/save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save Riff"), None, 28.0, 11.5, !c.has_audio, |s| {
                    let title = s.jam_riff_save_title.text.trim().to_string();
                    s.proto.send("saveRiffTake", json!({
                        "title": if title.is_empty() { "New Riff" } else { &title },
                        "categories": [],
                        "tags": [],
                        "notes": "",
                        "favorite": false,
                    }));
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
