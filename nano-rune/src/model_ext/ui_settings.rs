//! The engine's `uiSettings` record as this UI shows it, with the web UI's keys and values
//! (`UiSettings` in `types.ts`).

use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The chain's two sizes as `signalPathHeight` holds them (`signalPath/layout.ts`).
pub const SIGNAL_PATH_CARDS: i64 = 96;
pub const SIGNAL_PATH_TILES: i64 = 48;
const SIGNAL_PATH_TILES_UP_TO: f64 = 80.0;

#[derive(Clone, Debug)]
pub struct UiSettings {
    pub control_bar_collapsed: bool,
    pub signal_path_collapsed: bool,
    pub signal_path_height: f64,
    /// Wrapping the chain at full density, and in a compact window.
    pub signal_path_wrap: bool,
    pub signal_path_wrap_compact: bool,
    /// The layout designer's groups of properties that are folded, by title in lower case.
    pub layout_groups_folded: Vec<String>,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            control_bar_collapsed: false,
            signal_path_collapsed: false,
            signal_path_height: SIGNAL_PATH_CARDS as f64,
            signal_path_wrap: false,
            signal_path_wrap_compact: true,
            layout_groups_folded: Vec::new(),
        }
    }
}

impl UiSettings {
    pub const KEYS: [&'static str; 6] = [
        "controlBarCollapsed",
        "signalPathCollapsed",
        "signalPathHeight",
        "signalPathWrap",
        "signalPathWrapCompact",
        "layoutDesignerCollapsedGroups",
    ];

    /// Takes one key's value; one of the wrong type is ignored.
    pub fn set(&mut self, key: &str, value: &Value) {
        let flag = match key {
            "controlBarCollapsed" => &mut self.control_bar_collapsed,
            "signalPathCollapsed" => &mut self.signal_path_collapsed,
            "signalPathWrap" => &mut self.signal_path_wrap,
            "signalPathWrapCompact" => &mut self.signal_path_wrap_compact,
            _ => {
                if let ("signalPathHeight", Some(height)) = (key, value.as_f64()) {
                    self.signal_path_height = height;
                } else if let ("layoutDesignerCollapsedGroups", Some(titles)) = (key, value.as_array()) {
                    self.layout_groups_folded = titles.iter().filter_map(|t| t.as_str().map(String::from)).collect();
                }

                return;
            }
        };

        if let Some(on) = value.as_bool() {
            *flag = on;
        }
    }

    /// Whether the chain shows tiles rather than cards (`densityFromSignalPathHeight`).
    pub fn chain_tiles(&self) -> bool {
        self.signal_path_height <= SIGNAL_PATH_TILES_UP_TO
    }
}

/// Values sent to the engine that it has not reported back yet, so a state message already on its
/// way does not undo them.
#[derive(Clone, Debug, Default)]
pub struct SentValues(HashMap<&'static str, (Value, Instant)>);

impl SentValues {
    const WAIT: Duration = Duration::from_secs(2);

    pub fn sent(&mut self, key: &'static str, value: Value) {
        self.0.insert(key, (value, Instant::now()));
    }

    /// Whether a reported value is to be shown: false while it is older than the one sent.
    pub fn accepts(&mut self, key: &str, reported: &Value) -> bool {
        let Some((value, at)) = self.0.get(key) else {
            return true;
        };

        let same = match (value.as_f64(), reported.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-4,
            _ => value == reported,
        };

        if !same && at.elapsed() < Self::WAIT {
            return false;
        }

        self.0.remove(key);
        true
    }
}
