#pragma once

// The faces a custom layout's text is drawn in. A layout names CSS font families (its controls'
// controlFontFamily, a text label's fontFamily); the shared client picks the first Nano Q can
// draw (uiclient ResolveLayoutFontFamily), and this turns it into a font: a face Nano Q ships, the
// platform's fixed-pitch face, or an installed family the platform's font lookup finds.

#include "ui/widgets/Theme.h"

#include <string>

namespace nanoq::ui
{
/// The font for a layout's CSS family list at `weight` (100 to 900), or the theme's own face at
/// that weight when the list is empty or names nothing to draw. UI thread.
[[nodiscard]] el::font_descr LayoutFont(const std::string& cssFamilies, int weight);

/// True when the platform has a family of this name installed (DirectWrite's system collection on
/// Windows); false elsewhere, where layouts draw only the faces Nano Q ships.
[[nodiscard]] bool SystemFontInstalled(const std::string& family);
} // namespace nanoq::ui
