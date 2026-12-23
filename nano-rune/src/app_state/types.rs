use super::*;

macro_rules! define_tab_enum {
    ($name:ident { $($variant:ident = $idx:expr),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        #[repr(usize)]
        pub enum $name {
            #[default]
            $($variant = $idx,)+
        }

        impl $name {
            pub const fn as_usize(self) -> usize {
                self as usize
            }

            pub fn from_usize_clamped(v: usize) -> Self {
                const ALL: &[$name] = &[$($name::$variant),+];
                ALL[v.min(ALL.len() - 1)]
            }

            pub fn from_u64_clamped(v: u64) -> Self {
                Self::from_usize_clamped(usize::try_from(v).unwrap_or(usize::MAX))
            }
        }
    };
}

define_tab_enum!(PresetChooserTab {
    Presets = 0,
    MultiRig = 1,
});

define_tab_enum!(SavePresetTab {
    Details = 0,
    Advanced = 1,
});

define_tab_enum!(InputLevellingTab {
    Levelling = 0,
    PickupMatch = 1,
});

define_tab_enum!(MidiModalTab {
    Mappings = 0,
    Keyboard = 1,
    MidiLog = 2,
});

define_tab_enum!(TonesTab {
    Community = 0,
    YourPresets = 1,
    Tone3000 = 2,
    Library = 3,
});

define_tab_enum!(CommunitySection {
    Presets = 0,
    Packs = 1,
    Installed = 2,
    MyContent = 3,
});

impl CommunitySection {
    pub const fn wire_key(self) -> &'static str {
        match self {
            Self::Presets => "items",
            Self::Packs => "packs",
            Self::Installed => "installed",
            Self::MyContent => "mine",
        }
    }
}

define_tab_enum!(T3kMode {
    Discover = 0,
    Search = 1,
    Audio = 2,
    Favorites = 3,
});

define_tab_enum!(ResourcePickerTab {
    Library = 0,
    Tone3000 = 1,
});

define_tab_enum!(RpT3kMode {
    Browse = 0,
    ByAudio = 1,
    Favorites = 2,
});

define_tab_enum!(RpT3kDetailTab {
    Models = 0,
    Details = 1,
});

define_tab_enum!(JamSection {
    BackingSearch = 0,
    BackingFavs = 1,
    ScaleGuide = 2,
    RiffLibrary = 3,
    PracticeTool = 4,
});

define_tab_enum!(PracticeTab {
    Loops = 0,
    Tablature = 1,
    StemsAndBeat = 2,
    Links = 3,
});

define_tab_enum!(RiffFilter {
    All = 0,
    Favorites = 1,
    Unused = 2,
});

define_tab_enum!(SettingsTab {
    General = 0,
    AudioMidi = 1,
    DspPerf = 2,
    Ui = 3,
    Collections = 4,
    Help = 5,
});

define_tab_enum!(PerfSubTab {
    Diagnostics = 0,
    Processing = 1,
    LevelsSwitching = 2,
});

define_tab_enum!(UiSubTab {
    Interface = 0,
    Features = 1,
});

define_tab_enum!(CollectionsSubTab {
    Composites = 0,
    Blends = 1,
    Layouts = 2,
    CustomEffects = 3,
});

#[derive(Clone, Debug)]
pub enum PendingPresetAction {
    LoadPreset(String),
    LoadPresetWithScene(String, String),
    PreviewCommunityItem(String, String),
    StepPreset(i32),
    RandomPreset,
    NewPreset(String),
    TrailNav(usize),
    LoadComposite(String),
    NewComposite,
    SelectSetlistCursor(usize),
}

/// The payload a Models & IRs row carries while dragged onto the chain.
#[derive(Clone, Debug)]
pub struct LibraryResourceDrag {
    pub resource_type: String,
    pub library_id: String,
    pub file_path: String,
    pub name: String,
    pub category: String,
    pub indexed_only: bool,
}

/// The payload a Your Presets card carries while dragged onto a setlist pad.
#[derive(Clone, Debug)]
pub struct PresetDrag {
    pub preset_id: String,
    pub name: String,
}

/// Payload for dragging an assigned setlist pad onto another pad to move/swap it.
#[derive(Clone, Debug)]
pub struct SetlistPadDrag {
    pub bank_id: String,
    pub from_index: usize,
    pub preset_id: String,
    pub name: String,
}

/// Models & IRs audition (WebView signalPath/resourceAudition.ts): ▶ loads a row into its node,
/// and a bar keeps it, puts back what was there, or steps to the list's neighbours.
#[derive(Clone, Debug)]
pub struct AuditionState {
    pub preset_id: String,
    pub node_id: String,
    pub node_label: String,
    pub resource_type: String,
    /// What the slot held before the first listen; both empty is an empty slot.
    pub original_id: String,
    pub original_path: String,
    pub current_key: String,
    pub current_name: String,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    /// Download these missing TONE3000 models again, under their library ids.
    DownloadMissingModels(Vec<crate::model_ext::MissingResource>),
    DeletePreset(String),
    DeleteScene(String),
    DeleteRiff(String),
    DeletePracticeProject(String),
    DeletePracticeLoop(usize),
    DeletePracticeLink(String),
    OverwritePracticeProject,
    BrowsePracticeFile,
    DeleteFolder(String),
    /// Take a model/IR folder (by path) off the library's list; its files stay on disk.
    RemoveLibraryFolder(String),
    /// A saved library filter, by name.
    DeleteSavedFilter(String),
    DeleteLibraryResource(String, String), // (resource_type, resource_id)
    /// Several library entries at once (the bulk bar), as (resource_type, resource_id).
    DeleteLibraryResources(Vec<(String, String)>),
    /// "Remove unused": the app-stored models and IRs; the engine keeps any that are in use.
    CleanupUnusedResources(Vec<(String, String)>),
    DeleteSetlistBank(String),
    ClearSetlistPad(String, usize),
    OverwriteSetlistPad(String, usize, String, String), // (bank_id, index, preset_id, preset_name)
    ClearLooper,
    LoadLooperProject(String),
    DeleteLooperProject(String),
    DeleteCommunityItem(String),
    UninstallCommunityPack(String, String), // (id, title)
    DeleteBlend(String),
    DeleteComposite(String),
    DeleteLayout(String, String, String), // (effect_type, layout_id, blend_id)
    DeleteCustomEffect(String),
    DeleteEffectPreset(String, String),            // (effect_type, preset_id)
    OverwriteEffectPreset(String, String, String), // (effect_type, name, node_id)
    DeleteInputLevellingProfile(String),
    Noop,
    RenamePresetFolder(String),
    DeleteMultiRigPreset(String),
    DeleteScaleProgression(String),
    DeleteMidiSlot(String),
    DeleteLooperLayer(String),
    DiscardBlendEditor,
    DiscardCompositeEditor,
    DiscardLayoutDesigner,
    ResetLayoutDesigner,
    DiscardRiffEdit,
}

impl ConfirmAction {
    /// Whether it takes something away for good; its button is drawn as a warning.
    pub fn is_destructive(&self) -> bool {
        !matches!(
            self,
            Self::DownloadMissingModels(..)
                | Self::OverwriteSetlistPad(..)
                | Self::OverwriteEffectPreset(..)
                | Self::OverwritePracticeProject
                | Self::BrowsePracticeFile
                | Self::LoadLooperProject(..)
                | Self::RenamePresetFolder(..)
                | Self::Noop
        )
    }
}

#[derive(Clone, Debug)]
pub struct ConfirmModalState {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: ConfirmAction,
    pub danger: bool,
    pub alert_only: bool,
    pub prompt: Option<(String, TextEdit)>,
}

#[derive(Clone, Debug)]
pub struct KnobValueEdit {
    pub key: String,
    pub edit: TextEdit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqHandleKind {
    Main,
    QLeft,
    QRight,
}

#[derive(Clone, Debug)]
pub struct EqDragState {
    pub band_idx: usize,
    pub kind: EqHandleKind,
    pub start_x: f32,
    pub start_y: f32,
    pub tooltip: String,
}

/// One entry of a [`DropdownMenu`]: a pickable row, or a group heading when `header` is set.
#[derive(Clone, Debug, Default)]
pub struct DropdownItem {
    pub label: String,
    pub header: bool,
    pub selected: bool,
    pub disabled: bool,
    pub icon: Option<String>,
    pub subtitle: Option<String>,
}

impl DropdownItem {
    pub fn new(label: impl Into<String>, selected: bool) -> Self {
        Self {
            label: label.into(),
            header: false,
            selected,
            disabled: false,
            icon: None,
            subtitle: None,
        }
    }
    pub fn header(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            header: true,
            selected: false,
            disabled: false,
            icon: None,
            subtitle: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn is_pickable(&self) -> bool {
        !self.header && !self.disabled
    }
}

pub type DropdownPickFn = std::rc::Rc<dyn Fn(&mut AppState, usize)>;

/// The open list of a `widgets::dropdown` (the WebView's `<select>`), drawn above everything,
/// under its trigger. `on_pick` gets the index into `items`.
pub struct DropdownMenu {
    pub key: String,
    pub anchor: [f32; 4],
    pub items: Vec<DropdownItem>,
    pub highlighted: Option<usize>,
    pub on_pick: DropdownPickFn,
}

impl DropdownMenu {
    pub fn initial_highlight(items: &[DropdownItem]) -> Option<usize> {
        items
            .iter()
            .position(|it| it.selected && it.is_pickable())
            .or_else(|| items.iter().position(|it| it.is_pickable()))
    }

    pub fn move_highlight(&mut self, delta: isize) {
        let pickable: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| it.is_pickable().then_some(i))
            .collect();

        if pickable.is_empty() {
            self.highlighted = None;
            return;
        }

        let cur_pos = self.highlighted.and_then(|h| pickable.iter().position(|&i| i == h));

        let next_pos = match cur_pos {
            Some(pos) => ((pos as isize + delta).rem_euclid(pickable.len() as isize)) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    pickable.len() - 1
                }
            }
        };

        self.highlighted = Some(pickable[next_pos]);
    }

    pub fn jump_first(&mut self) {
        self.highlighted = self.items.iter().position(|it| it.is_pickable());
    }

    pub fn jump_last(&mut self) {
        self.highlighted = self.items.iter().rposition(|it| it.is_pickable());
    }

    pub fn jump_typeahead(&mut self, ch: char) -> bool {
        let lower = ch.to_ascii_lowercase();
        let n = self.items.len();

        if n == 0 {
            return false;
        }

        let start = self.highlighted.map(|h| (h + 1) % n).unwrap_or(0);

        for offset in 0..n {
            let idx = (start + offset) % n;
            let it = &self.items[idx];

            if it.is_pickable() && it.label.chars().next().is_some_and(|c| c.to_ascii_lowercase() == lower) {
                self.highlighted = Some(idx);
                return true;
            }
        }

        false
    }
}

/// Top-level application state owned by Rune's `Runtime<AppState>`.
#[derive(Default)]
pub struct PracticeTabSync {
    pub viewport: Option<[f32; 4]>,
    pub scroll_viewport: Option<[f32; 4]>,
    pub last_bounds_sig: String,
    pub last_loaded_gen: u64,
    pub last_track_idx: usize,
    pub last_staves: String,
    pub last_pos_ms: i64,
    pub last_playing: bool,
}

pub struct BlendEditorState {
    pub open: bool,
    pub draft: crate::model_ext::BlendDefinition,
    pub name: TextEdit,
    pub search: TextEdit,
    pub columns: Vec<String>,
    pub pack_filter: String,
    pub try_active: bool,
    pub try_values: std::collections::BTreeMap<String, f64>,
}

impl Default for BlendEditorState {
    fn default() -> Self {
        Self {
            open: false,
            draft: crate::model_ext::BlendDefinition::default(),
            name: TextEdit::new(tr("app.myNamBlend")),
            search: TextEdit::new(""),
            columns: vec!["gain".to_string()],
            pack_filter: String::new(),
            try_active: false,
            try_values: std::collections::BTreeMap::new(),
        }
    }
}

pub struct CompositeEditorState {
    pub open: bool,
    pub id: String,
    pub name: TextEdit,
    pub category: String,
    pub desc: TextEdit,
    pub author: TextEdit,
    pub tags: TextEdit,
    pub show_advanced: bool,
    pub selected_param: Option<usize>,
    pub selected_res: Option<usize>,
    pub editing_param_idx: Option<usize>,
    pub ep_id_edit: TextEdit,
    pub ep_label_edit: TextEdit,
    pub ep_min_edit: TextEdit,
    pub ep_max_edit: TextEdit,
    pub ep_def_edit: TextEdit,
    pub ep_unit_edit: TextEdit,
    pub params: Vec<crate::model_ext::CompositeExposedParam>,
    pub resources: Vec<crate::model_ext::CompositeExposedResource>,
}

impl Default for CompositeEditorState {
    fn default() -> Self {
        Self {
            open: false,
            id: String::new(),
            name: TextEdit::new(tr("app.myCompositeEffect")),
            category: "channel".to_string(),
            desc: TextEdit::new(""),
            author: TextEdit::new(""),
            tags: TextEdit::new(""),
            show_advanced: false,
            selected_param: None,
            selected_res: None,
            editing_param_idx: None,
            ep_id_edit: TextEdit::new(""),
            ep_label_edit: TextEdit::new(""),
            ep_min_edit: TextEdit::new(""),
            ep_max_edit: TextEdit::new(""),
            ep_def_edit: TextEdit::new(""),
            ep_unit_edit: TextEdit::new(""),
            params: Vec::new(),
            resources: Vec::new(),
        }
    }
}

pub struct LayoutDesignerState {
    pub open: bool,
    pub effect_type: String,
    pub blend_id: String,
    pub id: String,
    pub name: TextEdit,
    pub w: f32,
    pub h: f32,
    pub bg_hex: TextEdit,
    pub bg_grad: TextEdit,
    pub bg_image_id: String,
    pub use_default: bool,
    pub preview: bool,
    pub zoom: f32,
    pub shadow_enabled: bool,
    pub scaling_mode: String,
    pub controls: Vec<(String, f32, f32, String)>, // (paramKey, x, y, type)
    pub overlays: Vec<crate::layouts::LayoutOverlay>,
    pub text_labels: Vec<crate::layouts::LayoutTextLabel>,
    pub selected_kind: String, // "control" | "overlay" | "label"
    pub selected_idx: Option<usize>,
    pub img_picker_open: bool,
    pub img_target: String, // "background" | "knob" | "overlay"
    pub img_cat: String,
    pub saving: bool,
    pub save_error: String,
    pub label_text_edit: TextEdit,
    pub undo: Vec<LayoutDraft>,
    pub redo: Vec<LayoutDraft>,
    pub snap_grid: bool,
    /// The layout's JSON as it was opened, which a save writes the edits over.
    pub base_json: Option<serde_json::Value>,
    /// What a save would have written when the layout was opened, to tell whether anything changed.
    pub saved_json: Option<serde_json::Value>,
    /// The effect's model and IR slots, for the controls that place one.
    pub resource_slots: Vec<crate::layouts::LayoutResourceSlot>,
}

/// Everything about a layout that an edit in the designer can change: one undo step.
#[derive(Clone, PartialEq)]
pub struct LayoutDraft {
    pub w: f32,
    pub h: f32,
    pub bg_hex: String,
    pub bg_grad: String,
    pub bg_image_id: String,
    pub use_default: bool,
    pub shadow_enabled: bool,
    pub scaling_mode: String,
    pub controls: Vec<(String, f32, f32, String)>,
    pub overlays: Vec<crate::layouts::LayoutOverlay>,
    pub text_labels: Vec<crate::layouts::LayoutTextLabel>,
    pub base_json: Option<serde_json::Value>,
}

impl Default for LayoutDesignerState {
    fn default() -> Self {
        Self {
            open: false,
            effect_type: String::new(),
            blend_id: String::new(),
            id: String::new(),
            name: TextEdit::new(tr("common.customLayout")),
            w: 560.0,
            h: 320.0,
            bg_hex: TextEdit::new("#181B22"),
            bg_grad: TextEdit::new(""),
            bg_image_id: String::new(),
            use_default: false,
            preview: false,
            zoom: 1.0,
            shadow_enabled: false,
            scaling_mode: "fit-width".to_string(),
            controls: Vec::new(),
            overlays: Vec::new(),
            text_labels: Vec::new(),
            selected_kind: "control".to_string(),
            selected_idx: None,
            img_picker_open: false,
            img_target: "background".to_string(),
            img_cat: "all".to_string(),
            saving: false,
            save_error: String::new(),
            label_text_edit: TextEdit::new(""),
            undo: Vec::new(),
            redo: Vec::new(),
            snap_grid: true,
            base_json: None,
            saved_json: None,
            resource_slots: Vec::new(),
        }
    }
}

pub struct WasmDesignerState {
    pub open: bool,
    pub node_id: String,
    pub name: TextEdit,
    pub category: String,
    pub desc: TextEdit,
    pub tags: TextEdit,
}

impl Default for WasmDesignerState {
    fn default() -> Self {
        Self {
            open: false,
            node_id: String::new(),
            name: TextEdit::new(tr("app.customWasmEffect")),
            category: "utility".to_string(),
            desc: TextEdit::new(""),
            tags: TextEdit::new(""),
        }
    }
}
