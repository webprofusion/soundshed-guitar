//! Compile-time semantic validator and accessibility linter for `.ssui.xml` templates.

use crate::ast::Span;
use crate::expr::Expr;
use crate::ir::{
    CompileStats, ElementKind, IrElement, IrNode, StringCatalog, TemplateModule, TextPart,
    TokenCatalog, ValueExpr,
};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
    pub is_error: bool,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let level = if self.is_error { "error" } else { "warning" };
        write!(f, "{}: {level}: {}", self.span, self.message)
    }
}

pub const VALID_COLOR_TOKENS: &[&str] = &[
    "bg",
    "bgPrimary",
    "bgSecondary",
    "bgTertiary",
    "bgSurface",
    "bgElevated",
    "bgPanel",
    "bgCard",
    "bgInput",
    "bgHeader",
    "bgFooter",
    "text",
    "textPrimary",
    "textSecondary",
    "textTertiary",
    "textMuted",
    "textOnDark",
    "onAccent",
    "accent",
    "accentHover",
    "accentDark",
    "accentTint",
    "success",
    "info",
    "error",
    "warning",
    "border",
    "borderLight",
    "borderMedium",
    "borderStrong",
    "controlBg",
    "controlKnobBg",
    "controlBorder",
    "controlIndicator",
    "toggleBg",
    "modalBg",
    "modalBgRaised",
    "modalBorder",
    "modalBorderMedium",
    "modalText",
    "modalTextSecondary",
    "modalTextMuted",
    "windowBorder",
    "buttonBg",
    "buttonBorder",
    "effectShellTitleInk",
    "effectShellValueInk",
    "presetFavorite",
    "presetUnsavedInk",
    "presetUnsavedBorder",
    "overlayLight",
    "transparent",
];

pub const VALID_BACKDROPS: &[&str] = &[
    "header",
    "controlBar",
    "chain",
    "main",
    "stage",
    "footer",
    "shell",
    "modal",
    "modalHeader",
    "cheekLeft",
    "cheekRight",
    "keyPlain",
    "keyOn",
    "keyPrimary",
    "keyTool",
    "keyNav",
    "nodePlain",
    "nodeSelected",
    "presetDisplay",
    "tempo",
];

pub const VALID_LOOKS: &[&str] = &[
    "Plain", "Tool", "Soft", "Edged", "Accent", "Primary", "Active", "Unsaved",
];

pub const VALID_ARIA_ROLES: &[&str] = &[
    "alert",
    "alertdialog",
    "application",
    "article",
    "banner",
    "button",
    "cell",
    "checkbox",
    "columnheader",
    "combobox",
    "complementary",
    "contentinfo",
    "dialog",
    "document",
    "feed",
    "figure",
    "form",
    "grid",
    "gridcell",
    "group",
    "heading",
    "img",
    "link",
    "list",
    "listbox",
    "listitem",
    "log",
    "main",
    "marquee",
    "math",
    "menu",
    "menubar",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "meter",
    "navigation",
    "none",
    "note",
    "option",
    "presentation",
    "progressbar",
    "radio",
    "radiogroup",
    "region",
    "row",
    "rowgroup",
    "rowheader",
    "scrollbar",
    "search",
    "searchbox",
    "separator",
    "slider",
    "spinbutton",
    "status",
    "switch",
    "tab",
    "table",
    "tablist",
    "tabpanel",
    "term",
    "textbox",
    "timer",
    "toolbar",
    "tooltip",
    "tree",
    "treegrid",
    "treeitem",
];

pub fn is_valid_color_literal(s: &str) -> bool {
    if VALID_COLOR_TOKENS.contains(&s) {
        return true;
    }
    if let Some(hex) = s.strip_prefix('#') {
        return (hex.len() == 6 || hex.len() == 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    false
}

pub fn validate_module(
    module: &TemplateModule,
    catalog: &StringCatalog,
    tokens: &TokenCatalog,
    stats: &mut CompileStats,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    stats.template_files += 1;

    let mut seen_names = HashSet::new();
    for tpl in &module.templates {
        stats.templates += 1;
        if !seen_names.insert(tpl.name.as_str()) {
            diags.push(Diagnostic {
                span: tpl.span.clone(),
                message: format!("duplicate template name '{}'", tpl.name),
                is_error: true,
            });
        }
        let mut static_keys = HashSet::new();
        for node in &tpl.body {
            validate_node(node, false, catalog, tokens, &mut static_keys, stats, &mut diags);
        }
    }

    diags
}

fn validate_value_expr(
    v: &ValueExpr,
    span: &Span,
    catalog: &StringCatalog,
    tokens: &TokenCatalog,
    diags: &mut Vec<Diagnostic>,
) {
    match v {
        ValueExpr::Literal(_) => {}
        ValueExpr::Expr(e) => validate_expr(e, span, catalog, tokens, diags),
        ValueExpr::Interpolated(parts) => {
            for p in parts {
                if let TextPart::Expr(e) = p {
                    validate_expr(e, span, catalog, tokens, diags);
                }
            }
        }
    }
}

fn validate_expr(
    expr: &Expr,
    span: &Span,
    catalog: &StringCatalog,
    tokens: &TokenCatalog,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        Expr::Token(name) => {
            if tokens.get(name).is_none() {
                diags.push(Diagnostic {
                    span: span.clone(),
                    message: format!(
                        "style: unknown design token '${name}' (declare <Token name=\"{name}\" value=\"...\"/> in <Tokens>)"
                    ),
                    is_error: true,
                });
            }
        }
        Expr::Unary { expr, .. } => validate_expr(expr, span, catalog, tokens, diags),
        Expr::Binary { left, right, .. } => {
            validate_expr(left, span, catalog, tokens, diags);
            validate_expr(right, span, catalog, tokens, diags);
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            validate_expr(cond, span, catalog, tokens, diags);
            validate_expr(then_expr, span, catalog, tokens, diags);
            validate_expr(else_expr, span, catalog, tokens, diags);
        }
        Expr::Call {
            func,
            args,
            named_args,
        } => {
            for a in args {
                validate_expr(a, span, catalog, tokens, diags);
            }
            for (_, v) in named_args {
                validate_expr(v, span, catalog, tokens, diags);
            }
            if func == "t" {
                match args.first() {
                    Some(Expr::Str(key)) => {
                        if let Some(entry) = catalog.lookup_default(key) {
                            for req in &entry.params {
                                if !named_args.iter().any(|(k, _)| k == req) {
                                    diags.push(Diagnostic {
                                        span: span.clone(),
                                        message: format!(
                                            "i18n: t('{key}') is missing required template parameter '{req}'"
                                        ),
                                        is_error: true,
                                    });
                                }
                            }
                            for (k, _) in named_args {
                                if !entry.params.iter().any(|p| p == k) {
                                    diags.push(Diagnostic {
                                        span: span.clone(),
                                        message: format!(
                                            "i18n: t('{key}') passed unknown template parameter '{k}' (expected {:?})",
                                            entry.params
                                        ),
                                        is_error: true,
                                    });
                                }
                            }
                        } else {
                            diags.push(Diagnostic {
                                span: span.clone(),
                                message: format!(
                                    "i18n: unknown UI string resource id '{key}' (declare it in <Strings lang=\"en\">)"
                                ),
                                is_error: true,
                            });
                        }
                    }
                    _ => {
                        diags.push(Diagnostic {
                            span: span.clone(),
                            message: "i18n: t(...) first argument must be a string resource id literal".into(),
                            is_error: true,
                        });
                    }
                }
            }
        }
        Expr::Bool(_) | Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Path(_) => {}
    }
}

fn validate_node(
    node: &IrNode,
    inside_setting_row: bool,
    catalog: &StringCatalog,
    tokens: &TokenCatalog,
    static_keys: &mut HashSet<String>,
    stats: &mut CompileStats,
    diags: &mut Vec<Diagnostic>,
) {
    match node {
        IrNode::Element(el) => {
            stats.declarative_elements += 1;
            stats.action_bindings += el.actions.len();
            for v in el.props.values() {
                validate_value_expr(v, &el.span, catalog, tokens, diags);
            }
            for act in el.actions.values() {
                for a in &act.args {
                    validate_expr(a, &el.span, catalog, tokens, diags);
                }
            }
            validate_element(el, inside_setting_row, static_keys, stats, diags);
            let child_in_row = inside_setting_row || el.kind == ElementKind::SettingRow;
            for ch in &el.children {
                validate_node(ch, child_in_row, catalog, tokens, static_keys, stats, diags);
            }
        }
        IrNode::Text(v, span) => {
            validate_value_expr(v, span, catalog, tokens, diags);
        }
        IrNode::Custom { arg, span, .. } => {
            stats.custom_islands += 1;
            if let Some(a) = arg {
                validate_value_expr(a, span, catalog, tokens, diags);
            }
        }
        IrNode::Include { props, span, .. } => {
            for (_, v) in props {
                validate_value_expr(v, span, catalog, tokens, diags);
            }
        }
        IrNode::If {
            branches,
            else_branch,
            ..
        } => {
            for (cond, body, bspan) in branches {
                validate_expr(cond, bspan, catalog, tokens, diags);
                let mut branch_keys = static_keys.clone();
                for ch in body {
                    validate_node(ch, inside_setting_row, catalog, tokens, &mut branch_keys, stats, diags);
                }
            }
            let mut else_keys = static_keys.clone();
            for ch in else_branch {
                validate_node(ch, inside_setting_row, catalog, tokens, &mut else_keys, stats, diags);
            }
        }
        IrNode::For { iterable, body, empty, span, .. } => {
            validate_expr(iterable, span, catalog, tokens, diags);
            let mut k1 = HashSet::new();
            for ch in body {
                validate_node(ch, inside_setting_row, catalog, tokens, &mut k1, stats, diags);
            }
            let mut k2 = static_keys.clone();
            for ch in empty {
                validate_node(ch, inside_setting_row, catalog, tokens, &mut k2, stats, diags);
            }
        }
        IrNode::Match { value, arms, span } => {
            validate_expr(value, span, catalog, tokens, diags);
            for (_, body, _) in arms {
                let mut k = static_keys.clone();
                for ch in body {
                    validate_node(ch, inside_setting_row, catalog, tokens, &mut k, stats, diags);
                }
            }
        }
        IrNode::Fragment { children, .. } => {
            for ch in children {
                validate_node(ch, inside_setting_row, catalog, tokens, static_keys, stats, diags);
            }
        }
    }
}

fn validate_element(
    el: &IrElement,
    inside_setting_row: bool,
    static_keys: &mut HashSet<String>,
    stats: &mut CompileStats,
    diags: &mut Vec<Diagnostic>,
) {
    // 1. Validate color token literals
    for prop in ["fill", "ink", "borderColor", "hoverFill", "pressFill", "fallback"] {
        if let Some(ValueExpr::Literal(val)) = el.props.get(prop) {
            if !is_valid_color_literal(val) {
                diags.push(Diagnostic {
                    span: el.span.clone(),
                    message: format!(
                        "unknown theme color token '{val}' in {prop}=\"{val}\" on <{}>",
                        el.tag
                    ),
                    is_error: true,
                });
            }
        }
    }

    // 2. Validate backdrop literal
    if let Some(ValueExpr::Literal(bd)) = el.props.get("backdrop") {
        if !VALID_BACKDROPS.contains(&bd.as_str()) {
            diags.push(Diagnostic {
                span: el.span.clone(),
                message: format!("unknown backdrop '{bd}' on <{}>", el.tag),
                is_error: true,
            });
        }
    }

    // 3. Validate SkinnedButton look literal
    if el.kind == ElementKind::SkinnedButton {
        if let Some(ValueExpr::Literal(look)) = el.props.get("look") {
            if !VALID_LOOKS.contains(&look.as_str()) {
                diags.push(Diagnostic {
                    span: el.span.clone(),
                    message: format!("unknown ButtonLook '{look}' on <SkinnedButton>"),
                    is_error: true,
                });
            }
        }
    }

    // 4. Validate WAI-ARIA role literal
    if let Some(ValueExpr::Literal(role)) = el.props.get("role") {
        if !VALID_ARIA_ROLES.contains(&role.as_str()) {
            diags.push(Diagnostic {
                span: el.span.clone(),
                message: format!(
                    "invalid WAI-ARIA role '{role}' on <{}> (must be canonical lowercase ARIA role)",
                    el.tag
                ),
                is_error: true,
            });
        }
    }

    // 5. Duplicate static key check within same template branch
    if let Some(ValueExpr::Literal(key)) = el.props.get("key") {
        if !static_keys.insert(key.clone()) {
            diags.push(Diagnostic {
                span: el.span.clone(),
                message: format!("duplicate static key '{key}' within the same template branch"),
                is_error: false,
            });
        }
    }

    // 6. Accessibility tracking & compile-time a11y lints
    let has_a11y = el.props.contains_key("role")
        || el.props.contains_key("label")
        || el.props.contains_key("a11yLabel")
        || el.props.contains_key("help")
        || el.props.contains_key("description")
        || el.props.contains_key("liveRegion")
        || matches!(
            el.kind,
            ElementKind::SkinnedButton
                | ElementKind::Button
                | ElementKind::TabButton
                | ElementKind::Toggle
                | ElementKind::MiniToggle
                | ElementKind::Slider
                | ElementKind::Knob
                | ElementKind::TextInput
                | ElementKind::Dropdown
                | ElementKind::Segmented
                | ElementKind::Modal
                | ElementKind::Chip
        );
    if has_a11y {
        stats.a11y_annotated_nodes += 1;
    }

    let is_interactive = matches!(
        el.kind,
        ElementKind::SkinnedButton
            | ElementKind::Button
            | ElementKind::TabButton
            | ElementKind::Toggle
            | ElementKind::MiniToggle
            | ElementKind::Slider
            | ElementKind::Knob
            | ElementKind::TextInput
            | ElementKind::Dropdown
            | ElementKind::Segmented
            | ElementKind::Chip
    ) || el.actions.contains_key("onClick");

    if is_interactive {
        stats.interactive_controls += 1;
    }

    let has_accessible_name = el.props.contains_key("label")
        || el.props.contains_key("a11yLabel")
        || el.props.contains_key("help")
        || el.props.contains_key("text")
        || el.props.contains_key("labelText")
        || el.props.contains_key("title")
        || el.props.contains_key("labelledBy")
        || has_text_child(el);

    match el.kind {
        ElementKind::SkinnedButton => {
            if !has_accessible_name {
                diags.push(Diagnostic {
                    span: el.span.clone(),
                    message: "a11y: icon-only <SkinnedButton> requires 'label' or 'help' for screen readers".into(),
                    is_error: true,
                });
            }
        }
        ElementKind::Modal => {
            if !el.props.contains_key("title") && !el.props.contains_key("label") {
                diags.push(Diagnostic {
                    span: el.span.clone(),
                    message: "a11y: <Modal> requires 'title' or 'label' for dialog accessibility".into(),
                    is_error: true,
                });
            }
        }
        ElementKind::Toggle | ElementKind::MiniToggle | ElementKind::Slider | ElementKind::Knob => {
            if !inside_setting_row
                && !el.props.contains_key("label")
                && !el.props.contains_key("a11yLabel")
                && !el.props.contains_key("help")
                && !el.props.contains_key("labelledBy")
            {
                diags.push(Diagnostic {
                    span: el.span.clone(),
                    message: format!(
                        "a11y: <{}> requires 'label' or 'help' (or placement inside <SettingRow>)",
                        el.tag
                    ),
                    is_error: true,
                });
            }
        }
        ElementKind::TextInput | ElementKind::Dropdown => {
            if !inside_setting_row
                && !el.props.contains_key("label")
                && !el.props.contains_key("a11yLabel")
                && !el.props.contains_key("placeholder")
                && !el.props.contains_key("labelledBy")
            {
                diags.push(Diagnostic {
                    span: el.span.clone(),
                    message: format!(
                        "a11y: <{}> requires 'label' or 'placeholder' for screen readers",
                        el.tag
                    ),
                    is_error: true,
                });
            }
        }
        _ => {}
    }
}

fn has_text_child(el: &IrElement) -> bool {
    el.children.iter().any(|c| match c {
        IrNode::Text(_, _) => true,
        IrNode::Element(e) if e.kind == ElementKind::Text => true,
        IrNode::Element(e) => has_text_child(e),
        _ => false,
    })
}
