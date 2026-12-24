//! The Simple Cabinet's tools under its curve (`core/ui/ts/signalPath/paramsPanel/cabResponse.ts`).

use super::*;

/// "Simple Cab 4x12 Closed Dynamic": the voicing, which is what an export is.
fn export_name(node: &GraphNode, info: &EffectTypeInfo) -> String {
    let label = |key: &str| {
        info.find_param(key)
            .filter(|p| !p.labels.is_empty())
            .map(|p| format_param_value(p, node.param(key, p.default_value)))
    };
    let mut name = tr("effects.simpleCab").to_string();

    for part in [label("cabinet"), label("micType")].into_iter().flatten() {
        name.push(' ');
        name.push_str(&part);
    }

    name
}

pub(crate) fn build_simple_cab_tools(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let busy = s.client.ext.cab_busy.as_ref();
    let busy = busy.filter(|(id, _)| *id == node.id).map(|(_, job)| *job);
    let button =
        |key: &str, job: CabJob, label: &str, help: &'static str, press: std::rc::Rc<dyn Fn(&mut AppState)>| {
            skinned_button(
                key,
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(label),
                None,
                27.0,
                11.0,
                busy == Some(job),
                move |s| press(s),
            )
            .help(help)
        };
    let nid = node.id.clone();
    let open_match = move |s: &mut AppState| {
        // The browser reopens on the IR last matched.
        let last = s
            .client
            .ext
            .simple_cab_match
            .as_ref()
            .map(|m| m.resource_id.clone())
            .unwrap_or_default();
        s.close_all_popovers();
        s.client.simple_cab_match_node_id = nid.clone();
        s.resource_picker_for_cab_match = true;
        s.resource_picker_tab = crate::app_state::ResourcePickerTab::Library;
        s.resource_search = crate::text_field::TextEdit::new("");
        s.resource_picker = Some(ResourcePickerState {
            node_id: nid.clone(),
            resource_type: "ir".to_string(),
            resource_index: 0,
            search: String::new(),
            category: "cab".to_string(),
            original_resource_id: last,
            original_file_path: String::new(),
            original_source: Default::default(),
        });
    };
    let node_type = node.node_type.clone();
    let params = json!(node.params);
    let name = export_name(node, info);
    let nid = node.id.clone();
    let export = move |s: &mut AppState| {
        s.client.ext.cab_busy = Some((nid.clone(), CabJob::Export));
        s.proto.export_effect_as_ir(&node_type, params.clone(), &name);
    };
    row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(button(
            "scab/match",
            CabJob::Match,
            tr("effects.matchAnIr"),
            tr("effects.pickAnIrAndSet"),
            std::rc::Rc::new(open_match),
        ))
        .child(button(
            "scab/export",
            CabJob::Export,
            tr("effects.exportAsIr"),
            tr("effects.saveThisVoicingToThe"),
            std::rc::Rc::new(export),
        ))
        .children(busy.map(|job| {
            text(tr(match job {
                CabJob::Match => "common.matching",
                CabJob::Export => "effects.exporting",
            }))
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.text_muted())
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_export_is_named_after_the_voicing() {
        let labels = |key: &str, labels: &[&str]| EffectParamInfo {
            key: key.into(),
            labels: labels.iter().map(|l| (*l).to_string()).collect(),
            step: 1.0,
            max_value: 3.0,
            ..Default::default()
        };
        let info = EffectTypeInfo {
            parameters: vec![
                labels("cabinet", &["1x12 Open", "4x12 Closed"]),
                labels("micType", &["Dynamic", "Ribbon"]),
            ],
            ..Default::default()
        };
        let mut node = GraphNode::default();
        node.params.insert("cabinet".into(), 1.0);
        assert_eq!(export_name(&node, &info), "Simple Cab 4x12 Closed Dynamic");
    }
}
