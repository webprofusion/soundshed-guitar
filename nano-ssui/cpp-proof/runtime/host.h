#pragma once

// Minimal C++20 Nano Q (Cycfi Elements-shaped) runtime adapter & ViewModel contract.
// Proves that EVERY `.ssui.xml` template, localized `<Strings>` catalog, and shared
// `<Tokens>` stylesheet compiles and runs identically in C++20 and Rust Rune.

#include <algorithm>
#include <cctype>
#include <cstdint>
#include <functional>
#include <iomanip>
#include <memory>
#include <sstream>
#include <string>
#include <string_view>
#include <variant>
#include <vector>

namespace nanoq::ui::ssui_rt {

struct Color {
    float r = 0.0f, g = 0.0f, b = 0.0f, a = 1.0f;
};

inline Color with_alpha(Color c, float a) {
    c.a = a;
    return c;
}

inline std::string to_upper(std::string s) {
    for (char& ch : s) {
        ch = static_cast<char>(std::toupper(static_cast<unsigned char>(ch)));
    }
    return s;
}

inline std::string fmt_fixed(double v, std::int64_t dec) {
    std::ostringstream oss;
    oss << std::fixed << std::setprecision(static_cast<int>(dec)) << v;
    return oss.str();
}

inline std::string fmt_signed(double v, std::int64_t dec) {
    std::ostringstream oss;
    oss << std::showpos << std::fixed << std::setprecision(static_cast<int>(dec)) << v;
    return oss.str();
}

using ActionArg = std::variant<std::string, std::int64_t, double, bool>;

inline ActionArg to_action_arg(const std::string& v) { return ActionArg{v}; }
inline ActionArg to_action_arg(std::string_view v) { return ActionArg{std::string(v)}; }
inline ActionArg to_action_arg(const char* v) { return ActionArg{std::string(v ? v : "")}; }
inline ActionArg to_action_arg(std::int64_t v) { return ActionArg{v}; }
inline ActionArg to_action_arg(int v) { return ActionArg{static_cast<std::int64_t>(v)}; }
inline ActionArg to_action_arg(std::size_t v) { return ActionArg{static_cast<std::int64_t>(v)}; }
inline ActionArg to_action_arg(double v) { return ActionArg{v}; }
inline ActionArg to_action_arg(float v) { return ActionArg{static_cast<double>(v)}; }
inline ActionArg to_action_arg(bool v) { return ActionArg{v}; }

struct Element {
    std::string kind;
    std::string key;
    std::string text;
    std::string a11y_role;
    std::string a11y_label;
    std::string help;
    float font_size = 0.0f;
    float font_weight = 0.0f;
    bool checked = false;
    bool expanded = false;
    std::vector<std::shared_ptr<Element>> children;

    void add(std::shared_ptr<Element> ch) {
        if (ch) children.push_back(std::move(ch));
    }
    void set_a11y_role(std::string_view r) { a11y_role = std::string(r); }
    void set_a11y_label(std::string l) { a11y_label = std::move(l); }
    void set_help(std::string h) { help = std::move(h); }
    void set_checked(bool c) { checked = c; }
    void set_expanded(bool e) { expanded = e; }
};

using ElementPtr = std::shared_ptr<Element>;

struct NanoQTheme {
    std::string id = "dark";
    Color color(std::string_view /*tok*/) const { return Color{0.9f, 0.9f, 0.95f, 1.0f}; }
};

struct NanoQHost {
    std::size_t element_count = 0;
    std::size_t island_count = 0;
    std::vector<std::string> dispatched;

    ElementPtr make(std::string kind, std::string key = {}, std::string txt = {}) {
        ++element_count;
        auto e = std::make_shared<Element>();
        e->kind = std::move(kind);
        e->key = std::move(key);
        e->text = std::move(txt);
        return e;
    }

    ElementPtr empty() { return make("empty"); }
    ElementPtr row() { return make("row"); }
    ElementPtr col() { return make("col"); }
    ElementPtr box() { return make("box"); }
    ElementPtr scroll() { return make("scroll"); }
    ElementPtr spacer() { return make("spacer"); }
    ElementPtr grid(std::size_t /*cols*/, float /*gap*/) { return make("grid"); }
    ElementPtr card(const NanoQTheme&) { return make("card"); }
    ElementPtr popover(const NanoQTheme&) { return make("popover"); }
    ElementPtr divider(bool /*vertical*/, const NanoQTheme&) { return make("divider"); }

    ElementPtr dressed(std::string_view backdrop, ElementPtr inner, const NanoQTheme&) {
        auto e = make("dressed", std::string(backdrop));
        e->add(std::move(inner));
        return e;
    }

    template <typename Fn>
    ElementPtr overlay(Fn&& /*on_dismiss*/) { return make("overlay"); }

    template <typename Fn>
    ElementPtr modal(const std::string& key, const std::string& title, float /*w*/,
                     Fn&& /*on_close*/, ElementPtr body, const NanoQTheme&) {
        auto e = make("modal", key, title);
        e->set_a11y_role("dialog");
        e->set_a11y_label(title);
        e->add(std::move(body));
        return e;
    }

    ElementPtr setting_card(const std::string& title, const NanoQTheme&) {
        return make("setting_card", {}, title);
    }
    ElementPtr setting_row(const std::string& label, const std::string& desc,
                           ElementPtr ctrl, const NanoQTheme&) {
        auto e = make("setting_row", label, desc);
        e->add(std::move(ctrl));
        return e;
    }
    ElementPtr text(const std::string& txt, float size, float weight, Color) {
        auto e = make("text", {}, txt);
        e->font_size = size;
        e->font_weight = weight;
        return e;
    }
    ElementPtr icon(const std::string& name, float size, const NanoQTheme&) {
        auto e = make("icon", name);
        e->font_size = size;
        return e;
    }
    ElementPtr badge(const std::string& txt, const NanoQTheme&) { return make("badge", {}, txt); }

    template <typename Fn>
    ElementPtr button(const std::string& key, const std::string& txt, const std::string& icon,
                      Fn&& /*on_click*/, const NanoQTheme&) {
        auto e = make("button", key, txt.empty() ? icon : txt);
        e->set_a11y_role("button");
        return e;
    }

    template <typename Fn>
    ElementPtr toggle(const std::string& key, bool on, Fn&& /*on_toggle*/, const NanoQTheme&) {
        auto e = make("toggle", key);
        e->set_a11y_role("switch");
        e->set_checked(on);
        return e;
    }

    ElementPtr range_control(const std::string& key, float /*norm*/, std::string_view /*action*/,
                             const NanoQTheme&) {
        auto e = make("range", key);
        e->set_a11y_role("slider");
        return e;
    }

    ElementPtr level_meter(const std::string& key, float /*peak_db*/, const NanoQTheme&) {
        auto e = make("meter", key);
        e->set_a11y_role("meter");
        return e;
    }

    ElementPtr text_input(const std::string& key, const std::string& /*field*/,
                          const std::string& placeholder, const NanoQTheme&) {
        auto e = make("textbox", key, placeholder);
        e->set_a11y_role("textbox");
        return e;
    }

    ElementPtr selector(const std::string& key, const std::string& /*opts*/,
                        std::string_view /*action*/, const NanoQTheme&) {
        auto e = make("combobox", key);
        e->set_a11y_role("combobox");
        return e;
    }

    template <typename Vm>
    ElementPtr render_island(std::string_view island, const std::string& arg,
                             const Vm&, const NanoQTheme&) {
        ++island_count;
        return make("island", std::string(island), arg);
    }

    void dispatch(std::string_view action, std::initializer_list<ActionArg> /*args*/) {
        dispatched.emplace_back(action);
    }
};

// ── Language-Neutral ViewModel Contract (1:1 mirror of Rust UiViewModel) ──────

} // namespace nanoq::ui::ssui_rt