use super::*;

pub(super) fn custom_effects(s: &AppState, theme: &Theme, col_q: &str) -> El {
    let mut list = col().w_full().gap(6.0);
    let mut shown_wasm = 0usize;

    for ce in &s.client.ext.custom_effects {
        if !col_q.is_empty() && !ce.name.to_lowercase().contains(col_q) && !ce.category.to_lowercase().contains(col_q) {
            continue;
        }

        shown_wasm += 1;

        let id_del = ce.id.clone();
        list = list.child(
            row()
                .key(format!("col/wasm/{}", ce.id))
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(ce.name.as_str())
                                .font(theme.ui_font(12.0, 600.0))
                                .color(theme.text())
                                .truncate(),
                        )
                        .child(
                            text(format!("{} · {}", ce.category, ce.description))
                                .font(theme.ui_font(10.0, 400.0))
                                .color(theme.text_muted())
                                .truncate(),
                        ),
                )
                .child({
                    let cname = ce.name.clone();
                    skinned_button(
                        &format!("col/wdel/{}", ce.id),
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        None,
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("settings.deleteCustomWasmEffect"),
                                tr_args("settings.deleteCustomEffectThisCannot", &[("cname", &cname)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteCustomEffect(id_del.clone()),
                            );
                        },
                    )
                }),
        );
    }

    if shown_wasm == 0 {
        list = list.child(
            text(if s.client.ext.custom_effects.is_empty() {
                tr("settings.noCustomWasmEffectsSaved")
            } else {
                tr("app.noMatchWasFound")
            })
            .font(theme.ui_font(11.5, 400.0))
            .color(theme.text_muted()),
        );
    }

    list
}
