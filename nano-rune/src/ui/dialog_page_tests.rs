//! The large dialogs as pages of a small window (`app_state/dialog_pages.rs`).

use crate::app_state::{AppState, Destination, DialogPage, OpenForm};
use crate::model::{Page, Preset, ResourcePickerState};
use crate::text_field::TextEdit;
use crate::ui::shell::view;
use rune::{Env, Runtime};

type Open = fn(&mut AppState);

const PHONE: (f32, f32) = (800.0, 360.0);
const UPRIGHT: (f32, f32) = (390.0, 844.0);
const LARGE: (f32, f32) = (1280.0, 820.0);

const BETWEEN_THE_BARS: [(&str, Open); 6] = [
    ("pdet/card", open_details),
    ("geq/card", |s| s.global_eq_open = true),
    ("midi/card", |s| s.midi_modal_open = true),
    ("tsp/card", |s| s.ts_publish_modal_open = true),
    ("tspk/card", |s| s.ts_pack_modal_open = true),
    ("res-picker/card", |s| {
        s.resource_picker = Some(ResourcePickerState::default())
    }),
];

fn open_details(s: &mut AppState) {
    s.client.active_preset = Some(Preset {
        id: "p".into(),
        name: "P".into(),
        ..Default::default()
    });
    s.open_preset_details("p");
}

fn state((w, h): (f32, f32), page: Page) -> AppState {
    let mut s = AppState::for_ui_tests();
    s.viewport = [w, h];
    s.page = page;
    s.sync_dialog_pages();
    s
}

fn window(size: (f32, f32), open: Open) -> Runtime<AppState> {
    let mut s = state(size, Page::Tones);
    open(&mut s);
    s.sync_dialog_pages();
    let mut rt = Runtime::new(s, view, size, Env::new(true, 1.0));
    frames(&mut rt);
    rt
}

fn frames(rt: &mut Runtime<AppState>) {
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
}

fn rect(rt: &Runtime<AppState>, key: &str) -> Option<[f32; 4]> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .map(|e| e.rect)
}

#[test]
fn a_small_window_has_them_between_the_bars() {
    for size in [PHONE, UPRIGHT] {
        for (key, open) in BETWEEN_THE_BARS {
            let rt = window(size, open);
            let [x, y, w, h] = rect(&rt, key).unwrap_or_else(|| panic!("{key} is drawn"));
            let bar = rect(&rt, "ctrl/strip").expect("the preset bar shows");
            assert!((x - bar[0]).abs() < 1.0 && (w - bar[2]).abs() < 1.0, "{key}: {x} + {w}");
            assert!(y >= bar[1] + bar[3] && y + h < size.1 - 20.0, "{key}: {y} + {h}");
            assert!(h > size.1 * 0.5, "{key}: {h}");
        }
    }
}

#[test]
fn a_large_window_has_them_over_the_app() {
    for (key, open) in BETWEEN_THE_BARS {
        let rt = window(LARGE, open);
        let [x, _, w, _] = rect(&rt, key).unwrap_or_else(|| panic!("{key} is drawn"));
        assert!(
            (x + w * 0.5 - LARGE.0 * 0.5).abs() < 1.0 && w < 1000.0,
            "{key}: {x} + {w}"
        );
        assert!(rt.state.dialog_page().is_none(), "{key}");
    }
}

#[test]
fn the_editors_take_the_bars_room_and_leave_the_navigation() {
    let editors: [(&str, Open); 3] = [
        ("comp-ed/card", |s| s.composite_editor.open = true),
        ("wasm-ed/card", |s| s.wasm_designer.open = true),
        ("ld/page", |s| s.layout_designer.open = true),
    ];

    for (key, open) in editors {
        for (size, nav) in [(PHONE, "rail/tones"), (UPRIGHT, "pnav/tones")] {
            let rt = window(size, open);
            let [_, y, _, h] = rect(&rt, key).unwrap_or_else(|| panic!("{key} is drawn"));
            assert!(y + h > size.1 - 2.0, "{key}: {y} + {h}");
            assert!(rect(&rt, "ctrl/strip").is_none(), "{key}");
            assert!(rect(&rt, nav).is_some(), "{key}");
        }
    }
}

#[test]
fn escape_goes_back_one_and_the_navigation_closes_all() {
    let mut s = state(PHONE, Page::Tones);
    s.midi_modal_open = true;
    s.sync_dialog_pages();
    open_details(&mut s);
    s.sync_dialog_pages();
    assert_eq!(s.dialog_page(), Some(DialogPage::PresetDetails));
    assert!(s.escape(false));
    assert_eq!(s.dialog_page(), Some(DialogPage::Midi));

    open_details(&mut s);
    s.go_to(Destination::Page(Page::Tones));
    assert_eq!((s.dialog_page(), s.page), (None, Page::Tones));
}

#[test]
fn a_menu_of_the_bars_lies_over_one_and_closes_first() {
    let mut s = state(PHONE, Page::Chain);
    s.global_eq_open = true;
    s.sync_dialog_pages();
    s.close_all_popovers();
    s.options_sheet_open = true;
    s.sync_dialog_pages();
    assert!(s.escape(false));
    assert!(!s.options_sheet_open && s.global_eq_open);
}

#[test]
fn the_menu_that_opened_one_is_put_away() {
    let mut s = state(PHONE, Page::Chain);
    s.controls_sheet_open = true;
    s.global_eq_open = true;
    s.sync_dialog_pages();
    assert!(!s.controls_sheet_open && s.global_eq_open);
}

fn publishing(page: Page) -> AppState {
    let mut s = state(PHONE, page);
    s.ts_publish_modal_open = true;
    s.form_filled(OpenForm::Publish);
    s.ts_publish_title = TextEdit::new("new-title");
    s.sync_dialog_pages();
    s
}

#[test]
fn leaving_one_with_changes_asks_and_goes_on_with_the_answer() {
    let mut s = publishing(Page::Tones);
    s.go_to(Destination::Page(Page::Jam));
    assert!(s.confirm_modal.is_some() && s.ts_publish_modal_open);
    s.sync_dialog_pages();
    assert_eq!(s.page, Page::Tones);

    s.cancel_confirm();
    s.sync_dialog_pages();
    assert!(s.ts_publish_modal_open && s.page == Page::Tones);
    assert_eq!(s.ts_publish_title.text, "new-title");

    // An answer to its own close button goes nowhere else.
    s.close_dialog(DialogPage::Publish);
    s.go_on_without_saving();
    s.sync_dialog_pages();
    assert!(!s.ts_publish_modal_open && s.page == Page::Tones);

    let mut s = publishing(Page::Tones);
    s.go_to(Destination::Settings);
    s.go_on_without_saving();
    s.sync_dialog_pages();
    assert!(!s.ts_publish_modal_open && s.page == Page::Settings);
    assert_eq!(s.page_before_settings, Page::Tones);
}

#[test]
fn a_page_chosen_elsewhere_closes_them_the_same_way() {
    let mut s = publishing(Page::Chain);
    s.page = Page::Settings;
    s.sync_dialog_pages();
    assert!(s.confirm_modal.is_some() && s.page == Page::Chain);
    s.go_on_without_saving();
    s.sync_dialog_pages();
    assert!(!s.ts_publish_modal_open && s.page == Page::Settings);
}

#[test]
fn the_button_of_the_page_under_one_shows_that_page() {
    for page in [Page::Settings, Page::Tuner] {
        let mut s = state(PHONE, Page::Tones);

        if page == Page::Tuner {
            s.open_tuner();
        } else {
            s.toggle_settings();
        }

        s.global_eq_open = true;
        s.sync_dialog_pages();
        s.go_to(if page == Page::Tuner {
            Destination::Tuner
        } else {
            Destination::Settings
        });
        assert_eq!((s.dialog_page(), s.page), (None, page));
    }
}

#[test]
fn what_is_typed_stays_as_the_window_changes_size() {
    let mut s = publishing(Page::Tones);

    for (w, h) in [LARGE, PHONE, UPRIGHT] {
        s.viewport = [w, h];
        s.sync_dialog_pages();
        assert!(s.ts_publish_modal_open && s.confirm_modal.is_none());
        assert_eq!(s.ts_publish_title.text, "new-title");
    }
}

#[test]
fn the_page_under_one_keeps_its_place() {
    let mut rt = window(PHONE, |s| {
        s.page = Page::Settings;
    });
    let list = rt
        .elements()
        .into_iter()
        .filter_map(|e| e.key)
        .find(|key| rt.scroll_max_f64(key).is_some_and(|max| max.1 > 60.0))
        .expect("the settings scroll")
        .to_string();
    let (x, y) = rt.find(&list).unwrap();
    rt.wheel(x, y, -50.0);
    frames(&mut rt);
    let at = rt.scroll_offset_f64(&list).unwrap().1;
    assert!(at.abs() > 1.0, "{list} scrolled");

    rt.state.global_eq_open = true;
    rt.invalidate();
    frames(&mut rt);
    assert!(rect(&rt, "geq/card").is_some());
    rt.state.global_eq_open = false;
    rt.invalidate();
    frames(&mut rt);
    assert_eq!(rt.scroll_offset_f64(&list).unwrap().1, at);
}

fn picking(node_id: &str) -> AppState {
    let mut s = state(PHONE, Page::Chain);
    s.client.active_preset_id = "p1".into();
    s.sync_dialog_pages();
    s.resource_picker = Some(ResourcePickerState {
        node_id: node_id.into(),
        ..Default::default()
    });
    s.sync_dialog_pages();
    s
}

/// The new preset's nodes may share the slot's id, so nothing may be put back into them.
#[test]
fn the_picker_goes_with_its_preset() {
    let mut s = picking("amp");
    s.client.ext.t3k_preview_active = true;
    assert_eq!(s.dialog_page(), Some(DialogPage::ResourcePicker));
    s.client.active_preset_id = "p2".into();
    assert!(s.sync_dialog_pages());
    assert!(s.resource_picker.is_none() && !s.client.ext.t3k_preview_active);

    // A blend's models are the blend's own.
    let mut s = picking(crate::model_ext::BLEND_PICK_NODE);
    s.client.active_preset_id = "p2".into();
    s.sync_dialog_pages();
    assert!(s.resource_picker.is_some());
}

fn open_blend(s: &mut AppState) {
    let row = |i: usize| crate::model_ext::BlendModelMapping {
        resource_id: format!("model-{i}"),
        parameters: [("gain".to_string(), 0.2 * i as f64)].into(),
        ..Default::default()
    };
    let blend = crate::model_ext::BlendDefinition {
        name: "blend".into(),
        model_mappings: (0..5).map(row).collect(),
        ..Default::default()
    };
    crate::ui::designers::open_blend_editor(s, blend);
}

/// All of these are in sight at once: what scrolls them, and controls from their ends.
#[test]
fn a_phone_on_its_side_shows_a_form_whole() {
    let forms: [(&str, Open, &[&str]); 4] = [
        (
            "geq/card",
            |s| s.global_eq_open = true,
            &["geq/bands", "geq/gain/0", "geq/q/3"],
        ),
        (
            "tsp/body",
            |s| s.ts_publish_modal_open = true,
            &["tsp/go", "tsp/new-pack", "tsp/tag/studio"],
        ),
        (
            "tspk/body",
            |s| s.ts_pack_modal_open = true,
            &["tspk/publish", "tspk/image", "tspk/list"],
        ),
        (
            "blend-ed/card",
            open_blend,
            &[
                "be/name",
                "be/axis",
                "be/export-namz",
                "be/try/gain",
                "be/save",
                "be/row/model-2",
            ],
        ),
    ];

    for size in [(725.0, 336.0), PHONE] {
        for (scroller, open, controls) in &forms {
            let rt = window(size, *open);
            let [x, y, w, h] = rect(&rt, scroller).unwrap_or_else(|| panic!("{scroller} is drawn"));
            let hidden = rt.scroll_max_f64(scroller).map_or(0.0, |max| max.1);
            assert!(hidden < 1.0, "{scroller} at {size:?} scrolls by {hidden}");

            for key in *controls {
                let [cx, cy, cw, ch] = rect(&rt, key).unwrap_or_else(|| panic!("{key} is drawn"));
                assert!(cx >= x && cx + cw <= x + w, "{key} at {size:?}: {cx} + {cw}");
                // The buttons of a form are over what scrolls.
                assert!(cy + ch <= y + h && cy > 30.0, "{key} at {size:?}: {cy} + {ch}");
            }
        }
    }
}

/// The curve takes what the bands leave, and has its own height back in a large window.
#[test]
fn the_curve_has_the_height_the_bands_leave() {
    let open: Open = |s| s.global_eq_open = true;
    let height = |size| rect(&window(size, open), "eq-plot/geq").expect("the curve is drawn")[3];
    let (low, taller) = (height((725.0, 336.0)), height((725.0, 400.0)));
    assert!((64.0..140.0).contains(&low), "{low}");
    assert!((taller - low - 64.0).abs() < 1.0, "{low}, {taller}");
    assert_eq!(height(LARGE), 140.0);
}
