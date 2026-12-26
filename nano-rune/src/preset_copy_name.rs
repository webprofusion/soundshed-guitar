//! The name Save As starts with. The same rule as `SuggestPresetCopyName`
//! (core/src/uiclient/PresetBrowse); logic-cases.json holds them together.

use std::collections::HashSet;

/// The name itself while no other preset has it, else the next free number: "Crunch", "Crunch 2".
pub fn suggest_copy_name<'a>(name: &str, taken: impl IntoIterator<Item = &'a str>) -> String {
    let names: HashSet<String> = taken.into_iter().map(|n| n.trim().to_lowercase()).collect();
    let mut base = name.trim();

    if base.is_empty() || !names.contains(&base.to_lowercase()) {
        return base.to_string();
    }

    // "Crunch 2" beside a "Crunch" is that one's copy, so the next is "Crunch 3". On its own the
    // number is part of the name ("JCM 800").
    if let Some((stem, number)) = base.rsplit_once(' ')
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
        && names.contains(&stem.trim().to_lowercase())
    {
        base = stem.trim();
    }

    let mut number = 2;

    loop {
        let candidate = format!("{base} {number}");

        if !names.contains(&candidate.to_lowercase()) {
            return candidate;
        }

        number += 1;
    }
}
