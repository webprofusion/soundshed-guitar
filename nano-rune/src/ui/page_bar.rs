//! The one line over a page in a phone-sized window: a menu of the pages beside this one, what the
//! page is searched and narrowed with, and a "⋯" for the rest. What takes a row or a pane of its own
//! in a larger window opens from a button here. Held upright, the search goes on a second line.

use std::rc::Rc;

use rune::{Cursor, El, col, el, row, spacer, text};

use crate::app_state::{AppState, DropdownItem};
use crate::theme::Theme;
use crate::ui::library::chrome::{Ink, Menu, anchor_of, anchored, icon_button};
use crate::ui::library::toolbar::tool;
use crate::ui::library::{Popover, Surface, popovers};
use crate::ui::widgets::{attach_dropdown_trigger, icon_el};

/// How tall the controls on it are.
pub const BAR_H: f32 = 32.0;

/// What a button of a bar opens under itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    PresetFolders,
    PresetFilters,
    ToneFilters,
    RiffFilters,
    /// What the neck shows, and the instrument it is.
    Neck,
    PracticeProject,
}

impl Panel {
    pub fn key(self) -> &'static str {
        match self {
            Self::PresetFolders => "bar/folders",
            Self::PresetFilters => "bar/preset-filters",
            Self::ToneFilters => "bar/tone-filters",
            Self::RiffFilters => "bar/riff-filters",
            Self::Neck => "bar/neck",
            Self::PracticeProject => "bar/project",
        }
    }

    /// Its width, and the height to find room for.
    pub fn size(self) -> (f32, f32) {
        match self {
            Self::PresetFolders => (270.0, 250.0),
            Self::PresetFilters => (260.0, 170.0),
            Self::ToneFilters => (300.0, 190.0),
            Self::RiffFilters => (260.0, 150.0),
            Self::Neck => (330.0, 250.0),
            Self::PracticeProject => (290.0, 180.0),
        }
    }
}

/// The bar's parts, in the order they stand.
pub struct PageBar {
    lead: Vec<El>,
    find: Vec<El>,
    tail: Vec<El>,
}

impl PageBar {
    pub fn new(page: El) -> Self {
        Self {
            lead: vec![page],
            find: Vec::new(),
            tail: Vec::new(),
        }
    }

    /// Beside the page's name: which part of it is on show.
    pub fn lead(mut self, node: impl IntoIterator<Item = El>) -> Self {
        self.lead.extend(node);
        self
    }

    /// What the list is searched and narrowed with.
    pub fn find(mut self, node: impl IntoIterator<Item = El>) -> Self {
        self.find.extend(node);
        self
    }

    /// At the end of the line.
    pub fn tail(mut self, node: impl IntoIterator<Item = El>) -> Self {
        self.tail.extend(node);
        self
    }

    pub fn build(self, s: &AppState, theme: &Theme) -> El {
        let line = || row().w_full().min_w(0.0).gap(6.0).center_y();
        let bar = col().w_full().px(10.0).py(5.0).gap(5.0);
        let bar = if s.is_narrow() {
            let below = (!self.find.is_empty()).then(|| line().children(self.find));
            bar.child(line().children(self.lead).child(spacer()).children(self.tail))
                .children(below)
        } else {
            let gap = self.find.is_empty().then(spacer);
            bar.child(
                line()
                    .children(self.lead)
                    .children(self.find)
                    .children(gap)
                    .children(self.tail),
            )
        };
        col()
            .w_full()
            .child(bar)
            .child(el().w_full().h(1.0).fill(theme.border()))
    }
}

/// The page on show, by its name, and a menu of the ones beside it.
pub fn page_menu(
    s: &AppState,
    theme: &Theme,
    key: &str,
    name: El,
    help: &str,
    items: Vec<DropdownItem>,
    pick: impl Fn(&mut AppState, usize) + 'static,
) -> El {
    let open = s.dropdown.as_ref().is_some_and(|d| d.key == key);
    let button = row()
        .key(key)
        .role("combobox")
        .help(help)
        .label(help)
        .h(BAR_H)
        .px(11.0)
        .gap(8.0)
        .center_y()
        .radius(theme.corner(8.0))
        .fill(theme.tab_bg())
        .border(1.0, if open { theme.accent() } else { theme.border_medium() })
        .hover_border(theme.accent())
        .child(name)
        .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_secondary()));
    attach_dropdown_trigger(button, key, [140.0, BAR_H], items, Rc::new(pick))
}

/// A page's name as its menu button shows it.
pub fn page_name(theme: &Theme, name: &str) -> El {
    text(name).font(theme.ui_font(13.0, 650.0)).color(theme.text())
}

/// The "⋯" of a bar. `menu` is asked for its items as it opens.
pub fn more_menu(s: &AppState, theme: &Theme, key: &'static str, help: &str, menu: fn(&AppState) -> Menu) -> El {
    let ink = Ink::on(theme, Surface::Page);
    let button = icon_button(s, key, "ui-more", 15.0, ink.secondary, ink.hover(), help, move |s| {
        let at = anchor_of(s, key);
        menu(s).open(s, key, at);
    });
    anchored(button.size(BAR_H, BAR_H).border(1.0, ink.border), key)
}

/// A button that opens `panel`, with a count of what is set in it.
pub fn panel_button(s: &AppState, theme: &Theme, panel: Panel, label: &str, badge: usize, help: &str) -> El {
    let ink = Ink::on(theme, Surface::Page);
    tool(s, theme, ink, panel.key(), label, badge, false, true, help, move |s| {
        open_panel(s, panel)
    })
    .h(BAR_H)
}

/// The same with an icon in place of the words.
pub fn panel_icon(s: &AppState, theme: &Theme, panel: Panel, icon: &str, help: &str) -> El {
    let ink = Ink::on(theme, Surface::Page);
    let open = s.lib_ui.popover == Some(Popover::Panel(panel));
    let button = icon_button(s, panel.key(), icon, 15.0, ink.secondary, ink.hover(), help, move |s| {
        open_panel(s, panel)
    });
    let edge = if open { theme.accent() } else { ink.border };
    anchored(button.size(BAR_H, BAR_H).border(1.0, edge), panel.key())
}

fn open_panel(s: &mut AppState, panel: Panel) {
    s.dropdown = None;
    s.lib_ui.popover = Some(Popover::Panel(panel));
}

/// What is in an open panel.
pub fn panel_body(s: &AppState, theme: &Theme, panel: Panel) -> El {
    match panel {
        Panel::PresetFolders => crate::ui::presets::folder_panel(s, theme),
        Panel::PresetFilters => crate::ui::presets::filter_panel(s, theme),
        Panel::ToneFilters => crate::ui::tones_t3k::filter_panel(s, theme),
        Panel::RiffFilters => crate::ui::jam::riff_filter_panel(s, theme),
        Panel::Neck => crate::ui::jam::neck_panel(s, theme),
        Panel::PracticeProject => crate::ui::jam::project_panel(s, theme),
    }
}

/// How tall what is pressed in a panel is.
pub fn panel_control_h(s: &AppState) -> f32 {
    if s.client.ext.touch_controls() { 34.0 } else { 26.0 }
}

/// One of a few to choose from, under its name.
pub fn panel_choices<L: AsRef<str>>(
    s: &AppState,
    theme: &Theme,
    key: &str,
    legend: &str,
    labels: &[L],
    picked: Option<usize>,
    pick: impl Fn(&mut AppState, usize) + 'static,
) -> El {
    let pick = Rc::new(pick);
    let height = panel_control_h(s);
    let buttons = labels.iter().enumerate().map(|(i, label)| {
        let (on, pick) = (picked == Some(i), pick.clone());
        el().key(format!("{key}/{i}"))
            .role("button")
            .focusable(true)
            .h(height)
            .px(10.0)
            .center()
            .radius(6.0)
            .fill(if on {
                theme.accent_tint()
            } else {
                rune::Color::TRANSPARENT
            })
            .border(1.0, if on { theme.accent() } else { theme.modal_border() })
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| pick(s, i))
            .child(
                text(label.as_ref())
                    .font(theme.ui_font(11.5, 500.0))
                    .color(theme.modal_text()),
            )
    });
    col()
        .w_full()
        .gap(5.0)
        .child(panel_legend(theme, legend))
        .child(row().w_full().gap(5.0).flex_wrap().children(buttons))
}

pub fn panel_legend(theme: &Theme, legend: &str) -> El {
    text(legend)
        .font(theme.ui_font(10.5, 600.0))
        .color(theme.modal_text_muted())
}

/// Something to turn on and off in a panel.
pub fn panel_check(
    s: &AppState,
    theme: &Theme,
    key: &str,
    label: &str,
    on: bool,
    act: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("checkbox")
        .focusable(true)
        .w_full()
        .h(panel_control_h(s))
        .gap(8.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| act(s))
        .child(popovers::check_box(s, theme, on, theme.modal_border()))
        .child(text(label).font(theme.ui_font(12.0, 500.0)).color(theme.modal_text()))
}
