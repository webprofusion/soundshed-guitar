#pragma once

#include "dsp/EffectGuids.h"
#include "dsp/ToneCorrection.h"

#include <map>
#include <string>

namespace guitarfx::transpose_legacy
{
/**
 * Keeps Transpose nodes from before Tone Correction sounding as they did.
 *
 * Tone Correction is on by default, and a stored node without a `toneCorrection` key was playing
 * without it, so it is given 0 here. Saving writes every parameter, so every node stored since
 * carries the key and is left alone, as is one this has already migrated.
 *
 * The global transpose at rest is the exception. It is in every stored global chain, used or not,
 * and with no shift it has no sound to keep, so it is given the default instead.
 */

constexpr const char* kKey = "toneCorrection";

/// By canonical id or legacy alias; the registry need not be populated.
[[nodiscard]] inline bool IsTranspose(const std::string& type) noexcept
{
    return type == EffectGuids::kTranspose || type == "transpose";
}

/// The global chain's own transpose, shifting nothing.
[[nodiscard]] inline bool IsGlobalAtRest(const std::string& id, bool enabled,
                                         const std::map<std::string, double>& params)
{
    const auto semitones = params.find("semitones");
    return id == "global_transpose" && (!enabled || semitones == params.end() || semitones->second == 0.0);
}

inline void MigrateParams(const std::string& id, const std::string& type, bool enabled,
                          std::map<std::string, double>& params)
{
    if (IsTranspose(type) && params.find(kKey) == params.end())
    {
        params[kKey] = IsGlobalAtRest(id, enabled, params) ? 100.0 * ToneCorrection::kDefaultAmount : 0.0;
    }
}
} // namespace guitarfx::transpose_legacy
