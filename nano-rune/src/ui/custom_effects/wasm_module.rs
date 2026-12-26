use super::*;

/// What the panel adds under a Custom Effect's module slot: keeping the module in the library, and
/// what the module says of itself.
pub(super) fn build_wasm_effect_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> Option<El> {
    let module = node.resource_at(0)?;

    if module.resource_id.is_empty() && module.file_path.is_empty() {
        return None;
    }

    let nid = node.id.clone();
    let name = s.client.node_display_name(node);
    let save = skinned_button(
        "wasm/save-lib",
        theme,
        &s.assets,
        ButtonLook::Edged,
        Some("ui-save"),
        Some(tr("customEffects.saveToLibrary")),
        None,
        26.0,
        10.5,
        false,
        move |s| {
            s.wasm_designer.node_id = nid.clone();
            s.wasm_designer.name = crate::text_field::TextEdit::new(&name);
            s.wasm_designer.open = true;
            s.form_filled(crate::app_state::OpenForm::CustomEffect);
        },
    );
    let host = s
        .client
        .find_effect_type(&node.node_type)
        .map(|i| i.description.as_str());
    let info = s.client.node_effect_info(node);
    let about = info
        .map(|i| i.description.clone())
        .filter(|d| !d.is_empty() && host != Some(d.as_str()));
    let about = about.map(|d| {
        el().key("wasm/about").grow(1.0).min_w(0.0).help(d.clone()).child(
            text(d)
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.text_muted())
                .min_w(0.0)
                .truncate(),
        )
    });
    Some(row().w_full().gap(8.0).center_y().child(save).children(about))
}
