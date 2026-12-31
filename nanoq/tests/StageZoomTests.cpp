// How large the play stage is drawn in a window (src/ui/shell/StageZoom.h): the web UI's rule.

#include "ui/shell/StageZoom.h"

#include <cmath>
#include <iostream>
#include <string>

namespace
{
using nanoq::ui::FittedStageZoom;
using nanoq::ui::kChainZoom;
using nanoq::ui::kPanelZoom;
using nanoq::ui::LimitedZoom;
using nanoq::ui::StageZoomFor;

int gFailures = 0;

void Expect(float got, float wanted, const std::string& what)
{
    if (std::abs(got - wanted) > 1e-4f)
    {
        std::cerr << "[StageZoomTests] " << what << ": " << got << ", not " << wanted << std::endl;
        ++gFailures;
    }
}
} // namespace

int main()
{
    Expect(StageZoomFor(1200, 850), 1.0f, "the default window");
    Expect(StageZoomFor(1920, 1080), 1.35f, "a full HD window");
    Expect(StageZoomFor(2560, 1440), 1.9f, "a 1440p window");
    Expect(StageZoomFor(3840, 2160), 2.0f, "no more than twice");
    Expect(StageZoomFor(2560, 850), 1.0f, "a wide window that is no taller");
    Expect(StageZoomFor(1200, 1600), 1.0f, "a tall window that is no wider");
    Expect(StageZoomFor(800, 480), 1.0f, "never smaller");
    Expect(StageZoomFor(0, 0), 1.0f, "a window not laid out yet");
    Expect(StageZoomFor(1270, 1000), 1.05f, "in steps");

    Expect(StageZoomFor(1200, 850, kChainZoom), 1.0f, "the chain in the default window");
    Expect(StageZoomFor(1100, 850, kChainZoom), 0.9f, "the chain in a narrower window");
    Expect(StageZoomFor(1200, 790, kChainZoom), 0.9f, "the chain in a shorter window");
    Expect(StageZoomFor(981, 621, kChainZoom), 0.85f, "the chain just before the compact frame");

    for (const auto& range : {kChainZoom, kPanelZoom})
    {
        Expect(StageZoomFor(3840, 2160, LimitedZoom(range, 100)), 1.0f, "neither grows at 100%");
        Expect(StageZoomFor(3840, 2160, LimitedZoom(range, 110)), 1.1f, "both stop at the player's limit");
        Expect(StageZoomFor(1920, 1080, LimitedZoom(range, 130)), 1.3f, "the default limit in a full HD window");
        Expect(StageZoomFor(1920, 1080, LimitedZoom(range, 200)), 1.35f, "a limit the window does not reach");
        Expect(StageZoomFor(3840, 2160, LimitedZoom(range, 500)), 2.0f, "a limit past the range is the range's");
    }

    Expect(StageZoomFor(981, 621, LimitedZoom(kChainZoom, 100)), 0.85f, "a limited chain still shrinks");

    Expect(FittedStageZoom(2.0f, 1000, 750), 1.5f, "a tall panel is drawn as large as fits");
    Expect(FittedStageZoom(1.5f, 1000, 999), 1.45f, "always less than was tried");
    Expect(FittedStageZoom(1.05f, 1000, 999), 1.0f, "down to its own size");
    Expect(FittedStageZoom(1.5f, 1000, -20), 1.0f, "and no smaller with no room at all");
    return gFailures == 0 ? 0 : 1;
}
