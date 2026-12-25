//! The standalone app's line under the control bar when its audio setup means silence, in the words
//! Settings > Audio uses. Without it the meter and the chain look as they do when nobody plays.
use super::*;
use crate::app_state::SettingsTab;
use crate::model::Page;
use crate::model_ext::audio_device_alert;

/// What is wrong with the setup. The last request's own error belongs to the Settings page it was made on.
fn problem(s: &AppState) -> Option<String> {
    let ext = &s.client.ext;

    if !ext.environment.audio_device_settings || !ext.audio_device.known || s.page == Page::Settings {
        return None;
    }

    audio_device_alert(&ext.audio_device, "").map(|(message, _)| message)
}

fn open_audio_settings(s: &mut AppState) {
    s.close_all_popovers();
    s.settings_tab = SettingsTab::AudioMidi;
    s.page = Page::Settings;
}

pub fn build_device_notice(s: &AppState, theme: &Theme) -> Option<El> {
    let message = problem(s)?;
    Some(
        row()
            .key("ctrl/device-notice")
            .role("button")
            .focusable(true)
            .w_full()
            .min_h(if s.is_wide() { 30.0 } else { 36.0 })
            .px(if s.is_wide() { 16.0 } else { 10.0 })
            .py(5.0)
            .gap(8.0)
            .center_y()
            .fill(set_alpha(theme.error(), 0.16))
            .hover_fill(set_alpha(theme.error(), 0.24))
            .cursor(Cursor::Pointer)
            .on_press(open_audio_settings)
            .child(icon_el(&s.assets, "ui-info", 14.0, theme.error()))
            .child(
                text(message)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text())
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            )
            .child(
                text(tr("audio.audioSettings"))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.text()),
            )
            .child(icon_el(&s.assets, "ui-chevron-right", 10.0, theme.text())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_ext::AudioChannelOption;

    #[test]
    fn play_says_why_nothing_is_heard_until_an_input_is_chosen() {
        let mut s = AppState::for_tests();
        let channel = || AudioChannelOption {
            name: "Input 1".into(),
            active: true,
        };
        s.client.ext.environment.audio_device_settings = true;
        assert_eq!(problem(&s), None, "nothing is known yet");

        let ad = &mut s.client.ext.audio_device;
        ad.known = true;
        ad.device_open = true;
        ad.output_device = "Interface".into();
        ad.output_channels = vec![channel()];
        assert_eq!(problem(&s).as_deref(), Some(tr("settings.noInputIsSelectedSo")));

        s.client.ext.environment.audio_device_settings = false;
        assert_eq!(problem(&s), None, "in a plugin the DAW owns the input");
        s.client.ext.environment.audio_device_settings = true;

        let ad = &mut s.client.ext.audio_device;
        ad.input_device = "Interface".into();
        ad.input_channels = vec![channel()];
        s.client.ext.audio_device_error = "That rate is not supported.".into();
        assert_eq!(problem(&s), None);
    }

    #[test]
    fn pressing_it_opens_the_audio_settings_where_it_is_not_repeated() {
        let mut s = AppState::for_tests();
        s.client.ext.environment.audio_device_settings = true;
        s.client.ext.audio_device.known = true;
        assert!(problem(&s).is_some());
        open_audio_settings(&mut s);
        assert_eq!((s.page, s.settings_tab), (Page::Settings, SettingsTab::AudioMidi));
        assert_eq!(problem(&s), None);
    }
}
