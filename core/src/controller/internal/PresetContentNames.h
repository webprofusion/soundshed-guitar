#pragma once

/**
 * PresetContentNames.h — The names a player knows a preset's effects, models and IRs by, for the
 * preset list's search. Built for one list and thrown away: it keeps each name it looks up, as a
 * library of presets uses the same few many times over.
 */

#include "presets/PresetStorage.h"

#include <map>
#include <string>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

namespace guitarfx
{
class ResourceLibrary;
}

namespace guitarfx::controller_detail
{
class PresetContentNames
{
  public:
    PresetContentNames(const ResourceLibrary& library, const nlohmann::json& blends);

    /// The effects, the names given to them, then the models and IRs and the blends with their
    /// models, each once. One the library lacks goes by the name it was saved with.
    [[nodiscard]] std::vector<std::string> Of(const PresetContents& contents);

  private:
    const std::string& EffectName(const std::string& type);
    const std::string& ResourceName(const std::string& type, const std::string& id);

    const ResourceLibrary& mLibrary;
    const nlohmann::json& mBlends;
    std::map<std::string, std::string> mEffectNames;
    std::map<std::pair<std::string, std::string>, std::string> mResourceNames;
};
} // namespace guitarfx::controller_detail
