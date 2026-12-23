//! A tone's models, a page at a time (`fetchAllTone3000ModelPages` in tone3000Api.ts).

use super::*;

const PAGE_SIZE: usize = 100;
/// A guard against an answer that ignores the page asked for.
const MAX_PAGES: u32 = 50;

impl ProtocolClient {
    /// One page of a tone's models: of "all" of them, or of the "a2" ones.
    pub fn fetch_tone3000_model_page(&self, state: &ClientState, tone_id: &str, list: &str, page: u32) {
        let mut url = format!(
            "{}/models?tone_id={}&page={page}&page_size={PAGE_SIZE}",
            tone3000_api(&state.ext),
            url_encode(tone_id)
        );

        if list == "a2" {
            url.push_str("&architecture=2");
        }

        self.http_get(&format!("t3k-models:{tone_id}:{list}:{page}"), &url, "{}", false);
    }
}

/// Whether another page follows: by the count the answer gives, or where it gives none, by its
/// being a full page.
pub(super) fn has_more(body: &str, page: u32) -> bool {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    let models = ["data", "models", "results"]
        .iter()
        .find_map(|k| val.get(k)?.as_array());
    let count = models.or(val.as_array()).map_or(0, Vec::len);

    if count == 0 || page >= MAX_PAGES {
        return false;
    }

    let number = |keys: &[&str]| keys.iter().find_map(|k| val.get(k)?.as_u64());

    if let Some(pages) = number(&["total_pages", "totalPages", "pages"]) {
        u64::from(page) < pages
    } else if let Some(total) = number(&["total", "total_count", "count"]) {
        u64::from(page) * (PAGE_SIZE as u64) < total
    } else {
        count >= PAGE_SIZE
    }
}

/// Adds the models not there yet, and keeps them all in name order.
pub(super) fn merge(models: &mut Vec<Tone3000Model>, more: &[Tone3000Model]) {
    for m in more {
        if !models.iter().any(|have| have.id == m.id) {
            models.push(m.clone());
        }
    }

    models.sort_by(|a, b| {
        crate::name_order::compare_names(&a.name, &b.name).then_with(|| crate::name_order::compare_names(&a.id, &b.id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_go_on_to_the_last_one() {
        let full = vec![json!({}); PAGE_SIZE];
        assert!(has_more(&json!({ "data": full, "total_pages": 2 }).to_string(), 1));
        assert!(!has_more(&json!({ "data": [{}], "total_pages": 2 }).to_string(), 2));
        assert!(has_more(&json!({ "models": full, "total": 111 }).to_string(), 1));
        assert!(!has_more(&json!({ "models": full, "total": 100 }).to_string(), 1));
        assert!(has_more(&json!(full).to_string(), 1));
        assert!(!has_more(&json!([{}, {}]).to_string(), 1));
        assert!(!has_more(&json!({ "data": [], "total_pages": 9 }).to_string(), 1));
        assert!(!has_more(&json!(full).to_string(), MAX_PAGES));
        assert!(!has_more("busy", 1));
    }

    #[test]
    fn models_are_listed_once_and_by_name() {
        let model = |id: &str, name: &str| Tone3000Model {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        };
        let mut have = vec![model("1", "Gain 10")];
        merge(
            &mut have,
            &[model("2", "gain 2"), model("1", "Gain 10"), model("3", "Bass")],
        );
        let names: Vec<_> = have.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Bass", "gain 2", "Gain 10"]);
    }
}
