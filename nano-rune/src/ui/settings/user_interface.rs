use super::*;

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
        let native_ui = s.client.ext.setting_bool(app_config::UI_NATIVE_EDITOR, false);
        // Unset means on (Nano defaults to Rune), matching PluginProcessorAdapter::wantsRuneNativeEditor.
        let rune_ui = s.client.ext.setting_bool(
            app_config::UI_RUNE_NATIVE_EDITOR,
            app_config::UI_RUNE_NATIVE_EDITOR_DEFAULT,
        );
        // Nothing to switch to where native is the only UI, as on Linux.
        let show_native_opt = s.client.ext.environment.native_editor && !s.client.ext.environment.native_editor_only;
        let show_rune_opt = s.client.ext.environment.rune_native_editor;
        let compare_uis = s
            .client
            .ext
            .setting_bool(app_config::UI_COMPARE_EDITORS, app_config::UI_COMPARE_EDITORS_DEFAULT);
        let show_compare_opt = s.client.ext.environment.compare_editors;
        let bg_img = if !s.client.ext.visualizer_bg_image.is_empty() {
            s.client.ext.visualizer_bg_image.clone()
        } else {
            s.client
                .ext
                .setting_str(app_config::UI_VISUALIZER_BACKGROUND_IMAGE, "")
                .to_string()
        };
        let bg_fade = s.client.ext.visualizer_bg_fade.clamp(0.0, 0.9);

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

        let dens_lbl = dens_opts[dens_idx].2;

        let languages = &s.client.ext.environment.languages;
        let mut layout_inner = col().w_full().gap(10.0);

        if languages.len() > 1 {
            let chosen = s
                .client
                .ext
                .setting_str(app_config::UI_LANGUAGE, app_config::UI_LANGUAGE_DEFAULT)
                .to_string();
            let current = languages.iter().position(|(code, _)| *code == chosen).unwrap_or(0);
            let codes: Vec<String> = languages.iter().map(|(code, _)| code.clone()).collect();
            layout_inner = layout_inner.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(tr("settings.language"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(
                                text(tr("settings.languageTakesEffect"))
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted()),
                            ),
                    )
                    .child(dropdown(
                        "set/ui-language",
                        s,
                        theme,
                        &languages[current].1,
                        Some(140.0),
                        28.0,
                        languages
                            .iter()
                            .enumerate()
                            .map(|(i, (_, name))| DropdownItem::new(name.clone(), i == current))
                            .collect(),
                        move |s, i| {
                            if let Some(code) = codes.get(i) {
                                s.proto
                                    .set_app_setting(&mut s.client, app_config::UI_LANGUAGE, json!(code));
                            }
                        },
                    )),
            );
        }

        let layout_inner = layout_inner
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(tr("settings.layoutDensity"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(
                                text(tr("settings.autoAdaptsTheInterfaceTo"))
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted())
                                    .w_full()
                                    .wrap(),
                            ),
                    )
                    .child(dropdown(
                        "set/dens",
                        s,
                        theme,
                        dens_lbl,
                        Some(150.0),
                        28.0,
                        dens_opts
                            .iter()
                            .enumerate()
                            .map(|(i, (_, _, lbl))| DropdownItem::new(*lbl, i == dens_idx))
                            .collect(),
                        |s, idx| {
                            let (mode, wire) = match idx {
                                1 => (DensityMode::Compact, "compact"),
                                2 => (DensityMode::Full, "full"),
                                _ => (DensityMode::Auto, "auto"),
                            };

                            s.client.density = mode;
                            s.proto
                                .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!(wire));
                        },
                    )),
            )
            .child(setting_toggle_row(
                "set/transitions",
                tr("settings.transitionAnimations"),
                tr("settings.transitionAnimationsHint"),
                transitions,
                theme,
                move |s| {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::UI_TRANSITION_ANIMATIONS, json!(!transitions));
                },
            ))
            .child(setting_toggle_row(
                "set/wheel",
                tr("settings.mouseWheelAdjustsControls"),
                tr("settings.allowScrollingOverKnobsAnd"),
                wheel_adj,
                theme,
                move |s| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS,
                        json!(!wheel_adj),
                    );
                },
            ))
            .child(
                col()
                    .w_full()
                    .gap(8.0)
                    .child(fit_row(s, "set/bg", || {
                        row()
                            .center_y()
                            .gap(8.0)
                            .child(
                                text(tr("settings.effectPanelBackground"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(if !bg_img.is_empty() {
                                if let Some(px) = s.assets.ui_background_image(
                                    &bg_img,
                                    &s.client.ext.app_info.data_folder,
                                    &s.proto,
                                    96.0,
                                ) {
                                    el().size(48.0, 26.0)
                                        .radius(4.0)
                                        .border(1.0, theme.border())
                                        .clip_rounded(4.0)
                                        .pixels_fit(&px, SurfaceFit::Fill)
                                } else {
                                    text(tr("settings.customImageSet"))
                                        .font(theme.ui_font(10.0, 500.0))
                                        .color(theme.accent())
                                }
                            } else {
                                el()
                            })
                            .child(spacer())
                            .child(skinned_button(
                                "set/bg-pick",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                narrow_icon("ui-folder"),
                                Some(tr("common.chooseImage")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.proto.send("browseUiBackgroundImage", json!({}));
                                },
                            ))
                            .child(skinned_button(
                                "set/bg-clear",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                narrow_icon("ui-trash"),
                                Some(tr("common.remove")),
                                None,
                                26.0,
                                10.5,
                                bg_img.is_empty(),
                                |s| {
                                    s.proto.clear_ui_background_image(&mut s.client);
                                },
                            ))
                    }))
                    .child(
                        text(tr("settings.yourOwnPictureBehindThe"))
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.text_muted())
                            .w_full()
                            .wrap(),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(10.0)
                            .child(
                                text(tr("settings.backgroundFade"))
                                    .font(theme.ui_font(11.0, 500.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(spacer())
                            .child(if bg_img.is_empty() {
                                h_slider(
                                    "set/bg-fade",
                                    theme,
                                    160.0,
                                    (bg_fade / 0.9).clamp(0.0, 1.0) as f32,
                                    0.30 / 0.9,
                                    |_, _| {},
                                )
                                .opacity(0.4)
                            } else {
                                h_slider(
                                    "set/bg-fade",
                                    theme,
                                    160.0,
                                    (bg_fade / 0.9).clamp(0.0, 1.0) as f32,
                                    0.30 / 0.9,
                                    |s, n| {
                                        // Whole percent 0-90, the scale the WebView and Nano Q share.
                                        let pct = (n as f64 * 90.0).round().clamp(0.0, 90.0);
                                        s.client.ext.visualizer_bg_fade = pct / 100.0;
                                        s.proto.set_app_setting(
                                            &mut s.client,
                                            app_config::UI_VISUALIZER_BACKGROUND_FADE,
                                            json!(pct as i64),
                                        );
                                    },
                                )
                            })
                            .child(
                                text(format!("{:.0}%", bg_fade * 100.0))
                                    .font(theme.ui_font(10.5, 600.0))
                                    .color(theme.text())
                                    .w(36.0),
                            ),
                    ),
            );

        let mut stack =
            col()
                .w_full()
                .gap(12.0)
                .child(section_card(tr("settings.layoutControls"), theme, layout_inner));

        if show_native_opt || show_rune_opt {
            let mut native_col = col().w_full().gap(10.0);

            if show_native_opt {
                native_col = native_col.child(setting_toggle_row(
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
            }

            if show_rune_opt {
                native_col = native_col.child(setting_toggle_row(
                    "set/rune-native-ui",
                    tr("settings.useRustRuneForNano"),
                    tr("settings.whenNativeNanoUiIsSelected"),
                    rune_ui,
                    theme,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_RUNE_NATIVE_EDITOR, json!(!rune_ui))
                    },
                ));
            }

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
        let mut core_col = col().w_full().gap(10.0);
        let blends_on = s.client.ext.feature_enabled("blendTools");

        for f in app_config::FEATURES.iter().filter(|f| f.core) {
            let (k, fid, lbl, hint) = (f.key, f.id, tr_text(f.label), tr_text(f.description));
            // What the app actually does with the flag, including the Advanced Options fallback.
            let on = s.client.ext.feature_enabled(fid);
            let eff_hint = if fid == "resourceLibrary" && blends_on {
                tr("settings.showsTheLocalModelAnd")
            } else {
                hint
            };
            core_col = core_col.child(setting_toggle_row(
                &format!("set/flag/{k}"),
                lbl,
                eff_hint,
                on,
                theme,
                move |s| {
                    let next = !on;

                    if fid == "resourceLibrary" && !next && s.client.ext.feature_enabled("blendTools") {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::FEATURES_BLEND_TOOLS_ENABLED, json!(false));
                    }

                    if fid == "blendTools" && next && !s.client.ext.feature_enabled("resourceLibrary") {
                        s.proto.set_app_setting(
                            &mut s.client,
                            app_config::FEATURES_RESOURCE_LIBRARY_ENABLED,
                            json!(true),
                        );
                    }

                    s.proto.set_app_setting(&mut s.client, k, json!(next));
                },
            ));
        }

        let mut power_col = col().w_full().gap(10.0);

        for f in app_config::FEATURES.iter().filter(|f| !f.core && f.id != "toneBuilder") {
            let (k, lbl, hint) = (f.key, tr_text(f.label), tr_text(f.description));
            // What the app actually does with the flag, including the Advanced Options fallback.
            let on = s.client.ext.feature_enabled(f.id);
            power_col = power_col.child(setting_toggle_row(
                &format!("set/flag/{k}"),
                lbl,
                hint,
                on,
                theme,
                move |s| {
                    s.proto.set_app_setting(&mut s.client, k, json!(!on));
                },
            ));
        }

        let mut wrap = col()
            .w_full()
            .gap(12.0)
            .child(section_card(tr("settings.coreFeatures"), theme, core_col))
            .child(section_card(tr("settings.powerFeatures"), theme, power_col));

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
                        tr("settings.automaticallyLoadBundledFactoryPreset"),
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
                        tr("settings.bundleUserEffectPresetsWhen"),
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

// ── Tab 4: Collections (Composites, Blends, Effect Layouts, Custom WASM) ───────
