//! What a MIDI slot points at, which slots a control has, and what is left to use
//! (`midiMapping.ts`, `automationTargets.ts`).
use crate::i18n::{tr, tr_args};
use crate::model::{ClientState, EffectTypeInfo};
use crate::model_ext::{AutomationSlot, AutomationState};

/// The parts of the target picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetSection {
    /// The slot's own address, when nothing else lists it.
    Current,
    /// The effects of the playing preset.
    Preset,
    App,
    Effects,
}

impl TargetSection {
    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Current => "common.current",
            Self::Preset => "midi.inThisPreset",
            Self::App => "midi.appControls",
            Self::Effects => "midi.allEffects",
        })
    }
}

/// An address a custom slot can drive, and where the picker lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct TargetOption {
    pub address: String,
    pub label: String,
    pub group: String,
    pub section: TargetSection,
}

/// Whether an address turns an effect on or off, not a parameter.
pub fn is_bypass_address(address: &str) -> bool {
    let mut parts = address.split('.');
    parts.next() == Some("node")
        && parts.next().is_some_and(|t| !t.is_empty())
        && matches!(parts.next(), Some("bypassed" | "bypass" | "enabled"))
        && parts.next().is_none()
}

pub fn is_tuner_address(address: &str) -> bool {
    address == "global.tuner"
}

/// Whether an address drives every effect of one kind in the chain playing, on or off.
pub fn is_stomp_address(address: &str) -> bool {
    address.starts_with("stomp.")
}

/// Whether an address is an on/off, which a press can switch to its other state.
pub fn is_on_off_address(address: &str) -> bool {
    is_bypass_address(address) || is_stomp_address(address) || is_tuner_address(address)
}

/// A setlist pad or a bank picks the preset, so only what shapes a preset maps per preset.
pub fn allows_preset_mapping(address: &str) -> bool {
    address.starts_with("node.")
        || is_stomp_address(address)
        || matches!(address, "global.inputTrim" | "global.outputTrim")
}

/// How many slots the user can add; the engine says, 16 until it has.
pub fn max_custom_slots(auto: &AutomationState) -> usize {
    if auto.max_custom_slots == 0 {
        16
    } else {
        auto.max_custom_slots
    }
}

/// How many slots one preset can hold.
pub fn max_preset_slots(auto: &AutomationState) -> usize {
    if auto.max_preset_slots == 0 {
        16
    } else {
        auto.max_preset_slots
    }
}

pub fn custom_slot_count(slots: &[AutomationSlot]) -> usize {
    slots.iter().filter(|s| !s.is_default && s.preset_id.is_empty()).count()
}

pub fn preset_slot_count(slots: &[AutomationSlot], preset_id: &str) -> usize {
    slots
        .iter()
        .filter(|s| !preset_id.is_empty() && s.preset_id == preset_id)
        .count()
}

/// The slot that drives an address in every preset, a default one first.
pub fn global_slot<'a>(slots: &'a [AutomationSlot], address: &str) -> Option<&'a AutomationSlot> {
    let mut on_address = slots.iter().filter(|s| s.preset_id.is_empty() && s.address == address);
    let first = on_address.next()?;

    if first.is_default {
        return Some(first);
    }

    on_address.find(|s| s.is_default).or(Some(first))
}

/// The preset's own slot for an address: the one tied to this node, else one tied to none.
pub fn preset_slot<'a>(
    slots: &'a [AutomationSlot],
    preset_id: &str,
    address: &str,
    node_selector: &str,
) -> Option<&'a AutomationSlot> {
    let on_address = || {
        slots
            .iter()
            .filter(|s| !preset_id.is_empty() && s.preset_id == preset_id && s.address == address)
    };

    if node_selector.is_empty() {
        return on_address().next();
    }

    on_address()
        .find(|s| s.node_selector == node_selector)
        .or_else(|| on_address().find(|s| s.node_selector.is_empty()))
}

/// The value Test sends, and whether the engine is to switch from the state it is in. A trigger
/// fires only on 0.5 or more, so it always gets 1.
pub fn test_press(slot: &AutomationSlot, is_trigger: bool) -> (f64, bool) {
    let switches = is_on_off_address(&slot.address);
    let toggles = switches || (!slot.midi_desc.is_empty() && slot.midi_mode == 2);
    let value = if toggles {
        if slot.value < 0.5 { 1.0 } else { 0.0 }
    } else if is_trigger || slot.value < 0.99 {
        1.0
    } else {
        0.0
    };
    (value, switches)
}

pub fn shows_test(slot: &AutomationSlot, is_trigger: bool) -> bool {
    is_trigger || !slot.is_default || is_tuner_address(&slot.address)
}

/// "CC 7 ch1".
pub fn midi_map_text(slot: &AutomationSlot) -> String {
    let event = match slot.midi_event_type {
        1 => "PC",
        2 => "NoteOn",
        3 => "NoteOff",
        4 => "PBend",
        _ => "CC",
    };

    let channel = if slot.midi_channel < 0 {
        "any".to_string()
    } else {
        (slot.midi_channel + 1).to_string()
    };
    format!("{event} {} ch{channel}", slot.midi_controller)
}

fn on_off_label(effect: &str, param: &str) -> String {
    let key = if param == "enabled" {
        "midi.onOff"
    } else {
        "midi.bypass"
    };
    tr_args(key, &[("effectLabel", &effect)])
}

fn boundary_targets() -> [(&'static str, &'static str); 2] {
    [
        ("node.input.gainDb", tr("common.input")),
        ("node.output.gainDb", tr("common.output")),
    ]
}

/// The groups of the app's own controls, by what their addresses start with.
const APP_GROUPS: [(&str, &str); 7] = [
    ("global.", "midi.global"),
    ("scene.", "common.scenes"),
    ("stomp.", "setlist.stompPads"),
    ("setlist.preset", "setlist.pads"),
    ("setlist.", "common.setlist"),
    ("preset.", "common.presets"),
    ("", "common.other"),
];

/// Every address a custom slot can point at, by section: each effect type in the playing preset
/// once, the app's own controls, then every effect (`buildTargetOptions`).
pub fn target_options(client: &ClientState) -> Vec<TargetOption> {
    let offered = |e: &&EffectTypeInfo| !e.catalog_hidden && !e.parameters.is_empty();
    let mut out: Vec<TargetOption> = Vec::new();
    let mut types: Vec<&str> = Vec::new();

    for node in client.active_preset.iter().flat_map(|p| &p.graph.nodes) {
        if types.contains(&node.node_type.as_str()) {
            continue;
        }

        types.push(&node.node_type);

        if let Some(e) = client.find_effect_type(&node.node_type).filter(offered) {
            push_effect(&mut out, e, &e.name, TargetSection::Preset);
        }
    }

    let app = |address: &str, label: &str, group: &str| TargetOption {
        address: address.to_string(),
        label: label.to_string(),
        group: tr(group).to_string(),
        section: TargetSection::App,
    };
    let mut registry: Vec<_> = client.ext.automation.registry.iter().collect();
    let group_of = |address: &str| APP_GROUPS.iter().position(|(start, _)| address.starts_with(start));
    registry.sort_by_key(|r| group_of(&r.address));
    out.extend(registry.iter().map(|r| {
        let group = APP_GROUPS[group_of(&r.address).unwrap_or(APP_GROUPS.len() - 1)].1;
        app(&r.address, &r.label, group)
    }));
    out.extend(boundary_targets().map(|(address, name)| {
        let label = tr_args("midi.gain", &[("name", &name)]);
        app(address, &label, "common.signalChain")
    }));

    let mut effects: Vec<&EffectTypeInfo> = client.catalog.iter().filter(offered).collect();
    effects.sort_by_cached_key(|e| (e.category.to_lowercase(), e.name.to_lowercase()));

    for e in effects {
        let group = if e.category.is_empty() {
            tr("common.effects")
        } else {
            e.category.as_str()
        };
        push_effect(&mut out, e, group, TargetSection::Effects);
    }

    out
}

fn push_effect(out: &mut Vec<TargetOption>, e: &EffectTypeInfo, group: &str, section: TargetSection) {
    let mut push = |param: &str, label: String| {
        out.push(TargetOption {
            address: format!("node.{}.{param}", e.effect_type),
            label,
            group: group.to_string(),
            section,
        });
    };

    for param in ["enabled", "bypassed"] {
        push(param, on_off_label(&e.name, param));
    }

    for p in &e.parameters {
        let name = if p.name.is_empty() { &p.key } else { &p.name };
        push(&p.key, format!("{}: {name}", e.name));
    }
}

/// The options with the slot's own address among them, so that editing a slot whose target is not
/// offered (an effect that is no longer there) does not move it to another.
pub fn with_current_target(mut options: Vec<TargetOption>, address: &str, label: &str) -> Vec<TargetOption> {
    if !address.is_empty() && !options.iter().any(|o| o.address == address) {
        options.insert(
            0,
            TargetOption {
                address: address.to_string(),
                label: label.to_string(),
                group: tr("common.current").to_string(),
                section: TargetSection::Current,
            },
        );
    }

    options
}

/// The label a slot on `address` gets when the user gives it none.
pub fn derive_label(client: &ClientState, address: &str) -> String {
    if let Some(r) = client.ext.automation.registry.iter().find(|r| r.address == address) {
        return r.label.clone();
    }

    if let Some((_, name)) = boundary_targets().iter().find(|(a, _)| *a == address) {
        return tr_args("midi.gain", &[("name", name)]);
    }

    let Some((effect_type, param)) = address.strip_prefix("node.").and_then(|r| r.split_once('.')) else {
        return tr("common.custom").to_string();
    };
    let info = client.find_effect_type(effect_type);
    let effect = info.map_or(effect_type, |e| e.name.as_str());

    if is_bypass_address(address) {
        return on_off_label(effect, param);
    }

    let name = info
        .and_then(|e| e.find_param(param))
        .map(|p| p.name.as_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(param);
    format!("{effect}: {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(id: &str, address: &str, preset: &str, selector: &str) -> AutomationSlot {
        AutomationSlot {
            slot_id: id.into(),
            address: address.into(),
            preset_id: preset.into(),
            node_selector: selector.into(),
            is_default: id.starts_with("default"),
            ..Default::default()
        }
    }

    #[test]
    fn preset_slots_do_not_use_up_the_custom_ones() {
        let slots = [
            slot("default.1", "global.tuner", "", ""),
            slot("custom.1", "node.amp.gain", "", ""),
            slot("preset.1", "node.amp.gain", "a", ""),
            slot("preset.2", "node.amp.bass", "a", ""),
            slot("preset.3", "node.amp.bass", "b", ""),
        ];
        assert_eq!(custom_slot_count(&slots), 1);
        assert_eq!(preset_slot_count(&slots, "a"), 2);
        assert_eq!(preset_slot_count(&slots, ""), 0);
    }

    #[test]
    fn a_control_finds_its_own_slot() {
        let slots = [
            slot("custom.1", "global.tuner", "", ""),
            slot("default.1", "global.tuner", "", ""),
            slot("preset.1", "node.amp.gain", "a", "id:one"),
            slot("preset.2", "node.amp.bass", "a", ""),
        ];
        assert_eq!(global_slot(&slots, "global.tuner").unwrap().slot_id, "default.1");
        assert!(global_slot(&slots, "node.amp.gain").is_none());
        // A slot tied to another node of the type is that node's.
        assert!(preset_slot(&slots, "a", "node.amp.gain", "id:two").is_none());
        assert!(preset_slot(&slots, "a", "node.amp.gain", "id:one").is_some());
        assert!(preset_slot(&slots, "a", "node.amp.bass", "id:two").is_some());
    }

    #[test]
    fn test_always_fires_a_trigger_and_switches_a_switch() {
        let mut s = slot("default.1", "setlist.preset1", "", "");
        s.value = 1.0;
        assert_eq!(test_press(&s, true), (1.0, false));
        s.address = "global.inputTrim".into();
        assert_eq!(test_press(&s, false), (0.0, false));
        s.value = 0.7;
        assert_eq!(test_press(&s, false), (1.0, false));
        s.address = "global.tuner".into();
        assert_eq!(test_press(&s, true), (0.0, true));
        s.address = "node.amp.enabled".into();
        s.value = 0.0;
        assert_eq!(test_press(&s, false), (1.0, true));
        assert!(!shows_test(&slot("default.2", "global.inputTrim", "", ""), false));
        assert!(shows_test(&slot("custom.2", "global.inputTrim", "", ""), false));
    }

    #[test]
    fn addresses_are_told_apart() {
        assert!(is_bypass_address("node.amp.enabled") && is_bypass_address("node.amp.bypassed"));
        assert!(!is_bypass_address("node.amp.gain") && !is_bypass_address("node.enabled"));
        assert!(allows_preset_mapping("node.amp.gain") && allows_preset_mapping("global.inputTrim"));
        assert!(!allows_preset_mapping("setlist.preset1") && !allows_preset_mapping("global.tuner"));
    }

    #[test]
    fn a_target_that_is_not_offered_stays_the_slots_own() {
        let offered = vec![TargetOption {
            address: "global.tuner".into(),
            label: "Tuner".into(),
            group: "Global".into(),
            section: TargetSection::App,
        }];
        assert_eq!(with_current_target(offered.clone(), "global.tuner", "x"), offered);
        let kept = with_current_target(offered, "node.gone.gain", "Gone: Gain");
        assert_eq!(
            (kept[0].address.as_str(), kept[0].label.as_str()),
            ("node.gone.gain", "Gone: Gain")
        );
    }

    #[test]
    fn mappings_read_as_they_do_in_the_web_view() {
        let mut s = slot("custom.1", "", "", "");
        s.midi_controller = 7;
        assert_eq!(midi_map_text(&s), "CC 7 ch1");
        s.midi_channel = -1;
        s.midi_event_type = 2;
        assert_eq!(midi_map_text(&s), "NoteOn 7 chany");
    }
}
