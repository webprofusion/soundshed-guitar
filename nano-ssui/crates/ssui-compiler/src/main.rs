//! CLI entry point for compiling `.ssui.xml` templates to Rust Rune or C++ Nano Q.

use ssui_compiler::{Target, compile_directory};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut target = Target::Rune;
    let mut input = PathBuf::from("templates");
    let mut output = PathBuf::from("out");
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--target" if i + 1 < args.len() => {
                target = match args[i + 1].as_str() {
                    "rune" | "rust" => Target::Rune,
                    "nanoq" | "cpp" | "elements" => Target::NanoQ,
                    other => {
                        eprintln!("unknown target '{other}' (expected 'rune' or 'nanoq')");
                        std::process::exit(2);
                    }
                };
                i += 2;
            }
            "--input" if i + 1 < args.len() => {
                input = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--output" if i + 1 < args.len() => {
                output = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            other => {
                eprintln!("unexpected argument '{other}'");
                std::process::exit(2);
            }
        }
    }

    match compile_directory(&input, &output, target) {
        Ok(report) => {
            for d in &report.diagnostics {
                eprintln!("{d}");
            }
            println!(
                "ssui-compile ({:?}): {} files, {} templates, {} declarative elements, {} custom islands, {} a11y nodes, {} string resources ({} locales), {} design tokens, {} compiled SVG icons",
                target,
                report.stats.template_files,
                report.stats.templates,
                report.stats.declarative_elements,
                report.stats.custom_islands,
                report.stats.a11y_annotated_nodes,
                report.stats.string_resources,
                report.stats.locales,
                report.stats.design_tokens,
                report.stats.icon_resources,
            );
            if report.has_errors() {
                std::process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}
