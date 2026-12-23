//! Tags a model or IR could have, worked out from what is known about it
//! (`resourceBrowser/tagSuggestions.ts`). Nothing is applied until one is picked.

use std::collections::HashMap;

use super::row::{LibRow, as_words, is_placeholder};

const VOICINGS: [(&str, &[&str]); 9] = [
    ("clean", &[" clean "]),
    ("crunch", &[" crunch "]),
    ("high gain", &[" high gain ", " hi gain ", " higain "]),
    ("lead", &[" lead "]),
    ("rhythm", &[" rhythm "]),
    ("boost", &[" boost ", " boosted "]),
    ("fuzz", &[" fuzz "]),
    ("acoustic", &[" acoustic "]),
    ("stereo", &[" stereo "]),
];

const LONGEST_GEAR: usize = 32;

#[derive(Clone, Debug, Default)]
pub struct Subject {
    pub name: String,
    pub gear: String,
    pub tone_type: String,
    /// The folder a file sits in, which often names the amp or the pack.
    pub folder: String,
    pub tags: Vec<String>,
}

impl Subject {
    pub fn of(row: &LibRow) -> Self {
        Self {
            name: row.name.clone(),
            gear: row.gear.clone(),
            tone_type: row.tone_type.clone(),
            folder: if row.origin_is_library {
                String::new()
            } else {
                row.file_path.rsplit(['/', '\\']).nth(1).unwrap_or("").to_string()
            },
            tags: row.tags.clone(),
        }
    }
}

fn key_of(tag: &str) -> String {
    tag.trim().to_lowercase()
}

/// A speaker layout in the words, as "4x12".
fn speaker_layout(words: &str) -> Option<String> {
    for cabs in ["1", "2", "4", "8"] {
        for inches in ["8", "10", "12", "15"] {
            for form in [
                format!(" {cabs}x{inches} "),
                format!(" {cabs} x {inches} "),
                format!(" {cabs}x {inches} "),
                format!(" {cabs} x{inches} "),
            ] {
                if words.contains(&form) {
                    return Some(format!("{cabs}x{inches}"));
                }
            }
        }
    }

    None
}

/// The likeliest tags first: those of its pack-mates, the user's own that its name spells out, its
/// tone type and gear, a speaker layout, then voicing words.
pub fn suggest_tags(subject: &Subject, known: &[String], siblings: &[Vec<String>], limit: usize) -> Vec<String> {
    let have: Vec<String> = subject.tags.iter().map(|t| key_of(t)).collect();
    let words = as_words(&format!(
        "{} {} {} {}",
        subject.name, subject.gear, subject.tone_type, subject.folder
    ));
    let mut spelling: HashMap<String, String> = HashMap::new();
    let mut scores: HashMap<String, usize> = HashMap::new();

    for tag in known {
        spelling.entry(key_of(tag)).or_insert_with(|| tag.trim().to_string());
    }

    let mut offer = |tag: &str, score: usize| {
        let key = key_of(tag);

        if key.is_empty() || have.contains(&key) {
            return;
        }

        spelling.entry(key.clone()).or_insert_with(|| tag.trim().to_string());
        let best = scores.entry(key).or_default();
        *best = score.max(*best);
    };

    for tag in siblings.iter().flatten() {
        let key = key_of(tag);
        let count = siblings
            .iter()
            .filter(|tags| tags.iter().any(|t| key_of(t) == key))
            .count();
        offer(tag, 1000 + count);
    }

    for tag in known {
        let spelled = as_words(tag);
        let length = spelled.chars().count();

        if length >= 4 && words.contains(&spelled) {
            offer(tag, 500 + length);
        }
    }

    if !is_placeholder(&subject.tone_type) {
        offer(&subject.tone_type, 300);
    }

    if subject.gear.chars().count() <= LONGEST_GEAR && !is_placeholder(&subject.gear) {
        offer(&subject.gear, 200);
    }

    if let Some(layout) = speaker_layout(&words) {
        offer(&layout, 100);
    }

    for (i, (tag, forms)) in VOICINGS.iter().enumerate() {
        if forms.iter().any(|f| words.contains(f)) {
            offer(tag, 50 - i);
        }
    }

    let mut found: Vec<(String, usize)> = scores.into_iter().collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    found
        .into_iter()
        .take(limit)
        .map(|(key, _)| spelling.get(&key).cloned().unwrap_or(key))
        .collect()
}

/// For several at once: what suits the most of them comes first.
pub fn suggest_for_many(subjects: &[Subject], known: &[String], limit: usize) -> Vec<String> {
    let mut found: Vec<(String, usize)> = Vec::new();

    for subject in subjects {
        for tag in suggest_tags(subject, known, &[], 12) {
            match found.iter_mut().find(|(t, _)| key_of(t) == key_of(&tag)) {
                Some(entry) => entry.1 += 1,
                None => found.push((tag, 1)),
            }
        }
    }

    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    found.truncate(limit);
    found.into_iter().map(|(tag, _)| tag).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn pack_mates_come_before_what_the_name_says() {
        let subject = Subject {
            name: "Plexi Crunch 4x12".into(),
            gear: "Plexi".into(),
            tags: strings(&["mine"]),
            ..Default::default()
        };
        let known = strings(&["Crunch", "Live"]);
        let mates = [strings(&["Live", "mine"]), strings(&["live"])];
        assert_eq!(
            suggest_tags(&subject, &known, &mates, 6),
            ["Live", "Crunch", "Plexi", "4x12"]
        );
    }

    #[test]
    fn a_word_is_only_found_whole() {
        let subject = Subject {
            name: "Cleaner Leadbelly 11x12".into(),
            ..Default::default()
        };
        assert!(suggest_tags(&subject, &strings(&["lea"]), &[], 6).is_empty());
    }

    #[test]
    fn what_suits_most_of_them_comes_first() {
        let subjects: Vec<Subject> = ["Fuzz clean", "Lead clean", "clean"]
            .map(|n| Subject {
                name: n.into(),
                ..Default::default()
            })
            .into();
        assert_eq!(suggest_for_many(&subjects, &[], 2)[0], "clean");
    }
}
