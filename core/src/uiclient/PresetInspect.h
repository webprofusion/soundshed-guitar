#pragma once

// Re-exports core/src/presets/PresetInspect.h into guitarfx::uiclient for Nano Q compatibility.

#include "presets/PresetInspect.h"

namespace guitarfx::uiclient
{
using guitarfx::CleanupPresetJson;
using guitarfx::CleanupReport;
using guitarfx::FormatPeakDb;
using guitarfx::InspectablePresetJson;
using guitarfx::PeakHold;
using guitarfx::PresetCleanup;
using guitarfx::ValidatePresetJson;
} // namespace guitarfx::uiclient
