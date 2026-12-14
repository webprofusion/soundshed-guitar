#![allow(dead_code)]

use crate::theme::argb;
use rune::{Color, Image, ImageCache, Pixels, Waker};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Embedded custom fonts from `core/nativeui/fonts/` so every theme (Inter, Archivo, Oswald, Fraunces)
/// renders identically to Nano Q and the WebView UI.
pub const EMBEDDED_FONTS: &[&[u8]] = &[
    include_bytes!("../../../../core/nativeui/fonts/Inter-Regular.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Inter-Medium.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Archivo-Medium.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Archivo-SemiBold.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Archivo-Bold.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Archivo-ExtraBold.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Oswald-Medium.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Oswald-SemiBold.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Oswald-Bold.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Fraunces-SemiBold.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Fraunces-Bold.ttf"),
    include_bytes!("../../../../core/nativeui/fonts/Fraunces-ExtraBold.ttf"),
];

#[derive(Clone, Debug)]
pub struct CategoryPresentation {
    pub id: String,
    pub name: String,
    pub colour: Color,
    pub icon: String,
    pub equipment_image: String,
}

#[derive(Clone, Debug, Default)]
pub struct EffectEntry {
    pub icon: String,
    pub equipment_image: String,
}

#[derive(Clone, Debug)]
pub struct EffectPresentation {
    pub default_icon: String,
    pub default_node_class: String,
    pub category_order: Vec<String>,
    pub node_category_aliases: HashMap<String, String>,
    pub node_classes: HashMap<String, String>,
    pub categories: HashMap<String, CategoryPresentation>,
    pub effects_by_guid: HashMap<String, EffectEntry>,
}

impl Default for EffectPresentation {
    fn default() -> Self {
        Self {
            default_icon: "gear".to_string(),
            default_node_class: "utility".to_string(),
            category_order: Vec::new(),
            node_category_aliases: HashMap::new(),
            node_classes: HashMap::new(),
            categories: HashMap::new(),
            effects_by_guid: HashMap::new(),
        }
    }
}

fn parse_hex_color(s: &str) -> Option<Color> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 {
            let rgb = u32::from_str_radix(hex, 16).ok()?;
            return Some(argb(0xFF00_0000 | rgb));
        }
    }
    None
}

impl EffectPresentation {
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(val) = serde_json::from_str::<Value>(&text) else {
            return Self::default();
        };
        let mut p = Self::default();
        if let Some(s) = val.get("defaultIcon").and_then(|v| v.as_str()) {
            p.default_icon = s.to_string();
        }
        if let Some(s) = val.get("defaultNodeClass").and_then(|v| v.as_str()) {
            p.default_node_class = s.to_string();
        }
        if let Some(arr) = val.get("categoryOrder").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    p.category_order.push(s.to_string());
                }
            }
        }
        if let Some(obj) = val.get("nodeCategoryAliases").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    p.node_category_aliases.insert(k.to_lowercase(), s.to_lowercase());
                }
            }
        }
        if let Some(obj) = val.get("nodeClasses").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    p.node_classes.insert(k.to_lowercase(), s.to_lowercase());
                }
            }
        }
        if let Some(obj) = val.get("categories").and_then(|v| v.as_object()) {
            for (id, c) in obj {
                let name = c.get("name").and_then(|v| v.as_str()).unwrap_or(id).to_string();
                let colour = c
                    .get("color")
                    .and_then(|v| v.as_str())
                    .and_then(parse_hex_color)
                    .unwrap_or(argb(0xFF808080));
                let icon = c.get("icon").and_then(|v| v.as_str()).unwrap_or("gear").to_string();
                let equipment_image = c
                    .get("equipmentImage")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                p.categories.insert(
                    id.to_lowercase(),
                    CategoryPresentation {
                        id: id.to_lowercase(),
                        name,
                        colour,
                        icon,
                        equipment_image,
                    },
                );
            }
        }
        if let Some(obj) = val.get("effects").and_then(|v| v.as_object()) {
            for (guid, e) in obj {
                let icon = e.get("icon").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let equipment_image = e
                    .get("equipmentImage")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                p.effects_by_guid.insert(guid.to_lowercase(), EffectEntry { icon, equipment_image });
            }
        }
        p
    }

    pub fn alias_category(&self, cat: &str) -> String {
        let lower = cat.to_lowercase();
        self.node_category_aliases
            .get(&lower)
            .cloned()
            .unwrap_or(lower)
    }

    pub fn node_class(&self, category: &str) -> &str {
        let aliased = self.alias_category(category);
        self.node_classes
            .get(&aliased)
            .map(|s| s.as_str())
            .unwrap_or(self.default_node_class.as_str())
    }

    pub fn category_colour(&self, category: &str) -> Color {
        let aliased = self.alias_category(category);
        self.categories
            .get(&aliased)
            .map(|c| c.colour)
            .unwrap_or(argb(0xFF97A1B4))
    }

    pub fn icon_for(&self, effect_type: &str, category: &str) -> String {
        if let Some(e) = self.effects_by_guid.get(&effect_type.to_lowercase()) {
            if !e.icon.is_empty() {
                return e.icon.clone();
            }
        }
        let aliased = self.alias_category(category);
        if let Some(c) = self.categories.get(&aliased) {
            if !c.icon.is_empty() {
                return c.icon.clone();
            }
        }
        self.default_icon.clone()
    }

    pub fn equipment_image(&self, effect_type: &str, category: &str) -> Option<String> {
        if let Some(e) = self.effects_by_guid.get(&effect_type.to_lowercase()) {
            if !e.equipment_image.is_empty() {
                return Some(e.equipment_image.clone());
            }
        }
        let aliased = self.alias_category(category);
        if let Some(c) = self.categories.get(&aliased) {
            if !c.equipment_image.is_empty() {
                return Some(c.equipment_image.clone());
            }
        }
        None
    }
}

/// Resolves the `core/ui` asset directory from the executable or workspace.
pub fn resolve_ui_asset_root() -> PathBuf {
    if let Ok(env_root) = std::env::var("SOUNDSHED_RUNE_ASSETS") {
        let p = PathBuf::from(env_root);
        if p.join("data/effect-presentation.json").exists() {
            return p;
        }
    }
    let candidates = [
        PathBuf::from("core/ui"),
        PathBuf::from("../core/ui"),
        PathBuf::from("../../core/ui"),
        PathBuf::from("../../../core/ui"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../core/ui"),
    ];
    for c in candidates {
        if c.join("data/effect-presentation.json").exists() {
            return c.canonicalize().unwrap_or(c);
        }
    }
    PathBuf::from("core/ui")
}

/// Manages cached raster images (theme textures, equipment art, thumbnails) and SVG icons.
pub struct Assets {
    pub root: PathBuf,
    pub presentation: EffectPresentation,
    cache: ImageCache,
    images: RefCell<HashMap<String, Option<Image>>>,
    icons: RefCell<HashMap<String, Option<Image>>>,
}

impl Assets {
    pub fn new(root: PathBuf, waker: Waker) -> Self {
        let presentation = EffectPresentation::load(&root.join("data/effect-presentation.json"));
        let cache = ImageCache::new(waker);
        Self {
            root,
            presentation,
            cache,
            images: RefCell::new(HashMap::new()),
            icons: RefCell::new(HashMap::new()),
        }
    }

    pub fn set_waker(&mut self, waker: Waker) {
        self.cache = ImageCache::new(waker);
        self.images.borrow_mut().clear();
        self.icons.borrow_mut().clear();
    }

    /// Loads a raster image relative to `core/ui/` (e.g. `images/equipment/amp.png` or `images/themes/...`),
    /// downscaled to keep RAM/VRAM usage low.
    pub fn image(&self, rel: &str) -> Option<Pixels> {
        self.image_sized(rel, 384.0, 1.5)
    }

    /// Loads a raster image relative to `core/ui/` scaled to at most `size_pt * scale` pixels.
    pub fn image_sized(&self, rel: &str, size_pt: f32, scale: f32) -> Option<Pixels> {
        if rel.is_empty() {
            return None;
        }
        let bucket = (size_pt * scale).round() as u32;
        let key = format!("{rel}@{bucket}");
        let mut map = self.images.borrow_mut();
        if let Some(entry) = map.get(&key) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let path = self.root.join(rel);
        let loaded = if path.exists() {
            let img = self.cache.file_scaled(&path, size_pt, scale);
            let _ = img.wait();
            Some(img)
        } else {
            None
        };
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(key, loaded);
        px
    }

    /// Loads an arbitrary image file from an absolute path (for custom layout thumbnails/backgrounds).
    pub fn image_abs(&self, abs_path: &str) -> Option<Pixels> {
        self.image_abs_sized(abs_path, 1200.0)
    }

    /// Loads an arbitrary image file from an absolute path downscaled to `max_pt` (at 1.5x).
    pub fn image_abs_sized(&self, abs_path: &str, max_pt: f32) -> Option<Pixels> {
        if abs_path.is_empty() {
            return None;
        }
        let bucket = max_pt.round() as u32;
        let key = format!("abs:{abs_path}@{bucket}");
        let mut map = self.images.borrow_mut();
        if let Some(entry) = map.get(&key) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let path = Path::new(abs_path);
        let loaded = if path.exists() {
            let img = self.cache.file_scaled(path, max_pt, 1.5);
            let _ = img.wait();
            Some(img)
        } else {
            None
        };
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(key, loaded);
        px
    }

    /// Decodes a `data:image/...;base64,...` URI (used by custom layout thumbnails) downscaled to `max_pt`.
    pub fn image_data_url(&self, cache_key: &str, data_url: &str, max_pt: f32) -> Option<Pixels> {
        if cache_key.is_empty() || data_url.is_empty() {
            return None;
        }
        let key = format!("data:{cache_key}");
        let mut map = self.images.borrow_mut();
        if let Some(entry) = map.get(&key) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let loaded = data_url.split_once(";base64,").and_then(|(_, b64)| {
            let bytes = decode_base64_inline(b64);
            if bytes.is_empty() {
                return None;
            }
            let img = self.cache.load_scaled(Arc::<[u8]>::from(bytes), max_pt, 1.5);
            let _ = img.wait();
            Some(img)
        });
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(key, loaded);
        px
    }

    /// Loads a monochrome SVG icon — first from the build-time compiled icon bundle
    /// (`assets/icons/*.svg` -> `generated::icons`, shared identically with the C++20
    /// Nano Q backend via `icons.generated.h`), falling back to `core/ui/images/icons/<name>.svg`
    /// for effect-catalog icons — rasterized in white so `.pixels_tint(color)` tints it cleanly.
    pub fn icon(&self, name: &str) -> Option<Pixels> {
        if name.is_empty() {
            return None;
        }
        let mut map = self.icons.borrow_mut();
        if let Some(entry) = map.get(name) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let raw_svg = if let Some(s) = crate::ui::generated::icons::icon_svg(name) {
            Some(s.to_string())
        } else {
            let p = self.root.join("images/icons").join(format!("{name}.svg"));
            std::fs::read_to_string(&p).ok()
        };
        let size_pt = if name.starts_with("ui-im-") { 36.0 } else { 28.0 };
        let loaded = raw_svg.map(|svg| {
            let white_svg = prepare_tintable_svg(&svg);
            let img = self.cache.svg(Arc::<[u8]>::from(white_svg.into_bytes()), size_pt, 2.0);
            let _ = img.wait();
            img
        });
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(name.to_string(), loaded);
        px
    }
}

/// Ensures an SVG with `currentColor` (or default black strokes/fills) renders as crisp white
/// so Rune's `.pixels_tint(color)` multiplies it cleanly to any ink color.
fn prepare_tintable_svg(svg: &str) -> String {
    let mut s = svg.replace("currentColor", "#ffffff");
    // Ensure xmlns is present for usvg
    if !s.contains("xmlns=") {
        s = s.replacen("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"", 1);
    }
    // Replace pure black strokes/fills in icon SVGs that don't use currentColor
    s = s
        .replace("stroke=\"#000\"", "stroke=\"#ffffff\"")
        .replace("stroke=\"#000000\"", "stroke=\"#ffffff\"")
        .replace("stroke=\"black\"", "stroke=\"#ffffff\"")
        .replace("fill=\"#000\"", "fill=\"#ffffff\"")
        .replace("fill=\"#000000\"", "fill=\"#ffffff\"")
        .replace("fill=\"black\"", "fill=\"#ffffff\"");
    // If an icon has neither fill nor stroke on <svg>, add fill="#ffffff" if no explicit stroke
    if !s.contains("stroke=") && !s.contains("fill=") {
        s = s.replacen("<svg ", "<svg fill=\"#ffffff\" ", 1);
    }
    s
}

fn decode_base64_inline(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity((s.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\r' | b'\n' | b'\t' => continue,
            _ => continue,
        };
        buf = (buf << 6) | (v as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}
