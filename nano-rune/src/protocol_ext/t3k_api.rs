//! Where public TONE3000 requests go (`getTone3000ApiClientConfig` in tone3000Api.ts).

use super::*;

/// The Soundshed proxy, or the address set in its place in `tone3000.proxyApiBaseUrl`. What is
/// asked with the player's own sign-in goes to `TONE3000_OFFICIAL_API` instead.
pub fn tone3000_api(ext: &ExtendedState) -> String {
    base_url(&ext.setting_str(app_config::TONE3000_PROXY_API_BASE_URL, ""))
        .unwrap_or_else(|| app_config::LINK_SOUNDSHED_TONE3000_PROXY.to_string())
}

fn base_url(text: &str) -> Option<String> {
    let url = text.trim().split(['?', '#']).next()?.trim_end_matches('/');
    let (scheme, host) = url.split_once("://")?;
    let known = scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http");
    (known && !host.is_empty() && !host.starts_with('/') && !host.contains(char::is_whitespace))
        .then(|| url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_set_is_used_when_it_is_one() {
        let mut ext = ExtendedState::default();
        assert_eq!(tone3000_api(&ext), app_config::LINK_SOUNDSHED_TONE3000_PROXY);

        for (set, used) in [
            (" https://proxy.test/v1/ ", "https://proxy.test/v1"),
            ("http://localhost:8787", "http://localhost:8787"),
            ("proxy", app_config::LINK_SOUNDSHED_TONE3000_PROXY),
            ("", app_config::LINK_SOUNDSHED_TONE3000_PROXY),
        ] {
            ext.app_settings
                .insert(app_config::TONE3000_PROXY_API_BASE_URL.into(), json!(set));
            assert_eq!(tone3000_api(&ext), used);
        }
    }
}
