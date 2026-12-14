//! Framework- and language-agnostic declarative UI Intermediate Representation (IR).
//!
//! Contains ZERO host-language syntax: all dynamic expressions are parsed into `Expr` ASTs
//! and all event handlers are parsed into typed `ActionCall`s, allowing the exact same
//! `.ssui.xml` templates to compile cleanly to BOTH Rust Rune and C++20 Nano Q (Cycfi Elements).

use crate::ast::{Span, XmlDocument, XmlElement, XmlNode};
use crate::expr::{ActionCall, Expr, parse_action, parse_expr};
use std::collections::BTreeMap;

/// A single compiled `.ssui.xml` module containing reusable templates, stylesheet tokens, and localized UI text resources.
#[derive(Debug, Clone)]
pub struct TemplateModule {
    pub module_name: String,
    pub source_file: String,
    pub tokens: Vec<TokenEntry>,
    pub strings: Vec<StringBundle>,
    pub templates: Vec<TemplateDef>,
}

/// A shared stylesheet design token value (numeric dimension/weight/spacing/radius or string).
#[derive(Debug, Clone, PartialEq)]
pub enum TokenValue {
    Float(f64),
    Str(String),
}

#[derive(Debug, Clone)]
pub struct TokenEntry {
    pub name: String,
    pub value: TokenValue,
    pub span: Span,
}

/// Merged stylesheet token catalog across all `.ssui.xml` files (`name -> TokenEntry`).
#[derive(Debug, Clone, Default)]
pub struct TokenCatalog {
    pub entries: BTreeMap<String, TokenEntry>,
}

impl TokenCatalog {
    pub fn merge(&mut self, list: &[TokenEntry]) {
        for e in list {
            self.entries.insert(e.name.clone(), e.clone());
        }
    }

    pub fn get(&self, name: &str) -> Option<&TokenEntry> {
        self.entries.get(name)
    }
}

/// Declared UI text resources for one language (e.g. `<Strings lang="en">`).
#[derive(Debug, Clone)]
pub struct StringBundle {
    pub lang: String,
    pub entries: Vec<StringEntry>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StringEntry {
    pub id: String,
    pub template: String,
    /// Ordered placeholder names discovered inside `{name}` segments of `template`.
    pub params: Vec<String>,
    pub span: Span,
}

/// Merged string catalog across all `.ssui.xml` files in a project (`lang -> id -> StringEntry`).
#[derive(Debug, Clone, Default)]
pub struct StringCatalog {
    pub default_lang: String,
    pub langs: BTreeMap<String, BTreeMap<String, StringEntry>>,
}

impl StringCatalog {
    pub fn new(default_lang: impl Into<String>) -> Self {
        Self {
            default_lang: default_lang.into(),
            langs: BTreeMap::new(),
        }
    }

    pub fn merge_bundle(&mut self, bundle: &StringBundle) {
        let lang_map = self.langs.entry(bundle.lang.clone()).or_default();
        for entry in &bundle.entries {
            lang_map.insert(entry.id.clone(), entry.clone());
        }
    }

    pub fn lookup_default(&self, id: &str) -> Option<&StringEntry> {
        self.langs
            .get(&self.default_lang)
            .and_then(|m| m.get(id))
            .or_else(|| self.langs.values().find_map(|m| m.get(id)))
    }

    pub fn all_ids(&self) -> Vec<String> {
        let mut set = std::collections::BTreeSet::new();
        for m in self.langs.values() {
            for k in m.keys() {
                set.insert(k.clone());
            }
        }
        set.into_iter().collect()
    }
}

pub fn extract_string_placeholders(template: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = template.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                i += 2;
                continue;
            }
            i += 1;
            let start = i;
            while i < chars.len() && chars[i] != '}' {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect::<String>().trim().to_string();
            if !name.is_empty() && !out.contains(&name) {
                out.push(name);
            }
        }
        i += 1;
    }
    out
}

/// Language-neutral scalar prop type for reusable `<Template>` components.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropType {
    Str,
    Bool,
    Int,
    Float,
}

#[derive(Debug, Clone)]
pub struct TemplateProp {
    pub name: String,
    pub ty: PropType,
}

/// One `<Template name="..." props="...">` definition.
#[derive(Debug, Clone)]
pub struct TemplateDef {
    pub name: String,
    pub props: Vec<TemplateProp>,
    pub body: Vec<IrNode>,
    pub span: Span,
}

/// Either a compile-time literal, a single parsed `Expr`, or an interpolated string.
#[derive(Debug, Clone, PartialEq)]
pub enum ValueExpr {
    Literal(String),
    Expr(Expr),
    Interpolated(Vec<TextPart>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextPart {
    Literal(String),
    Expr(Expr),
}

impl ValueExpr {
    pub fn parse(raw: &str, span: &Span) -> Result<Self, LowerError> {
        let trimmed = raw.trim();
        if let Some(tok_name) = trimmed.strip_prefix('$') {
            if !tok_name.is_empty()
                && tok_name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
            {
                return Ok(ValueExpr::Expr(Expr::Token(tok_name.to_string())));
            }
        }
        if trimmed.starts_with('{') && trimmed.ends_with('}') && is_single_braced(trimmed) {
            let inner = trimmed[1..trimmed.len() - 1].trim();
            let expr = parse_expr(inner, span).map_err(|e| LowerError {
                span: e.span,
                message: e.message,
            })?;
            return Ok(ValueExpr::Expr(expr));
        }
        if raw.contains('{') && raw.contains('}') {
            let parts = parse_interpolated(raw, span)?;
            if parts.iter().any(|p| matches!(p, TextPart::Expr(_))) {
                return Ok(ValueExpr::Interpolated(parts));
            }
        }
        Ok(ValueExpr::Literal(raw.to_string()))
    }

    pub fn is_dynamic(&self) -> bool {
        !matches!(self, ValueExpr::Literal(_))
    }

    pub fn as_literal(&self) -> Option<&str> {
        match self {
            ValueExpr::Literal(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

fn is_single_braced(s: &str) -> bool {
    let mut depth = 0i32;
    let mut in_quote: Option<char> = None;
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if let Some(q) = in_quote {
            if c == q {
                in_quote = None;
            }
            continue;
        }
        if c == '\'' || c == '"' {
            in_quote = Some(c);
            continue;
        }
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 && i + 1 < chars.len() {
                return false;
            }
        }
    }
    depth == 0
}

fn parse_interpolated(raw: &str, span: &Span) -> Result<Vec<TextPart>, LowerError> {
    let mut parts = Vec::new();
    let mut lit = String::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                lit.push('{');
                i += 2;
                continue;
            }
            if !lit.is_empty() {
                parts.push(TextPart::Literal(std::mem::take(&mut lit)));
            }
            i += 1;
            let mut depth = 1i32;
            let mut expr_str = String::new();
            let mut in_quote: Option<char> = None;
            while i < chars.len() && depth > 0 {
                let c = chars[i];
                if let Some(q) = in_quote {
                    expr_str.push(c);
                    if c == q {
                        in_quote = None;
                    }
                    i += 1;
                    continue;
                }
                if c == '\'' || c == '"' {
                    in_quote = Some(c);
                    expr_str.push(c);
                    i += 1;
                    continue;
                }
                if c == '{' {
                    depth += 1;
                    expr_str.push(c);
                } else if c == '}' {
                    depth -= 1;
                    if depth > 0 {
                        expr_str.push(c);
                    }
                } else {
                    expr_str.push(c);
                }
                i += 1;
            }
            let expr = parse_expr(expr_str.trim(), span).map_err(|e| LowerError {
                span: e.span,
                message: e.message,
            })?;
            parts.push(TextPart::Expr(expr));
        } else if chars[i] == '}' && i + 1 < chars.len() && chars[i + 1] == '}' {
            lit.push('}');
            i += 2;
        } else {
            lit.push(chars[i]);
            i += 1;
        }
    }
    if !lit.is_empty() {
        parts.push(TextPart::Literal(lit));
    }
    Ok(parts)
}

/// Core language-agnostic UI IR node.
#[derive(Debug, Clone)]
pub enum IrNode {
    Element(IrElement),
    Text(ValueExpr, Span),
    If {
        branches: Vec<(Expr, Vec<IrNode>, Span)>,
        else_branch: Vec<IrNode>,
        span: Span,
    },
    For {
        item: String,
        index: Option<String>,
        iterable: Expr,
        body: Vec<IrNode>,
        empty: Vec<IrNode>,
        span: Span,
    },
    Match {
        value: Expr,
        arms: Vec<(MatchPat, Vec<IrNode>, Span)>,
        span: Span,
    },
    /// Explicit custom-rendering island (e.g. `chain_dag`, `fretboard`, `global_eq_plot`).
    Custom {
        island: String,
        arg: Option<ValueExpr>,
        span: Span,
    },
    /// Include / invoke another compiled template (local or cross-module).
    Include {
        template: String,
        props: Vec<(String, ValueExpr)>,
        span: Span,
    },
    Fragment {
        children: Vec<IrNode>,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchPat {
    Str(String),
    Int(i64),
    Default,
}

#[derive(Debug, Clone)]
pub struct IrElement {
    pub kind: ElementKind,
    pub tag: String,
    pub props: BTreeMap<String, ValueExpr>,
    pub actions: BTreeMap<String, ActionCall>,
    pub children: Vec<IrNode>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    // Layout containers
    Row,
    Col,
    Box,
    Stack,
    Scroll,
    Grid,
    Spacer,
    Divider,
    Dressed,
    Card,
    Overlay,
    Modal,
    Popover,
    // Typography & icons
    Text,
    Icon,
    IconRect,
    Badge,
    // Design-system interactive controls
    SkinnedButton,
    Button,
    TabButton,
    Toggle,
    MiniToggle,
    Slider,
    Knob,
    LevelMeter,
    TextInput,
    Dropdown,
    Segmented,
    SettingCard,
    SettingRow,
    Chip,
}

impl ElementKind {
    pub fn from_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "Row" => Self::Row,
            "Col" => Self::Col,
            "Box" => Self::Box,
            "Stack" => Self::Stack,
            "Scroll" => Self::Scroll,
            "Grid" => Self::Grid,
            "Spacer" => Self::Spacer,
            "Divider" => Self::Divider,
            "Dressed" => Self::Dressed,
            "Card" => Self::Card,
            "Overlay" => Self::Overlay,
            "Modal" => Self::Modal,
            "Popover" => Self::Popover,
            "Text" => Self::Text,
            "Icon" => Self::Icon,
            "IconRect" => Self::IconRect,
            "Badge" => Self::Badge,
            "SkinnedButton" => Self::SkinnedButton,
            "Button" => Self::Button,
            "TabButton" => Self::TabButton,
            "Toggle" => Self::Toggle,
            "MiniToggle" => Self::MiniToggle,
            "Slider" => Self::Slider,
            "Knob" => Self::Knob,
            "LevelMeter" => Self::LevelMeter,
            "TextInput" => Self::TextInput,
            "Dropdown" => Self::Dropdown,
            "Segmented" => Self::Segmented,
            "SettingCard" => Self::SettingCard,
            "SettingRow" => Self::SettingRow,
            "Chip" => Self::Chip,
            _ => return None,
        })
    }
}

pub const ACTION_ATTRS: &[&str] = &[
    "onClick",
    "onRightClick",
    "onDoubleClick",
    "onToggle",
    "onChange",
    "onPick",
    "onSelect",
    "onClose",
    "onDismiss",
    "onSubmit",
    "onDrag",
    "onTyped",
];

#[derive(Debug, Clone, Default)]
pub struct CompileStats {
    pub template_files: usize,
    pub templates: usize,
    pub declarative_elements: usize,
    pub custom_islands: usize,
    pub a11y_annotated_nodes: usize,
    pub interactive_controls: usize,
    pub action_bindings: usize,
    pub string_resources: usize,
    pub locales: usize,
    pub design_tokens: usize,
    pub icon_resources: usize,
}

#[derive(Debug, Clone)]
pub struct LowerError {
    pub span: Span,
    pub message: String,
}

impl std::fmt::Display for LowerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: lower error: {}", self.span, self.message)
    }
}

impl std::error::Error for LowerError {}

pub fn lower_document(doc: &XmlDocument, source_file: &str) -> Result<TemplateModule, LowerError> {
    let root = &doc.root;
    if root.tag != "Templates" && root.tag != "Module" {
        return Err(LowerError {
            span: root.span.clone(),
            message: format!("expected root element <Templates> or <Module>, found <{}>", root.tag),
        });
    }
    let module_name = root
        .attr("module")
        .or_else(|| root.attr("name"))
        .map(str::to_string)
        .unwrap_or_else(|| {
            std::path::Path::new(source_file)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("template")
                .trim_end_matches(".ssui")
                .to_string()
        });

    let mut tokens = Vec::new();
    let mut strings = Vec::new();
    let mut templates = Vec::new();
    for child in &root.children {
        let XmlNode::Element(el) = child else {
            continue;
        };
        match el.tag.as_str() {
            "Tokens" | "Style" => tokens.extend(lower_tokens(el)?),
            "Strings" => strings.push(lower_strings(el)?),
            "Template" => templates.push(lower_template(el)?),
            "Use" => {
                return Err(LowerError {
                    span: el.span.clone(),
                    message: "<Use> host imports are forbidden in language-agnostic templates; keep templates pure so Rust and C++ share them".into(),
                });
            }
            other => {
                return Err(LowerError {
                    span: el.span.clone(),
                    message: format!("unexpected top-level tag <{other}> inside <Templates>/<Module> (expected <Tokens>, <Strings>, or <Template>)"),
                });
            }
        }
    }

    Ok(TemplateModule {
        module_name,
        source_file: source_file.to_string(),
        tokens,
        strings,
        templates,
    })
}

fn lower_tokens(el: &XmlElement) -> Result<Vec<TokenEntry>, LowerError> {
    let mut entries = Vec::new();
    for child in &el.children {
        let XmlNode::Element(item) = child else {
            continue;
        };
        if item.tag != "Token" && item.tag != "Var" {
            return Err(LowerError {
                span: item.span.clone(),
                message: format!("expected <Token name=\"...\" value=\"...\"/> inside <Tokens>, found <{}>", item.tag),
            });
        }
        let name = item
            .attr("name")
            .ok_or_else(|| LowerError {
                span: item.span.clone(),
                message: "<Token> requires a 'name' attribute".into(),
            })?
            .trim()
            .to_string();
        let raw_val = item
            .attr("value")
            .ok_or_else(|| LowerError {
                span: item.span.clone(),
                message: format!("<Token name=\"{name}\"> requires a 'value' attribute"),
            })?
            .trim();
        let value = if let Ok(f) = raw_val.parse::<f64>() {
            TokenValue::Float(f)
        } else {
            TokenValue::Str(raw_val.to_string())
        };
        entries.push(TokenEntry {
            name,
            value,
            span: item.span.clone(),
        });
    }
    Ok(entries)
}

fn lower_strings(el: &XmlElement) -> Result<StringBundle, LowerError> {
    let lang = el.attr("lang").unwrap_or("en").trim().to_string();
    let mut entries = Vec::new();
    for child in &el.children {
        let XmlNode::Element(item) = child else {
            continue;
        };
        if item.tag != "String" {
            return Err(LowerError {
                span: item.span.clone(),
                message: format!("expected <String id=\"...\"> inside <Strings>, found <{}>", item.tag),
            });
        }
        let id = item
            .attr("id")
            .ok_or_else(|| LowerError {
                span: item.span.clone(),
                message: "<String> requires an 'id' attribute".into(),
            })?
            .trim()
            .to_string();
        let mut text = String::new();
        for c in &item.children {
            if let XmlNode::Text { content, .. } = c {
                text.push_str(content);
            }
        }
        let template = normalize_text_whitespace(&text);
        let params = extract_string_placeholders(&template);
        entries.push(StringEntry {
            id,
            template,
            params,
            span: item.span.clone(),
        });
    }
    Ok(StringBundle {
        lang,
        entries,
        span: el.span.clone(),
    })
}

fn lower_template(el: &XmlElement) -> Result<TemplateDef, LowerError> {
    let name = el
        .attr("name")
        .ok_or_else(|| LowerError {
            span: el.span.clone(),
            message: "<Template> requires a 'name' attribute".into(),
        })?
        .to_string();

    let mut props = Vec::new();
    if let Some(raw_props) = el.attr("props") {
        for part in raw_props.split(',') {
            let t = part.trim();
            if t.is_empty() {
                continue;
            }
            let (pname, pty) = t.split_once(':').ok_or_else(|| LowerError {
                span: el.span.clone(),
                message: format!("invalid prop '{t}' on <Template name=\"{name}\"> (expected 'name: string|bool|int|float')"),
            })?;
            let ty = match pty.trim() {
                "string" | "str" => PropType::Str,
                "bool" => PropType::Bool,
                "int" => PropType::Int,
                "float" | "number" => PropType::Float,
                other => {
                    return Err(LowerError {
                        span: el.span.clone(),
                        message: format!("unknown prop type '{other}' (expected string, bool, int, or float)"),
                    });
                }
            };
            props.push(TemplateProp {
                name: pname.trim().to_string(),
                ty,
            });
        }
    }

    let body = lower_nodes(&el.children)?;
    Ok(TemplateDef {
        name,
        props,
        body,
        span: el.span.clone(),
    })
}

fn parse_braced_expr(raw: &str, span: &Span) -> Result<Expr, LowerError> {
    let t = raw.trim();
    let inner = if t.starts_with('{') && t.ends_with('}') && is_single_braced(t) {
        t[1..t.len() - 1].trim()
    } else {
        t
    };
    parse_expr(inner, span).map_err(|e| LowerError {
        span: e.span,
        message: e.message,
    })
}

fn lower_nodes(nodes: &[XmlNode]) -> Result<Vec<IrNode>, LowerError> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < nodes.len() {
        match &nodes[i] {
            XmlNode::Text { content, span } => {
                let normalized = normalize_text_whitespace(content);
                if !normalized.is_empty() {
                    out.push(IrNode::Text(ValueExpr::parse(&normalized, span)?, span.clone()));
                }
                i += 1;
            }
            XmlNode::Element(el) => match el.tag.as_str() {
                "If" => {
                    let test = el
                        .attr("test")
                        .or_else(|| el.attr("cond"))
                        .ok_or_else(|| LowerError {
                            span: el.span.clone(),
                            message: "<If> requires 'test' or 'cond'".into(),
                        })?;
                    let cond = parse_braced_expr(test, &el.span)?;
                    let mut then_nodes = Vec::new();
                    let mut branches = Vec::new();
                    let mut else_branch = Vec::new();
                    for ch in &el.children {
                        if let XmlNode::Element(sub) = ch {
                            if sub.tag == "ElseIf" {
                                let t2 = sub
                                    .attr("test")
                                    .or_else(|| sub.attr("cond"))
                                    .ok_or_else(|| LowerError {
                                        span: sub.span.clone(),
                                        message: "<ElseIf> requires 'test' or 'cond'".into(),
                                    })?;
                                let c2 = parse_braced_expr(t2, &sub.span)?;
                                branches.push((c2, lower_nodes(&sub.children)?, sub.span.clone()));
                                continue;
                            }
                            if sub.tag == "Else" {
                                else_branch = lower_nodes(&sub.children)?;
                                continue;
                            }
                        }
                        then_nodes.push(ch.clone());
                    }
                    let mut all_branches = vec![(cond, lower_nodes(&then_nodes)?, el.span.clone())];
                    all_branches.extend(branches);
                    let mut branches = all_branches;
                    i += 1;
                    while i < nodes.len() {
                        if let XmlNode::Element(next) = &nodes[i] {
                            if next.tag == "ElseIf" {
                                let t2 = next
                                    .attr("test")
                                    .or_else(|| next.attr("cond"))
                                    .ok_or_else(|| LowerError {
                                        span: next.span.clone(),
                                        message: "<ElseIf> requires 'test' or 'cond'".into(),
                                    })?;
                                let c2 = parse_braced_expr(t2, &next.span)?;
                                branches.push((c2, lower_nodes(&next.children)?, next.span.clone()));
                                i += 1;
                                continue;
                            }
                            if next.tag == "Else" {
                                else_branch = lower_nodes(&next.children)?;
                                i += 1;
                                break;
                            }
                        }
                        break;
                    }
                    out.push(IrNode::If {
                        branches,
                        else_branch,
                        span: el.span.clone(),
                    });
                }
                "ElseIf" | "Else" => {
                    return Err(LowerError {
                        span: el.span.clone(),
                        message: format!("<{}> without preceding <If>", el.tag),
                    });
                }
                "For" => {
                    let item = el
                        .attr("each")
                        .or_else(|| el.attr("item"))
                        .ok_or_else(|| LowerError {
                            span: el.span.clone(),
                            message: "<For> requires 'each' or 'item'".into(),
                        })?
                        .to_string();
                    let index = el.attr("index").map(str::to_string);
                    let iterable_raw = el.attr("in").ok_or_else(|| LowerError {
                        span: el.span.clone(),
                        message: "<For> requires 'in'".into(),
                    })?;
                    let iterable = parse_braced_expr(iterable_raw, &el.span)?;
                    let mut body_raw = Vec::new();
                    let mut empty = Vec::new();
                    for ch in &el.children {
                        if let XmlNode::Element(sub) = ch {
                            if sub.tag == "Empty" {
                                empty = lower_nodes(&sub.children)?;
                                continue;
                            }
                        }
                        body_raw.push(ch.clone());
                    }
                    let body = lower_nodes(&body_raw)?;
                    i += 1;
                    if i < nodes.len() {
                        if let XmlNode::Element(next) = &nodes[i] {
                            if next.tag == "Empty" {
                                empty = lower_nodes(&next.children)?;
                                i += 1;
                            }
                        }
                    }
                    out.push(IrNode::For {
                        item,
                        index,
                        iterable,
                        body,
                        empty,
                        span: el.span.clone(),
                    });
                }
                "Empty" => {
                    return Err(LowerError {
                        span: el.span.clone(),
                        message: "<Empty> without preceding <For>".into(),
                    });
                }
                "Match" => {
                    let val_raw = el.attr("value").ok_or_else(|| LowerError {
                        span: el.span.clone(),
                        message: "<Match> requires 'value'".into(),
                    })?;
                    let value = parse_braced_expr(val_raw, &el.span)?;
                    let mut arms = Vec::new();
                    for ch in &el.children {
                        if let XmlNode::Element(arm) = ch {
                            match arm.tag.as_str() {
                                "Case" => {
                                    let pat_raw = arm.attr("value").or_else(|| arm.attr("pat")).ok_or_else(|| {
                                        LowerError {
                                            span: arm.span.clone(),
                                            message: "<Case> requires 'value'".into(),
                                        }
                                    })?;
                                    let pat = if let Ok(n) = pat_raw.parse::<i64>() {
                                        MatchPat::Int(n)
                                    } else {
                                        MatchPat::Str(pat_raw.trim_matches('\'').to_string())
                                    };
                                    arms.push((pat, lower_nodes(&arm.children)?, arm.span.clone()));
                                }
                                "Default" => {
                                    arms.push((MatchPat::Default, lower_nodes(&arm.children)?, arm.span.clone()));
                                }
                                other => {
                                    return Err(LowerError {
                                        span: arm.span.clone(),
                                        message: format!("unexpected <{other}> inside <Match>"),
                                    });
                                }
                            }
                        }
                    }
                    out.push(IrNode::Match {
                        value,
                        arms,
                        span: el.span.clone(),
                    });
                    i += 1;
                }
                "Custom" => {
                    let island = el
                        .attr("island")
                        .or_else(|| el.attr("name"))
                        .ok_or_else(|| LowerError {
                            span: el.span.clone(),
                            message: "<Custom> requires 'island' attribute".into(),
                        })?
                        .to_string();
                    let arg = match el.attr("arg") {
                        Some(raw) => Some(ValueExpr::parse(raw, &el.span)?),
                        None => None,
                    };
                    out.push(IrNode::Custom {
                        island,
                        arg,
                        span: el.span.clone(),
                    });
                    i += 1;
                }
                "Include" => {
                    let template = el
                        .attr("template")
                        .ok_or_else(|| LowerError {
                            span: el.span.clone(),
                            message: "<Include> requires 'template' attribute".into(),
                        })?
                        .to_string();
                    let mut props = Vec::new();
                    for a in &el.attrs {
                        if a.name != "template" {
                            props.push((a.name.clone(), ValueExpr::parse(&a.value, &a.span)?));
                        }
                    }
                    out.push(IrNode::Include {
                        template,
                        props,
                        span: el.span.clone(),
                    });
                    i += 1;
                }
                "Fragment" => {
                    out.push(IrNode::Fragment {
                        children: lower_nodes(&el.children)?,
                        span: el.span.clone(),
                    });
                    i += 1;
                }
                tag => {
                    let kind = ElementKind::from_tag(tag).ok_or_else(|| LowerError {
                        span: el.span.clone(),
                        message: format!("unknown UI element <{tag}>"),
                    })?;
                    let mut props = BTreeMap::new();
                    let mut actions = BTreeMap::new();
                    for a in &el.attrs {
                        if ACTION_ATTRS.contains(&a.name.as_str()) {
                            let call = parse_action(&a.value, &a.span).map_err(|e| LowerError {
                                span: e.span,
                                message: e.message,
                            })?;
                            actions.insert(a.name.clone(), call);
                        } else {
                            props.insert(a.name.clone(), ValueExpr::parse(&a.value, &a.span)?);
                        }
                    }
                    let children = lower_nodes(&el.children)?;
                    out.push(IrNode::Element(IrElement {
                        kind,
                        tag: tag.to_string(),
                        props,
                        actions,
                        children,
                        span: el.span.clone(),
                    }));
                    i += 1;
                }
            },
        }
    }
    Ok(out)
}

fn normalize_text_whitespace(s: &str) -> String {
    let mut out = String::new();
    let mut prev_ws = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_ws && !out.is_empty() {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}
