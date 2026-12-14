// Compilation & Runtime Proof: ALL templates, shared i18n strings (en + es),
// shared stylesheet design tokens, and standalone SVG icon resources compiled
// from `nano-ssui/templates/**/*.ssui.xml` + `nano-ssui/assets/icons/*.svg`
// into C++20 Nano Q headers!

#include "generated/all_templates.generated.h"
#include "uiclient/ThemeTokens.generated.h"
#include "uiclient/ThemeControls.generated.h"

#include <cassert>
#include <iostream>

int main() {
    using namespace nanoq::ui::ssui_rt;
    using namespace nanoq::ui::generated;

    // 0. Verify shared real ThemeTokens & ThemeControls from core/src/uiclient/
    static_assert(std::size(guitarfx::uiclient::theme::kThemes) == 8);
    static_assert(std::size(guitarfx::uiclient::theme::kControlSkins) == 8);

    // 1. Verify shared stylesheet design tokens exist as C++20 constexpr constants
    //    (usable identically in compiled templates AND custom C++ Nano Q components).
    static_assert(ssui_tokens::weight_bold == 700.0f);
    static_assert(ssui_tokens::font_md == 12.0f);
    static_assert(ssui_tokens::font_metro_bpm == 38.0f);
    static_assert(ssui_tokens::modal_w_global_eq == 900.0f);
    static_assert(ssui_tokens::btn_h_default == 28.0f);
    static_assert(ssui_tokens::icon_default == 14.0f);
    static_assert(ssui_tokens::space_panel_pad == 14.0f);

    // 2. Verify compiled SVG icon resources (compiled from assets/icons/*.svg)
    static_assert(ssui_icons::count == 72);
    assert(ssui_icons::icon_svg("ui-gear").starts_with("<svg "));
    assert(ssui_icons::icon_svg("ui-im-dualMono").starts_with("<svg "));
    assert(ssui_icons::icon_svg("logo-mark").starts_with("<svg "));
    assert(ssui_icons::icon_svg("does-not-exist").empty());

    // 3. Verify shared multi-language UI string resources & template interpolation
    //    (including core domain strings externalized from model_ext.rs)
    assert(ssui_strings::tr("en", "nav.play") == "Play");
    assert(ssui_strings::tr("es", "nav.play") == "Tocar");
    assert(ssui_strings::tr("es", "app.name") == "SOUNDSHED"); // fallback to English
    assert(ssui_strings::fmt_preset_chooser_title("en", 42) == "Presets (42)");
    assert(ssui_strings::fmt_preset_chooser_title("es", 42) == "Preajustes (42)");
    assert(ssui_strings::tr("en", "intonation.advice.saddle_sharp").find("lengthens") != std::string_view::npos);
    assert(ssui_strings::tr("es", "intonation.quality.excellent") == "Excelente");
    assert(ssui_strings::fmt_intonation_advice_saddle_right("en", 12, 1) == "Saddle is right: fret 12 is within 1\xC2\xA2.");
    assert(ssui_strings::tr("en", "audio.alert.allow_access") == "Allow Access");
    assert(ssui_strings::tr("es", "audio.alert.allow_access") == "Permitir Acceso");

    // 4. Instantiate the ENTIRE application UI (every page + every overlay + English & Spanish)
    NanoQHost host;
    NanoQTheme theme;
    UiViewModel vm;
    vm.themes.push_back(ThemeTileVm{"dark", "Dark", true});
    vm.chain.scenes.push_back(SceneTabVm{"s1", "Scene 1", true, false});
    vm.effect.params.push_back(ParamVm{"gain", "Gain", "5.0", "5.0", 0.5, 0.5, false, false, "", false});
    vm.setlist.pads.push_back(PadVm{0, "1", "Crunch Rig", "Rock", true, true});
    vm.metronome.beats.push_back(BeatCellVm{0, "1", "H", 22.0, true, true});
    vm.controlBar.globalEqBands.push_back(EqBandVm{0, "Low", true, "Shelf", "100 Hz", "+0.0 dB", "0.70", 0.5, 0.3, 0.3});
    vm.overlays.riffEdit = true;
    vm.hasAudition = true;
    vm.auditionNode = "NAM Amp";
    vm.auditionName = "JCM800 Crunch";

    // Enable every overlay so EVERY modal/popover/flyout template is instantiated & executed!
    vm.overlays.presetChooser = true;
    vm.overlays.newPresetMenu = true;
    vm.overlays.presetExtraMenu = true;
    vm.overlays.savePresetModal = true;
    vm.overlays.presetDetails = true;
    vm.overlays.inputModeFlyout = true;
    vm.overlays.otherInputHint = true;
    vm.overlays.inputLevellingFlyout = true;
    vm.overlays.inputLevellingModal = true;
    vm.overlays.gateSettingsFlyout = true;
    vm.overlays.outputStatusFlyout = true;
    vm.overlays.bpmPopover = true;
    vm.overlays.demoClipMenu = true;
    vm.overlays.themeFlyout = true;
    vm.overlays.controlsSheet = true;
    vm.overlays.optionsSheet = true;
    vm.overlays.globalEq = true;
    vm.overlays.tunerModal = true;
    vm.overlays.metronomeModal = true;
    vm.overlays.midiModal = true;
    vm.overlays.midiLearnMenu = true;
    vm.overlays.riffCapture = true;
    vm.overlays.effectPicker = true;
    vm.overlays.resourcePicker = true;
    vm.overlays.effectPresets = true;
    vm.overlays.contextMenu = true;
    vm.overlays.layoutPicker = true;
    vm.overlays.unsavedChanges = true;
    vm.overlays.updateModal = true;
    vm.overlays.tsAuthModal = true;
    vm.overlays.tsPublishModal = true;
    vm.overlays.practiceEqModal = true;
    vm.overlays.blendEditor = true;
    vm.overlays.compositeEditor = true;
    vm.overlays.layoutDesigner = true;
    vm.overlays.wasmDesigner = true;
    vm.overlays.commandPalette = true;
    vm.overlays.confirmModal = true;
    vm.overlays.scaleSetup = true;
    vm.overlays.dropdown = true;
    vm.footer.looperOpen = true;
    vm.hasToast = true;
    vm.hasAnyOverlay = true;
    vm.hasLearnHud = true;

    // Wide Play + All Overlays (English)
    auto root_en = shell::shell_root(host, vm, theme);
    assert(root_en != nullptr);
    assert(root_en->a11y_role == "application");
    assert(root_en->a11y_label == "SOUNDSHED");

    // Compact frame + Spanish locale + every page
    vm.isWide = false;
    vm.locale = "es";
    for (const char* page : {"chain", "effect", "tones", "jam", "setlist", "settings"}) {
        vm.activePage = page;
        auto tree = shell::shell_root(host, vm, theme);
        assert(tree != nullptr);
    }

    // Exercise every custom effect kind
    vm.activePage = "effect";
    for (const char* ck : {"ir_cab", "geq", "simple_cab", "noise_gate", "multiband", "analyzer", "spatial", "mixer"}) {
        vm.effect.customKind = ck;
        auto fx = effect_panel::effect_page(host, vm, theme);
        assert(fx != nullptr);
    }

    std::cout << "C++20 Nano Q SSUI proof PASSED: built " << host.element_count
              << " elements and " << host.island_count
              << " custom islands across all pages, overlays, and locales (en + es) using shared tokens!"
              << std::endl;
    return 0;
}
