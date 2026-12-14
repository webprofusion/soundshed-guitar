//! `ssui-compiler` — Compile-time language-agnostic declarative XML/XAML UI compiler
//! for Soundshed Guitar, targeting BOTH Rust Rune and C++20 Nano Q (Cycfi Elements),
//! with single-source localized UI text resources (`<Strings lang="...">`) and compile-time
//! accessibility & theme-token validation.

pub mod ast;
pub mod emit_nanoq;
pub mod emit_rune;
pub mod expr;
pub mod ir;
pub mod parser;
pub mod validate;

use ir::{CompileStats, StringCatalog, TemplateModule, TokenCatalog};
use std::fs;
use std::path::{Path, PathBuf};
use validate::Diagnostic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Rune,
    NanoQ,
}

#[derive(Debug, Clone)]
pub struct CompiledFile {
    pub module_name: String,
    pub source_path: PathBuf,
    pub output_code: String,
}

#[derive(Debug, Clone)]
pub struct CompileReport {
    pub files: Vec<CompiledFile>,
    pub diagnostics: Vec<Diagnostic>,
    pub stats: CompileStats,
    pub catalog: StringCatalog,
    pub tokens: TokenCatalog,
}

impl CompileReport {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| d.is_error)
    }
}

pub fn compile_source(
    source_name: &str,
    src: &str,
    target: Target,
    stats: &mut CompileStats,
) -> Result<(TemplateModule, String, Vec<Diagnostic>), String> {
    let doc = parser::parse_xml(source_name, src).map_err(|e| e.to_string())?;
    let module = ir::lower_document(&doc, source_name).map_err(|e| e.to_string())?;
    let mut catalog = StringCatalog::new("en");
    for bundle in &module.strings {
        catalog.merge_bundle(bundle);
    }
    let mut tokens = TokenCatalog::default();
    tokens.merge(&module.tokens);
    stats.string_resources += catalog.all_ids().len();
    stats.locales = catalog.langs.len();
    stats.design_tokens += tokens.entries.len();
    let diags = validate::validate_module(&module, &catalog, &tokens, stats);
    let code = match target {
        Target::Rune => emit_rune::emit_rune_module(&module, &catalog),
        Target::NanoQ => emit_nanoq::emit_nanoq_module(&module, &catalog),
    };
    Ok((module, code, diags))
}

pub fn compile_directory(
    templates_dir: &Path,
    out_dir: &Path,
    target: Target,
) -> Result<CompileReport, String> {
    let mut entries = Vec::new();
    collect_ssui_files(templates_dir, &mut entries)?;
    entries.sort();

    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;

    // Pass 1: Parse & lower all files, and merge ALL <Strings> and <Tokens> into shared catalogs.
    let mut modules: Vec<(PathBuf, TemplateModule)> = Vec::new();
    let mut catalog = StringCatalog::new("en");
    let mut tokens = TokenCatalog::default();
    for path in entries {
        let src = fs::read_to_string(&path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        let display_name = path
            .strip_prefix(templates_dir)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();
        let doc = parser::parse_xml(&display_name, &src).map_err(|e| e.to_string())?;
        let module = ir::lower_document(&doc, &display_name).map_err(|e| e.to_string())?;
        for bundle in &module.strings {
            catalog.merge_bundle(bundle);
        }
        tokens.merge(&module.tokens);
        modules.push((path, module));
    }

    // Discover sibling `assets/icons/*.svg` resource files (single source of truth for Rust + C++)
    let mut icons = std::collections::BTreeMap::<String, String>::new();
    if let Some(parent) = templates_dir.parent() {
        let icons_dir = parent.join("assets").join("icons");
        if icons_dir.is_dir() {
            let mut svg_files = Vec::new();
            collect_svg_files(&icons_dir, &mut svg_files)?;
            svg_files.sort();
            for p in svg_files {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    let raw = fs::read_to_string(&p)
                        .map_err(|e| format!("failed to read {}: {e}", p.display()))?;
                    let trimmed = raw.trim().to_string();
                    if !trimmed.is_empty() {
                        icons.insert(stem.to_string(), trimmed);
                    }
                }
            }
        }
    }

    let mut report = CompileReport {
        files: Vec::new(),
        diagnostics: Vec::new(),
        stats: CompileStats {
            string_resources: catalog.all_ids().len(),
            locales: catalog.langs.len(),
            design_tokens: tokens.entries.len(),
            icon_resources: icons.len(),
            ..CompileStats::default()
        },
        catalog: catalog.clone(),
        tokens: tokens.clone(),
    };

    // Emit shared localized strings, stylesheet design tokens, and compiled SVG icons first
    match target {
        Target::Rune => {
            let s_code = emit_rune::emit_rune_strings(&catalog);
            fs::write(out_dir.join("strings.rs"), s_code)
                .map_err(|e| format!("failed to write strings.rs: {e}"))?;
            let t_code = emit_rune::emit_rune_tokens(&tokens);
            fs::write(out_dir.join("tokens.rs"), t_code)
                .map_err(|e| format!("failed to write tokens.rs: {e}"))?;
            let i_code = emit_rune::emit_rune_icons(&icons);
            fs::write(out_dir.join("icons.rs"), i_code)
                .map_err(|e| format!("failed to write icons.rs: {e}"))?;
        }
        Target::NanoQ => {
            let s_code = emit_nanoq::emit_nanoq_strings(&catalog);
            fs::write(out_dir.join("strings.generated.h"), s_code)
                .map_err(|e| format!("failed to write strings.generated.h: {e}"))?;
            let t_code = emit_nanoq::emit_nanoq_tokens(&tokens);
            fs::write(out_dir.join("tokens.generated.h"), t_code)
                .map_err(|e| format!("failed to write tokens.generated.h: {e}"))?;
            let i_code = emit_nanoq::emit_nanoq_icons(&icons);
            fs::write(out_dir.join("icons.generated.h"), i_code)
                .map_err(|e| format!("failed to write icons.generated.h: {e}"))?;
        }
    }

    // Pass 2: Validate all templates against the merged catalogs & emit target code
    let mut rust_mod_names = Vec::new();
    let all_modules: Vec<TemplateModule> = modules.iter().map(|(_, m)| m.clone()).collect();
    if target == Target::NanoQ {
        let fwd_code = emit_nanoq::emit_nanoq_forward_decls(&all_modules);
        fs::write(out_dir.join("forward_decls.generated.h"), fwd_code)
            .map_err(|e| format!("failed to write forward_decls.generated.h: {e}"))?;
    }
    for (path, module) in modules {
        let diags = validate::validate_module(&module, &catalog, &tokens, &mut report.stats);
        report.diagnostics.extend(diags);
        if module.templates.is_empty() {
            continue;
        }
        let code = match target {
            Target::Rune => emit_rune::emit_rune_module(&module, &catalog),
            Target::NanoQ => emit_nanoq::emit_nanoq_module(&module, &catalog),
        };
        let ext = match target {
            Target::Rune => "rs",
            Target::NanoQ => "generated.h",
        };
        let out_file = out_dir.join(format!("{}.{ext}", module.module_name));
        fs::write(&out_file, &code)
            .map_err(|e| format!("failed to write {}: {e}", out_file.display()))?;
        rust_mod_names.push(module.module_name.clone());
        report.files.push(CompiledFile {
            module_name: module.module_name,
            source_path: path,
            output_code: code,
        });
    }

    if target == Target::Rune {
        let mut mod_rs = String::from("// GENERATED BY ssui-compiler — module index.\npub mod icons;\npub mod strings;\npub mod tokens;\n");
        for m in &rust_mod_names {
            mod_rs.push_str(&format!("pub mod {m};\n"));
        }
        mod_rs.push_str(&format!(
            "\npub const SSUI_TEMPLATE_FILES: usize = {};\n",
            report.stats.template_files
        ));
        mod_rs.push_str(&format!(
            "pub const SSUI_TEMPLATES: usize = {};\n",
            report.stats.templates
        ));
        mod_rs.push_str(&format!(
            "pub const SSUI_DECLARATIVE_ELEMENTS: usize = {};\n",
            report.stats.declarative_elements
        ));
        mod_rs.push_str(&format!(
            "pub const SSUI_CUSTOM_ISLANDS: usize = {};\n",
            report.stats.custom_islands
        ));
        mod_rs.push_str(&format!(
            "pub const SSUI_A11Y_ANNOTATED_NODES: usize = {};\n",
            report.stats.a11y_annotated_nodes
        ));
        mod_rs.push_str(&format!(
            "pub const SSUI_STRING_RESOURCES: usize = {};\n",
            report.stats.string_resources
        ));
        mod_rs.push_str(&format!(
            "pub const SSUI_LOCALES: usize = {};\n",
            report.stats.locales
        ));
        mod_rs.push_str(&format!(
            "pub const SSUI_DESIGN_TOKENS: usize = {};\n",
            report.stats.design_tokens
        ));
        fs::write(out_dir.join("mod.rs"), mod_rs)
            .map_err(|e| format!("failed to write mod.rs: {e}"))?;
    } else {
        let mut all_h = String::from("// GENERATED BY ssui-compiler — C++20 Nano Q master header.\n#pragma once\n#include \"icons.generated.h\"\n#include \"strings.generated.h\"\n#include \"tokens.generated.h\"\n#include \"forward_decls.generated.h\"\n");
        for m in &rust_mod_names {
            all_h.push_str(&format!("#include \"{m}.generated.h\"\n"));
        }
        fs::write(out_dir.join("all_templates.generated.h"), all_h)
            .map_err(|e| format!("failed to write all_templates.generated.h: {e}"))?;
    }

    Ok(report)
}

fn collect_svg_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))?;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_svg_files(&p, out)?;
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".svg"))
        {
            out.push(p);
        }
    }
    Ok(())
}

fn collect_ssui_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))?;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_ssui_files(&p, out)?;
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".ssui.xml"))
        {
            out.push(p);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PURE_TEMPLATE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Templates module="sample_bar">
  <Strings lang="en">
    <String id="bar.prev">Previous Preset</String>
    <String id="bar.presetTitle">Preset: {name} ({count})</String>
    <String id="bar.compact">Compact</String>
  </Strings>
  <Strings lang="es">
    <String id="bar.prev">Preset Anterior</String>
    <String id="bar.presetTitle">Preset: {name} ({count})</String>
    <String id="bar.compact">Compacto</String>
  </Strings>
  <Template name="top_bar">
    <Row wFull="true" h="42" px="10" gap="6" alignY="center" role="toolbar" label="{t('bar.prev')}">
      <SkinnedButton
          key="bar/prev"
          look="{vm.preset.dirty ? 'Unsaved' : 'Soft'}"
          icon="ui-prev"
          size="28"
          label="{t('bar.prev')}"
          onClick="StepPreset(-1)" />
      <If test="{vm.isWide}">
        <Text size="13" weight="600" ink="textPrimary">{t('bar.presetTitle', name=vm.preset.name, count=len(vm.presets))}</Text>
      </If>
      <Else>
        <Badge fill="bgElevated" ink="accent">{t('bar.compact')}</Badge>
      </Else>
      <Custom island="global_eq_plot" />
    </Row>
  </Template>
</Templates>
"#;

    #[test]
    fn compiles_pure_language_agnostic_template_with_i18n_to_both_rune_and_nanoq() {
        let mut stats = CompileStats::default();
        let (module, rust_code, diags) =
            compile_source("sample.ssui.xml", PURE_TEMPLATE, Target::Rune, &mut stats).unwrap();
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_eq!(module.module_name, "sample_bar");
        assert_eq!(stats.string_resources, 3);
        assert_eq!(stats.locales, 2);
        assert!(rust_code.contains("pub fn top_bar(s: &AppState, vm: &UiViewModel, theme: &Theme) -> El"));
        assert!(rust_code.contains("super::strings::fmt_bar_presetTitle(&vm.locale, &(vm.preset.name), &(((vm.presets).len() as i64)))"));
        assert!(rust_code.contains("dispatch_action(s, \"StepPreset\""));
        assert!(rust_code.contains("render_island(s, vm, theme, \"global_eq_plot\", None)"));

        let mut cpp_stats = CompileStats::default();
        let (_, cpp_code, cpp_diags) =
            compile_source("sample.ssui.xml", PURE_TEMPLATE, Target::NanoQ, &mut cpp_stats).unwrap();
        assert!(cpp_diags.is_empty(), "unexpected cpp diagnostics: {cpp_diags:?}");
        assert!(cpp_code.contains("namespace nanoq::ui::generated::sample_bar"));
        assert!(cpp_code.contains("fmt_bar_presetTitle(vm.locale, vm.preset.name, static_cast<std::int64_t>((vm.presets).size()))"));
        assert!(cpp_code.contains("host.dispatch(\"StepPreset\""));
        assert!(cpp_code.contains("host.render_island(\"global_eq_plot\""));

        let mut cat = StringCatalog::new("en");
        for b in &module.strings {
            cat.merge_bundle(b);
        }
        let rust_strings = emit_rune::emit_rune_strings(&cat);
        let cpp_strings = emit_nanoq::emit_nanoq_strings(&cat);
        assert!(rust_strings.contains("\"Preset Anterior\""));
        assert!(cpp_strings.contains("\"Preset Anterior\""));
    }

    #[test]
    fn rejects_host_language_rust_closures_and_cpp_arrows() {
        let rust_leak = r#"
<Templates module="leak">
  <Template name="bad">
    <SkinnedButton key="b" text="Save" onClick="{|s| s.save()}" />
  </Template>
</Templates>"#;
        let mut stats = CompileStats::default();
        let err = compile_source("leak.ssui.xml", rust_leak, Target::Rune, &mut stats).unwrap_err();
        assert!(err.contains("closures"), "expected closure rejection, got: {err}");

        let cpp_leak = r#"
<Templates module="leak2">
  <Template name="bad">
    <Text>{vm->preset}</Text>
  </Template>
</Templates>"#;
        let err2 = compile_source("leak2.ssui.xml", cpp_leak, Target::Rune, &mut stats).unwrap_err();
        assert!(err2.contains("->"), "expected C++ arrow rejection, got: {err2}");
    }

    #[test]
    fn rejects_unknown_string_resource_or_missing_placeholder_param() {
        let bad = r#"
<Templates module="bad_i18n">
  <Strings lang="en">
    <String id="hello">Hello {who}!</String>
  </Strings>
  <Template name="t">
    <Col>
      <Text>{t('missing.key')}</Text>
      <Text>{t('hello', wrong=1)}</Text>
    </Col>
  </Template>
</Templates>"#;
        let mut stats = CompileStats::default();
        let (_, _, diags) = compile_source("bad_i18n.ssui.xml", bad, Target::Rune, &mut stats).unwrap();
        assert!(diags.iter().any(|d| d.message.contains("unknown UI string resource id")));
        assert!(diags.iter().any(|d| d.message.contains("missing required template parameter 'who'")));
        assert!(diags.iter().any(|d| d.message.contains("unknown template parameter 'wrong'")));
    }

    #[test]
    fn compiles_shared_stylesheet_design_tokens_and_rejects_unknown_tokens() {
        let tpl = r#"
<Templates module="tok_test">
  <Tokens>
    <Token name="font.md" value="12" />
    <Token name="weight.bold" value="700" />
    <Token name="btn.hMd" value="28" />
    <Token name="icon.sm" value="12" />
  </Tokens>
  <Strings lang="en">
    <String id="ok">OK</String>
  </Strings>
  <Template name="card">
    <Row gap="8">
      <Text size="$font.md" weight="$weight.bold">{t('ok')}</Text>
      <SkinnedButton key="b/ok" text="{t('ok')}" h="$btn.hMd" iconSize="$icon.sm" onClick="NoOp" />
    </Row>
  </Template>
</Templates>"#;
        let mut stats = CompileStats::default();
        let (m, rust, diags) = compile_source("tok.ssui.xml", tpl, Target::Rune, &mut stats).unwrap();
        assert!(diags.is_empty(), "unexpected diags: {diags:?}");
        assert_eq!(stats.design_tokens, 4);
        assert!(rust.contains("super::tokens::FONT_MD"));
        assert!(rust.contains("super::tokens::WEIGHT_BOLD"));
        assert!(rust.contains("super::tokens::BTN_H_MD"));

        let mut tcat = TokenCatalog::default();
        tcat.merge(&m.tokens);
        let rs_tok = emit_rune::emit_rune_tokens(&tcat);
        let cpp_tok = emit_nanoq::emit_nanoq_tokens(&tcat);
        assert!(rs_tok.contains("pub const WEIGHT_BOLD: f32 = 700.0_f32;"));
        assert!(cpp_tok.contains("inline constexpr float weight_bold = 700.0f;"));

        let mut cpp_stats = CompileStats::default();
        let (_, cpp, cpp_diags) = compile_source("tok.ssui.xml", tpl, Target::NanoQ, &mut cpp_stats).unwrap();
        assert!(cpp_diags.is_empty(), "unexpected cpp diags: {cpp_diags:?}");
        assert!(cpp.contains("nanoq::ui::generated::ssui_tokens::weight_bold"));

        let bad = r#"
<Templates module="bad_tok">
  <Template name="t">
    <Text weight="$weight.nonexistent">Hi</Text>
  </Template>
</Templates>"#;
        let mut bs = CompileStats::default();
        let (_, _, bdiags) = compile_source("bad_tok.ssui.xml", bad, Target::Rune, &mut bs).unwrap();
        assert!(bdiags.iter().any(|d| d.message.contains("unknown design token '$weight.nonexistent'")));
    }
}
