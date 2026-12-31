use super::*;

/// What choosing a row of a menu does.
type OnPick = Box<dyn Fn(&mut AppState, usize)>;

pub(super) fn build_ui_tab(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::UiSubTab;
    let sub_btn = |tab: UiSubTab, lbl: &'static str| {
        pill_tab(
            &format!("set/ui/{}", tab.as_usize()),
            theme,
            lbl,
            s.settings_ui_subtab == tab,
            move |s: &mut AppState| s.settings_ui_subtab = tab,
        )
    };

    let body = if s.settings_ui_subtab == UiSubTab::Interface {
        let wheel_adj = s.client.ext.setting_bool(
            app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS,
            app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS_DEFAULT,
        );
        let transitions = s.transition_animations();
        let native_ui = s.client.ext.setting_bool(app_config::UI_NATIVE_EDITOR, true);
        // Nothing to switch to where native is the only UI, as on Linux.
        let show_native_opt = s.client.ext.environment.native_editor && !s.client.ext.environment.native_editor_only;
        let compare_uis = s
            .client
            .ext
            .setting_bool(app_config::UI_COMPARE_EDITORS, app_config::UI_COMPARE_EDITORS_DEFAULT);
        // With the other debug tool, and wherever it is already on.
        let show_compare_opt = s.client.ext.environment.compare_editors
            && (compare_uis || s.client.ext.feature_enabled("debugStateCapture"));
        let dens_opts = [
            (DensityMode::Auto, "auto", tr("common.autoLayout")),
            (DensityMode::Compact, "compact", tr("common.compact")),
            (DensityMode::Full, "full", tr("common.full")),
        ];

        let dens_idx = match s.client.density {
            DensityMode::Auto => 0,
            DensityMode::Compact => 1,
            DensityMode::Full => 2,
        };

        let menu = |key: &str, label: &str, items: Vec<DropdownItem>, on: OnPick| {
            dropdown(key, s, theme, label, None, 30.0, items, on)
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .max_w(420.0)
        };
        let languages = &s.client.ext.environment.languages;
        let mut stack = col().w_full().gap(12.0);

        if languages.len() > 1 {
            let chosen = s
                .client
                .ext
                .setting_str(app_config::UI_LANGUAGE, app_config::UI_LANGUAGE_DEFAULT)
                .to_string();
            let current = languages.iter().position(|(code, _)| *code == chosen).unwrap_or(0);
            let codes: Vec<String> = languages.iter().map(|(code, _)| code.clone()).collect();
            let items = languages
                .iter()
                .enumerate()
                .map(|(i, (_, name))| DropdownItem::new(name.clone(), i == current))
                .collect();
            let pick = Box::new(move |s: &mut AppState, i: usize| {
                if let Some(code) = codes.get(i) {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::UI_LANGUAGE, json!(code));
                }
            });
            stack = stack.child(section_card(
                tr_upper("settings.language"),
                theme,
                col()
                    .w_full()
                    .gap(6.0)
                    .child(setting_row(
                        tr("settings.language"),
                        theme,
                        menu("set/ui-language", &languages[current].1, items, pick).help(tr("settings.language")),
                    ))
                    .children(setting_hint(tr("settings.languageTakesEffect"), theme)),
            ));
        }

        let dens_items = dens_opts
            .iter()
            .enumerate()
            .map(|(i, (_, _, lbl))| DropdownItem::new(*lbl, i == dens_idx))
            .collect();
        let pick_density = Box::new(move |s: &mut AppState, i: usize| {
            if let Some((mode, wire, _)) = dens_opts.get(i) {
                s.client.density = *mode;
                s.proto
                    .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!(wire));
            }
        });
        // How far a large window enlarges the chain and the effect panel (stage_zoom.rs).
        let max_zoom = s.stage_max_zoom();
        let max_zoom_items = ui_shared::STAGE_MAX_ZOOM_OPTIONS
            .iter()
            .map(|p| DropdownItem::new(format!("{p}%"), *p == max_zoom))
            .collect();
        let pick_max_zoom = Box::new(|s: &mut AppState, i: usize| {
            if let Some(percent) = ui_shared::STAGE_MAX_ZOOM_OPTIONS.get(i) {
                s.proto
                    .set_app_setting(&mut s.client, app_config::UI_STAGE_ZOOM_MAX, json!(percent));
            }
        });
        stack = stack
            .child(section_card(
                tr_upper("common.layout"),
                theme,
                col()
                    .w_full()
                    .gap(6.0)
                    .child(setting_row(
                        tr("settings.layoutDensity"),
                        theme,
                        menu("set/dens", dens_opts[dens_idx].2, dens_items, pick_density)
                            .help(tr("settings.layoutDensity")),
                    ))
                    .children(setting_hint(tr("settings.autoAdaptsTheInterfaceTo"), theme))
                    .child(setting_row(
                        tr("settings.stageMaxZoom"),
                        theme,
                        menu(
                            "set/stage-max-zoom",
                            &format!("{max_zoom}%"),
                            max_zoom_items,
                            pick_max_zoom,
                        )
                        .help(tr("settings.stageMaxZoom")),
                    ))
                    .children(setting_hint(tr("settings.stageMaxZoomHint"), theme))
                    .child(setting_toggle_row(
                        "set/transitions",
                        tr("settings.transitionAnimations"),
                        tr("settings.transitionAnimationsHint"),
                        transitions,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::UI_TRANSITION_ANIMATIONS,
                                json!(!transitions),
                            );
                        },
                    )),
            ))
            .child(section_card(
                tr_upper("common.controls"),
                theme,
                setting_toggle_row(
                    "set/wheel",
                    tr("settings.mouseWheelAdjustsControls"),
                    tr("settings.turnOffToStopThe"),
                    wheel_adj,
                    theme,
                    move |s| {
                        s.proto.set_app_setting(
                            &mut s.client,
                            app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS,
                            json!(!wheel_adj),
                        );
                    },
                ),
            ))
            .child(background_card(s, theme));

        if show_native_opt {
            let native_col = col().w_full().gap(10.0).child(setting_toggle_row(
                "set/native-ui",
                tr("settings.useNativeNanoEditor"),
                tr("settings.switchBetweenTheLightweightNative"),
                native_ui,
                theme,
                move |s| {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::UI_NATIVE_EDITOR, json!(!native_ui))
                },
            ));

            stack = stack.child(section_card(tr_upper("settings.nativeUi"), theme, native_col));
        }

        // For comparing the UIs: the host puts all of them in tabs (UiCompareEditor).
        if show_compare_opt {
            let compare_col = col().w_full().gap(10.0).child(setting_toggle_row(
                "set/compare-uis",
                tr("settings.showAllUisInTabs"),
                tr("settings.showAllUisInTabsHint"),
                compare_uis,
                theme,
                move |s| {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::UI_COMPARE_EDITORS, json!(!compare_uis))
                },
            ));
            stack = stack.child(section_card(tr_upper("settings.compareUisDebug"), theme, compare_col));
        }

        stack
    } else {
        let group = |core: bool| {
            let intro = if core {
                "data.featureGroups.core.description"
            } else {
                "data.featureGroups.power.description"
            };
            let mut rows = col().w_full().gap(6.0).children(setting_hint(data_text(intro), theme));

            for f in app_config::FEATURES
                .iter()
                .filter(|f| f.core == core && f.id != "toneBuilder")
            {
                // What the app actually does with the flag, including the Advanced Options fallback.
                let (k, on) = (f.key, s.client.ext.feature_enabled(f.id));
                rows = rows.child(setting_toggle_row(
                    &format!("set/flag/{k}"),
                    tr_text(f.label),
                    tr_text(f.description),
                    on,
                    theme,
                    move |s| s.proto.set_app_setting(&mut s.client, k, json!(!on)),
                ));
            }

            rows
        };
        let mut wrap = col()
            .w_full()
            .gap(12.0)
            .children(setting_hint(tr("settings.simplifyTheOptionsAvailableIn"), theme))
            .child(section_card(tr("settings.coreFeatures"), theme, group(true)))
            .child(section_card(tr("settings.powerFeatures"), theme, group(false)));

        if s.client.ext.feature_enabled("factoryPresetArchives") {
            let arch_load = s.client.ext.setting_bool(
                app_config::FACTORY_PRESETS_ARCHIVE_LOADING_ENABLED,
                app_config::FACTORY_PRESETS_ARCHIVE_LOADING_ENABLED_DEFAULT,
            );
            let exp_fx = s.client.ext.setting_bool(
                app_config::FACTORY_PRESETS_EXPORT_INCLUDES_EFFECT_PRESETS,
                app_config::FACTORY_PRESETS_EXPORT_INCLUDES_EFFECT_PRESETS_DEFAULT,
            );
            wrap = wrap.child(section_card(
                tr_upper("settings.factoryPresetArchives"),
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(setting_toggle_row(
                        "set/arch-load",
                        tr("settings.loadFactoryPresetArchivesOn"),
                        tr("settings.disableThisWhileAuthoringFactory"),
                        arch_load,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::FACTORY_PRESETS_ARCHIVE_LOADING_ENABLED,
                                json!(!arch_load),
                            );
                        },
                    ))
                    .child(setting_toggle_row(
                        "set/exp-fx",
                        tr("settings.includeMyEffectPresetsIn"),
                        tr("settings.folderAndAllPresetExports"),
                        exp_fx,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::FACTORY_PRESETS_EXPORT_INCLUDES_EFFECT_PRESETS,
                                json!(!exp_fx),
                            );
                        },
                    )),
            ));
        }

        wrap
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            text(tr("settings.userInterface"))
                .font(theme.title_font(16.0))
                .color(theme.text()),
        )
        .child(
            row()
                .gap(6.0)
                .child(sub_btn(UiSubTab::Interface, tr("settings.interface")))
                .child(sub_btn(UiSubTab::Features, tr("settings.features"))),
        )
        .child(body)
}

/// The user's own picture behind the effect panel, and how far it is faded.
fn background_card(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;
    let image = if ext.visualizer_bg_image.is_empty() {
        ext.setting_str(app_config::UI_VISUALIZER_BACKGROUND_IMAGE, "")
            .to_string()
    } else {
        ext.visualizer_bg_image.clone()
    };
    let fade = ext.visualizer_bg_fade.clamp(0.0, 0.9);
    let button = |key: &str, icon: &'static str, label: &str, disabled: bool, on: fn(&mut AppState)| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            narrow_icon(icon),
            Some(label),
            None,
            28.0,
            10.5,
            disabled,
            on,
        )
    };
    let buttons = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(button(
            "set/bg-pick",
            "ui-folder",
            tr("common.chooseImage"),
            false,
            |s| s.proto.send("browseUiBackgroundImage", json!({})),
        ))
        .child(button(
            "set/bg-clear",
            "ui-trash",
            tr("common.remove"),
            image.is_empty(),
            |s| s.proto.clear_ui_background_image(&mut s.client),
        ));
    let preview = (!image.is_empty()).then(|| {
        match s
            .assets
            .ui_background_image(&image, &ext.app_info.data_folder, &s.proto, 320.0)
        {
            Some(px) => el()
                .size(160.0, 90.0)
                .radius(6.0)
                .border(1.0, theme.border())
                .clip_rounded(6.0)
                .pixels_fit(&px, SurfaceFit::Fill),
            None => text(tr("settings.customImageSet"))
                .font(theme.ui_font(10.0, 500.0))
                .color(theme.accent()),
        }
    });
    let has_image = !image.is_empty();
    let slider = h_slider(
        "set/bg-fade",
        theme,
        if s.is_narrow() { 120.0 } else { 160.0 },
        (fade / 0.9) as f32,
        0.30 / 0.9,
        move |s, n| {
            if !has_image {
                return;
            }

            // Whole percent 0-90, the scale the three UIs share.
            let pct = (n as f64 * 90.0).round().clamp(0.0, 90.0);
            s.client.ext.visualizer_bg_fade = pct / 100.0;
            s.proto.set_app_setting(
                &mut s.client,
                app_config::UI_VISUALIZER_BACKGROUND_FADE,
                json!(pct as i64),
            );
        },
    )
    .help(tr("settings.fade"))
    .label(tr("settings.fade"));
    section_card(
        tr_upper("settings.effectPanelBackground"),
        theme,
        col()
            .w_full()
            .gap(8.0)
            .child(setting_row(tr("common.image"), theme, buttons))
            .children(preview)
            .child(setting_row(
                tr("settings.fade"),
                theme,
                row()
                    .gap(10.0)
                    .center_y()
                    .child(if has_image { slider } else { slider.opacity(0.4) })
                    .child(
                        text(format!("{:.0}%", fade * 100.0))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.text())
                            .w(36.0),
                    ),
            ))
            .children(setting_hint(tr("settings.yourOwnPictureBehindThe"), theme)),
    )
}

/// The text a shared data file has under `key`, in the app's language.
fn data_text(key: &str) -> &'static str {
    crate::strings_en::DATA
        .iter()
        .find(|e| e.key == key)
        .map_or("", |e| tr_text(e.other))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_feature_groups_have_their_introductions() {
        for group in ["core", "power"] {
            assert!(!data_text(&format!("data.featureGroups.{group}.description")).is_empty());
        }
    }
}
