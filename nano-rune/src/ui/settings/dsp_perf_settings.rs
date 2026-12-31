//! The Processing tab of Performance (`settings-performance.html`).
use super::*;
use crate::text_field::TextEdit;

/// A number the user types or steps, and what keeps it.
pub(super) struct NumberSetting {
    pub(super) id: &'static str,
    /// Keeps a new value.
    pub(super) store: fn(&mut AppState, f64),
    pub(super) label: &'static str,
    pub(super) hint: &'static str,
    pub(super) unit: &'static str,
    pub(super) min: f64,
    pub(super) max: f64,
    /// How many steps make one: 10 for tenths.
    pub(super) per_unit: f64,
    pub(super) steps: &'static [f64],
    pub(super) edit: fn(&mut AppState) -> &mut TextEdit,
}

impl NumberSetting {
    pub(super) fn fit(&self, v: f64) -> f64 {
        (v.clamp(self.min, self.max) * self.per_unit).round() / self.per_unit
    }
}

/// Stores what was typed; anything but a number leaves the setting as it was.
fn commit_typed(s: &mut AppState, spec: &NumberSetting) {
    let typed = (spec.edit)(s).text.trim().parse::<f64>();

    if let Ok(v) = typed
        && v.is_finite()
    {
        (spec.store)(s, spec.fit(v));
    }

    *(spec.edit)(s) = TextEdit::new("");
}

pub(super) fn number_setting(
    s: &AppState,
    theme: &Theme,
    spec: &'static NumberSetting,
    shown: &TextEdit,
    value: f64,
) -> El {
    let step = |d: f64| {
        skinned_button(
            &format!("set/{}/{d:+}", spec.id),
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(&format!("{d:+}")),
            None,
            26.0,
            10.0,
            false,
            move |s| (spec.store)(s, spec.fit(value + d)),
        )
    };
    let field = row()
        .w(76.0)
        .min_w(76.0)
        .h(28.0)
        .px(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(
            text_input(shown, theme.ui_font(11.5, 600.0))
                .single_line()
                .label(tr(spec.label))
                .help(tr(spec.label))
                .placeholder(format!("{value:.*}", usize::from(spec.per_unit > 1.0)), theme.text())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut *(spec.edit)(s))
                .on_submit(|s: &mut AppState, _tx| commit_typed(s, spec))
                .on_focus_lost(|s: &mut AppState, _tx| commit_typed(s, spec)),
        );
    let control = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .child(field)
        .child(
            text(spec.unit)
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_secondary()),
        )
        .children(spec.steps.iter().map(|d| step(*d)));
    col()
        .w_full()
        .gap(6.0)
        .child(setting_row(tr(spec.label), theme, control))
        .children(
            (!spec.hint.is_empty())
                .then(|| setting_hint(tr(spec.hint), theme))
                .flatten(),
        )
}

/// A menu that stores the number of the choice picked, with its hint under it.
fn choice_setting(
    s: &AppState,
    theme: &Theme,
    key: &str,
    setting: &'static str,
    labels: [&'static str; 2],
    options: Vec<String>,
    chosen: usize,
) -> El {
    let shown = options.get(chosen).cloned().unwrap_or_default();
    let items = options
        .iter()
        .enumerate()
        .map(|(i, l)| DropdownItem::new(l, i == chosen))
        .collect();
    let menu = dropdown(key, s, theme, &shown, None, 30.0, items, move |s, i| {
        s.proto.set_app_setting(&mut s.client, setting, json!(i));
    })
    .help(tr(labels[0]))
    .w(0.0)
    .grow(1.0)
    .min_w(0.0)
    .max_w(420.0);
    col()
        .w_full()
        .gap(6.0)
        .child(setting_row(tr(labels[0]), theme, menu))
        .children(setting_hint(tr(labels[1]), theme))
}

fn index_setting(s: &AppState, setting: &str, default: f64) -> usize {
    s.client.ext.setting_f64(setting, default).round().max(0.0) as usize
}

/// How much of the global transpose's Tone Correction to use, heard while it is dragged. Double click
/// for the default.
fn tone_correction_slider(s: &AppState, theme: &Theme) -> El {
    const MOST: f64 = 200.0;
    const DEFAULT: f64 = 30.0;
    let percent = s.client.global_chain.transpose_tone_correction;
    let label = tr("settings.toneCorrectionForTranspose");
    let value = if percent > 0.0 {
        format!("{percent:.0}%")
    } else {
        tr("common.off").to_string()
    };
    row()
        .gap(10.0)
        .center_y()
        .child(
            h_slider(
                "set/tone-correction",
                theme,
                if s.is_narrow() { 120.0 } else { 160.0 },
                (percent / MOST) as f32,
                (DEFAULT / MOST) as f32,
                |s, n| {
                    let percent = (n as f64 * MOST).round();
                    s.client.global_chain.transpose_tone_correction = percent;
                    s.proto
                        .set_global_chain_param("transpose.toneCorrection", json!(percent));
                },
            )
            .help(label)
            .label(label),
        )
        .child(text(value).font(theme.ui_font(10.5, 600.0)).color(theme.text()).w(36.0))
}

pub(super) fn build_processing_subtab(s: &AppState, theme: &Theme) -> El {
    let mc_key = if s.client.ext.environment.standalone {
        app_config::AUDIO_PROCESSING_MULTI_CORE_STANDALONE
    } else {
        app_config::AUDIO_PROCESSING_MULTI_CORE_PLUGIN
    };
    let multicore = s.client.ext.setting_bool(mc_key, s.client.ext.environment.standalone);
    let fast_nam = s.client.ext.setting_bool(
        app_config::AUDIO_NAM_FUSED_ENGINE,
        app_config::AUDIO_NAM_FUSED_ENGINE_DEFAULT,
    );
    let smooth_chords = s.client.global_chain.transpose_smooth_chords;
    let slim = s.client.ext.setting_f64(
        app_config::AUDIO_NAM_SLIMMABLE_SIZE,
        app_config::AUDIO_NAM_SLIMMABLE_SIZE_DEFAULT,
    );
    let processing = section_card(
        tr_upper("settings.processing"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .child(setting_toggle_row(
                "set/mc",
                tr("settings.useMultipleCpuCores"),
                tr("settings.spreadsHeavyChainsStereoNam"),
                multicore,
                theme,
                move |s| s.proto.set_app_setting(&mut s.client, mc_key, json!(!multicore)),
            ))
            .child(setting_toggle_row(
                "set/fast-nam",
                tr("settings.fastNamEngine"),
                tr("settings.runsNamAmpAndEffect"),
                fast_nam,
                theme,
                move |s| {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::AUDIO_NAM_FUSED_ENGINE, json!(!fast_nam))
                },
            ))
            // The global transpose's own parameters, kept with the global chain.
            .child(setting_toggle_row(
                "set/smooth-chords",
                tr("settings.smoothChordsForTranspose"),
                tr("settings.smoothChordsForTransposeHint"),
                smooth_chords,
                theme,
                move |s| {
                    s.client.global_chain.transpose_smooth_chords = !smooth_chords;
                    s.proto
                        .set_global_chain_param("transpose.smoothChords", json!(!smooth_chords))
                },
            ))
            .child(setting_row(
                tr("settings.toneCorrectionForTranspose"),
                theme,
                tone_correction_slider(s, theme),
            ))
            .children(setting_hint(tr("settings.toneCorrectionForTransposeHint"), theme)),
    );
    let end = |t: &'static str| {
        text(t.to_uppercase())
            .font(theme.ui_font(10.5, 500.0))
            .color(theme.text_secondary())
    };
    let slider_w = if s.is_narrow() { 150.0 } else { 280.0 };
    let quality = row()
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(end(tr("common.min")))
        .child(
            h_slider(
                "set/slim-slider",
                theme,
                slider_w,
                slim.clamp(0.0, 1.0) as f32,
                1.0,
                |s, n| {
                    let v = ((n as f64) * 100.0).round() / 100.0;
                    s.proto
                        .set_app_setting(&mut s.client, app_config::AUDIO_NAM_SLIMMABLE_SIZE, json!(v));
                },
            )
            .help(tr("common.quality")),
        )
        .child(end(tr("common.max")))
        .child(
            text(format!("{:.0}%", slim * 100.0))
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.text())
                .w(38.0),
        );
    let oversampling = std::iter::once(tr("common.off").to_string())
        .chain(["2x", "4x", "8x", "16x", "32x"].map(String::from))
        .collect();
    let filters = ["settings.minimumPhase", "settings.linearShort", "settings.linearLong"]
        .map(|k| tr(k).to_string())
        .to_vec();
    let nam = section_card(
        tr_upper("settings.namProcessingQuality"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .child(setting_label(tr("settings.adjustQuality"), theme))
            .child(quality)
            .children(setting_hint(tr("settings.adjustQualityWhileWatchingDsp"), theme))
            .child(choice_setting(
                s,
                theme,
                "set/os-dd",
                app_config::AUDIO_NAM_OVERSAMPLING,
                ["settings.oversampling", "settings.rendersNamModelsAtA"],
                oversampling,
                index_setting(
                    s,
                    app_config::AUDIO_NAM_OVERSAMPLING,
                    app_config::AUDIO_NAM_OVERSAMPLING_DEFAULT as f64,
                ),
            ))
            .child(choice_setting(
                s,
                theme,
                "set/aa-dd",
                app_config::AUDIO_NAM_ANTI_ALIAS_PHASE,
                ["settings.aaFilter", "settings.antiAliasFilterForThe"],
                filters,
                index_setting(
                    s,
                    app_config::AUDIO_NAM_ANTI_ALIAS_PHASE,
                    app_config::AUDIO_NAM_ANTI_ALIAS_PHASE_DEFAULT as f64,
                ),
            )),
    );
    let tails = (0..=app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_MAX)
        .map(|b| {
            if b == 0 {
                tr("common.off").to_string()
            } else {
                tr_args("looper.bars", &[("count", &b)])
            }
        })
        .collect();
    let switching = section_card(
        tr_upper("settings.presetSwitching"),
        theme,
        choice_setting(
            s,
            theme,
            "set/tail-dd",
            app_config::AUDIO_PRESET_SWITCH_TAIL_BARS,
            ["settings.carryDelayReverbTails", "settings.letsThePresetYouJust"],
            tails,
            index_setting(
                s,
                app_config::AUDIO_PRESET_SWITCH_TAIL_BARS,
                app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_DEFAULT as f64,
            ),
        ),
    );
    col()
        .w_full()
        .gap(12.0)
        .child(processing)
        .child(nam)
        .child(switching)
        .children(s.looper_available().then(|| looper_card(s, theme)))
}

/// What the looper may keep, and the offset that lines takes up with the interface.
fn looper_card(s: &AppState, theme: &Theme) -> El {
    let l = &s.client.ext.looper;
    let options = ui_shared::LOOPER_MEMORY_BUDGET_OPTIONS;
    let chosen = options
        .iter()
        .position(|mb| (l.memory_budget_mb - *mb as f64).abs() < 16.0);
    let label = |mb: i32| {
        if mb < 1024 {
            tr_args("common.mb", &[("bytes", &mb)])
        } else {
            tr_args("looper.gb", &[("value", &(mb / 1024))])
        }
    };
    let shown = chosen.map_or(String::new(), |i| label(options[i]));
    let items = options
        .iter()
        .enumerate()
        .map(|(i, mb)| DropdownItem::new(label(*mb), chosen == Some(i)))
        .collect();
    let memory = dropdown(
        "set/loop-mem",
        s,
        theme,
        &shown,
        Some(140.0),
        30.0,
        items,
        move |s, i| {
            if let Some(mb) = options.get(i) {
                s.client.ext.looper.memory_budget_mb = *mb as f64;
                s.proto.set_looper(json!({ "memoryBudgetMb": mb }));
            }
        },
    )
    .help(tr("looper.memoryLimit"));
    let in_use = tr_args(
        "looper.mbInUse",
        &[
            ("memoryMb", &format!("{:.0}", l.memory_mb)),
            ("memoryBudgetMb", &format!("{:.0}", l.memory_budget_mb)),
        ],
    );
    section_card(
        tr_upper("looper.settings"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .child(setting_row(tr("looper.memoryLimit"), theme, memory))
            .children(setting_hint(&in_use, theme))
            .child(number_setting(
                s,
                theme,
                &LOOPER_OFFSET,
                &s.looper_offset_edit,
                l.align_offset_ms,
            )),
    )
}

static LOOPER_OFFSET: NumberSetting = NumberSetting {
    id: "loop-offset",
    store: |s, v| {
        s.client.ext.looper.align_offset_ms = v;
        s.proto.set_looper(json!({ "alignOffsetMs": v }));
    },
    label: "looper.timingOffset",
    hint: "",
    unit: "ms",
    min: ui_shared::LOOPER_ALIGN_OFFSET_MIN,
    max: ui_shared::LOOPER_ALIGN_OFFSET_MAX,
    per_unit: 1.0,
    steps: &[-5.0, -1.0, 1.0, 5.0],
    edit: |s| &mut s.looper_offset_edit,
};
