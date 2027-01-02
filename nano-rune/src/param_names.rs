//! The parameter names this UI sends and reads, against the engine's own (`effect-params.json`, which
//! `EffectParamParityTests` holds to the engine). The engine keeps or logs a name it does not know and
//! says nothing, so a misspelt one is a control that does nothing.
//!
//! The names are read out of the source, so that a control added later is checked too.

use crate::model::{BOUNDARY_GAIN_PARAM, GLOBAL_PICKUP_NODE_ID, boundary_gain_param};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The calls that take a parameter's name, and which argument it is.
const NAME_ARGUMENTS: [(&str, usize); 7] = [
    ("set_node_param", 2),
    ("set_param", 2),
    (".param", 0),
    ("find_param", 0),
    ("pickup_params.get", 0),
    ("params.get", 0),
    ("pnum", 0),
];

fn engine_names() -> Value {
    serde_json::from_str(include_str!("../../core/protocol/effect-params.json")).expect("effect-params.json")
}

fn strings(list: &Value) -> BTreeSet<String> {
    let names = list.as_array().into_iter().flatten();
    names.filter_map(Value::as_str).map(str::to_string).collect()
}

/// Every source file, without its tests.
fn sources() -> Vec<(PathBuf, String)> {
    fn collect(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(dir).expect("src").flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();

            if path.is_dir() {
                collect(&path, out);
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") && name != "param_names.rs" {
                let text = std::fs::read_to_string(&path)
                    .expect("source file")
                    .replace("\r\n", "\n");
                let code = text.split("#[cfg(test)]\nmod tests {").next().unwrap_or_default();
                out.push((path, code.to_string()));
            }
        }
    }

    let mut out = Vec::new();
    collect(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
    out
}

/// The arguments of the call whose opening bracket `code` starts after.
fn arguments(code: &str) -> Vec<&str> {
    let (mut depth, mut start, mut in_string, mut escaped) = (0, 0, false, false);
    let mut out = Vec::new();

    for (i, c) in code.char_indices() {
        if in_string {
            in_string = escaped || c != '"';
            escaped = c == '\\' && !escaped;
            continue;
        }

        match c {
            '"' => in_string = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth > 0 => depth -= 1,
            ')' => {
                out.push(code[start..i].trim());
                break;
            }
            ',' if depth == 0 => {
                out.push(code[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }

    out
}

/// The text typed as the `index`th argument of each call of `name`, and the line it is on.
fn typed_arguments(code: &str, name: &str, index: usize) -> Vec<(usize, String)> {
    let call = format!("{name}(");
    code.match_indices(&call)
        .filter(|(at, _)| {
            // Not the end of a longer name: `xset_param(`.
            name.starts_with('.') || !code[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
        })
        .filter_map(|(at, _)| {
            let argument = arguments(&code[at + call.len()..]).get(index).copied()?;
            let typed = argument.trim_start_matches('&').strip_prefix('"')?.strip_suffix('"')?;
            (!typed.contains('"')).then(|| (code[..at].matches('\n').count() + 1, typed.to_string()))
        })
        .collect()
}

#[test]
fn every_global_chain_path_is_the_engine_s() {
    let paths = strings(&engine_names()["globalChain"]);
    let mut unknown = Vec::new();
    let mut seen = 0;

    for (file, code) in sources() {
        for (line, path) in typed_arguments(&code, "set_global_chain_param", 0) {
            seen += 1;

            if !paths.contains(&path) {
                unknown.push(format!("{}:{line}: {path}", file.display()));
            }
        }
    }

    assert!(seen > 20, "only {seen} paths found: the calls have changed their name");
    assert!(unknown.is_empty(), "the engine ignores these paths: {unknown:#?}");
}

#[test]
fn every_parameter_named_in_the_source_is_an_effect_s() {
    let names = engine_names();
    let effects = names["effects"].as_object().expect("effects");
    let mut known: BTreeSet<String> = effects.values().flat_map(|e| strings(&e["params"])).collect();
    known.extend(
        names["routing"]
            .as_object()
            .expect("routing")
            .values()
            .flat_map(strings),
    );
    let mut unknown = Vec::new();
    let mut seen = 0;

    for (file, code) in sources() {
        for (call, index) in NAME_ARGUMENTS {
            for (line, name) in typed_arguments(&code, call, index) {
                seen += 1;

                if !known.contains(&name) {
                    unknown.push(format!("{}:{line}: {name}", file.display()));
                }
            }
        }
    }

    assert!(seen > 30, "only {seen} names found: the calls have changed their name");
    assert!(unknown.is_empty(), "no effect has these parameters: {unknown:#?}");
}

#[test]
fn the_input_and_output_gain_is_the_engine_s() {
    for (end, params) in engine_names()["routing"].as_object().expect("routing") {
        assert_eq!(
            strings(params),
            BTreeSet::from([BOUNDARY_GAIN_PARAM.to_string()]),
            "{end}"
        );
    }

    assert_eq!(boundary_gain_param().key, BOUNDARY_GAIN_PARAM);
}

#[test]
fn every_pickup_match_parameter_has_a_global_path() {
    let names = engine_names();
    let paths = strings(&names["globalChain"]);
    let effect = &names["effects"][crate::model_ext::GUID_PICKUP_MATCH];

    for name in strings(&effect["params"]) {
        assert!(paths.contains(&format!("pickup.{name}")), "{name}");
    }

    let node = crate::model::GlobalChainConfig::default().pickup_node();
    assert_eq!(node.id, GLOBAL_PICKUP_NODE_ID);
}

#[test]
fn a_typed_name_is_read_out_of_a_call() {
    let code = "a.param(\"x\", f(1, \"y\"));\nset_param(s, &ids[0], \"z\", 1.0); reset_param(s, id, \"no\", 0.0); b.param(key, 0.0)";
    assert_eq!(typed_arguments(code, ".param", 0), [(1, "x".to_string())]);
    assert_eq!(typed_arguments(code, "set_param", 2), [(2, "z".to_string())]);
}
