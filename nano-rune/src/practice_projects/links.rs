//! The web links a practice project keeps (`practiceTool.projects[].links`).

use super::*;

/// The WebView's MAX_PRACTICE_TOOL_PROJECT_LINKS.
pub const MAX_LINKS: usize = 30;
const MAX_LINK_URL: usize = 2048;
const MAX_LINK_TITLE: usize = 200;

/// One link of a project, as its row shows it.
#[derive(Debug, PartialEq)]
pub struct ProjectLink {
    pub id: String,
    /// The title, or the site's name when it has none.
    pub label: String,
    pub url: String,
}

/// Turns what was typed or pasted into a web address, or none when it cannot be one. A bare
/// "example.com/page" gets https:// in front; only http and https are opened.
pub fn normalize_link_url(typed: &str) -> Option<String> {
    let t = typed.trim();

    if t.is_empty() || t.len() > MAX_LINK_URL || t.chars().any(char::is_whitespace) {
        return None;
    }

    let scheme_end = t.find(':').filter(|i| {
        let scheme = &t[..*i];
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    });

    let (scheme, rest) = match scheme_end {
        Some(i) => (t[..i].to_ascii_lowercase(), t[i + 1..].trim_start_matches('/')),
        None => ("https".to_string(), t.trim_start_matches('/')),
    };

    if scheme != "https" && scheme != "http" {
        return None;
    }

    let url = format!("{scheme}://{rest}");
    let host = link_host(&url);
    let valid = host.contains('.')
        && !host.starts_with('.')
        && !host.contains(|c: char| c.is_control() || "<>\"^`{|}%\\".contains(c));
    valid.then_some(url)
}

/// The site of a web address, without user, port and "www.".
fn link_host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host)
}

/// Links stored on the currently selected practice project (`practiceTool.projects[].links`).
pub fn selected_project_links(s: &AppState) -> Vec<ProjectLink> {
    let Some(p) = find(s, &s.pt_project_sel) else {
        return Vec::new();
    };
    p.get("links")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let url = normalize_link_url(str_of(v, "url"))?;
            let title = str_of(v, "title").trim();
            Some(ProjectLink {
                id: str_of(v, "id").to_string(),
                label: if title.is_empty() { link_host(&url) } else { title }.to_string(),
                url,
            })
        })
        .collect()
}

impl AppState {
    /// The Links tab's Add: takes the two fields, and says what is wrong with an address it refuses.
    pub fn add_practice_project_link(&mut self) {
        let typed = self.jam_practice_link_url.text.trim().to_string();

        if typed.is_empty() {
            return;
        }

        let mut projects = stored(self);
        let selected = projects
            .iter_mut()
            .find(|p| is_project(p) && str_of(p, "id") == self.pt_project_sel);
        let Some(proj) = selected.and_then(|p| p.as_object_mut()) else {
            return;
        };
        let Some(url) = normalize_link_url(&typed) else {
            self.client.set_toast(format!(
                "{}: {}",
                tr("practice.notAWebAddress"),
                tr("practice.pasteALinkThatStarts")
            ));
            return;
        };

        if !proj.get("links").is_some_and(|v| v.is_array()) {
            proj.insert("links".into(), json!([]));
        }

        if let Some(links) = proj["links"].as_array_mut() {
            if links.len() >= MAX_LINKS {
                self.client.set_toast(format!(
                    "{}: {}",
                    tr("practice.tooManyLinks"),
                    tr_args("practice.aProjectCanKeepLinks", &[("value", &MAX_LINKS)])
                ));
                return;
            }

            let title: String = self
                .jam_practice_link_title
                .text
                .trim()
                .chars()
                .take(MAX_LINK_TITLE)
                .collect();
            links.push(json!({ "id": new_id("ptlink"), "title": title, "url": url }));
        }

        self.write_practice_projects(projects);
        self.jam_practice_link_title = crate::text_field::TextEdit::new("");
        self.jam_practice_link_url = crate::text_field::TextEdit::new("");
    }

    pub fn remove_practice_project_link(&mut self, link_id: &str) {
        let mut projects = stored(self);
        let selected = projects
            .iter_mut()
            .find(|p| is_project(p) && str_of(p, "id") == self.pt_project_sel);
        let Some(proj) = selected else {
            return;
        };

        if let Some(links) = proj.get_mut("links").and_then(|v| v.as_array_mut()) {
            links.retain(|v| str_of(v, "id") != link_id);

            if links.is_empty() {
                set(proj, "links", None);
            }

            self.write_practice_projects(projects);
        }
    }
}
