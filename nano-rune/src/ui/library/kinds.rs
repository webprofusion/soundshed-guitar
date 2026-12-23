//! The kinds a list can be narrowed to: a type and its categories, with how many of each.

use super::model::{ModelsFilter, same_category, same_text};
use super::row::kind_name;
use crate::i18n::tr;
use crate::name_order::compare_names;

#[derive(Clone, Debug, PartialEq)]
pub struct KindOption {
    pub kind: String,
    pub category: String,
    pub label: String,
    pub count: usize,
    pub indent: bool,
}

#[derive(Default)]
struct CategoryCount {
    label: String,
    spelling: Vec<(String, usize)>,
    nam: usize,
    ir: usize,
}

/// "All kinds", the models and their categories, the IRs and theirs; for one type, "All
/// categories" and its own. `counts` is (type, category, count).
pub fn kind_options(counts: &[(String, String, usize)], only: Option<&str>) -> Vec<KindOption> {
    let (mut nam, mut ir) = (0, 0);
    let mut categories: Vec<CategoryCount> = Vec::new();

    for (rtype, category, count) in counts.iter().filter(|c| c.2 > 0) {
        let is_ir = rtype.eq_ignore_ascii_case("ir");
        *(if is_ir { &mut ir } else { &mut nam }) += count;
        let category = category.trim();

        if category.is_empty() {
            continue;
        }

        let label = kind_name(category);
        let at = categories
            .iter()
            .position(|c| same_text(&c.label, &label))
            .unwrap_or_else(|| {
                categories.push(CategoryCount {
                    label,
                    ..Default::default()
                });
                categories.len() - 1
            });
        let entry = &mut categories[at];
        *(if is_ir { &mut entry.ir } else { &mut entry.nam }) += count;

        match entry.spelling.iter_mut().find(|s| s.0 == category) {
            Some(s) => s.1 += count,
            None => entry.spelling.push((category.to_string(), *count)),
        }
    }

    let known = [
        tr("common.amps"),
        tr("common.pedals"),
        tr("common.preamps"),
        tr("library.fullRigs"),
        tr("library.cabs"),
        tr("library.reverbs"),
    ];
    let rank = |label: &str| known.iter().position(|k| *k == label).unwrap_or(known.len());
    categories.sort_by(|a, b| {
        rank(&a.label)
            .cmp(&rank(&b.label))
            .then_with(|| compare_names(&a.label, &b.label))
    });
    // A category belongs to the type most of its entries have, spelled as most of them spell it.
    let of_type = |kind: &str, indent: bool| -> Vec<KindOption> {
        categories
            .iter()
            .filter(|c| (kind == "ir") == (c.ir > c.nam))
            .map(|c| KindOption {
                kind: kind.to_string(),
                category: c
                    .spelling
                    .iter()
                    .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
                    .map(|s| s.0.clone())
                    .unwrap_or_default(),
                label: c.label.clone(),
                count: c.nam + c.ir,
                indent,
            })
            .collect()
    };
    let whole = |kind: &str, label: &str, count: usize| KindOption {
        kind: kind.to_string(),
        category: "all".into(),
        label: label.to_string(),
        count,
        indent: false,
    };

    if let Some(kind) = only {
        let mut out = vec![whole(
            kind,
            tr("library.allCategories"),
            if kind == "ir" { ir } else { nam },
        )];
        out.extend(of_type(kind, false));
        return out;
    }

    let mut out = vec![whole("all", tr("common.allKinds"), nam + ir)];
    out.push(whole("nam", tr("common.models"), nam));
    out.extend(of_type("nam", true));
    out.push(whole("ir", tr("common.irs"), ir));
    out.extend(of_type("ir", true));
    out
}

/// Whether `option` is the one `filter` has picked.
pub fn kind_is_picked(option: &KindOption, filter: &ModelsFilter) -> bool {
    if option.category == "all" {
        filter.category == "all" && filter.kind == option.kind
    } else {
        filter.category != "all" && same_category(&filter.category, &option.category)
    }
}

pub fn kind_label_for(filter: &ModelsFilter, only: bool) -> String {
    if filter.category != "all" {
        return kind_name(&filter.category);
    }

    if only {
        return tr("library.allCategories").to_string();
    }

    match filter.kind.as_str() {
        "nam" => tr("common.models"),
        "ir" => tr("common.irs"),
        _ => tr("common.allKinds"),
    }

    .to_string()
}
