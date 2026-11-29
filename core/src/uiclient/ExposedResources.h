#pragma once

/**
 * ExposedResources.h - The resource slots a node shows, as the web UI's getNodeEffectInfo merges
 * them (presetV2.ts): its type's exposedResources (a composite's inner amp or cab, the IR
 * Cabinet's A and B), then, for a Custom Effect, the guest files its module's descriptor declares
 * (resource.<id>.<field> entries in the node's "wasmGuestDescriptor" config).
 */

#include "presets/PresetTypes.h"
#include "uiclient/ClientState.h"

#include <string>
#include <vector>

namespace guitarfx::uiclient
{
/// The node's slots in the order they are drawn. Empty for a type that surfaces none.
[[nodiscard]] std::vector<ExposedResourceInfo> NodeExposedResources(const ClientState& state, const GraphNode& node);

/// A Custom Effect node's own picture, as a data URL: its descriptor's effect.thumbnailDataUrl, or
/// effect.thumbnailBase64 in effect.thumbnailMimeType (presetV2.ts buildWasmNodeEffectInfo), else
/// its library entry's. Empty for any other node, or one with none.
[[nodiscard]] std::string NodeCustomEffectThumbnail(const ClientState& state, const GraphNode& node);

/// The chain card's avatar picture (signalPath.ts): the node's resolved layout's thumbnail, else
/// its Custom Effect's; empty when neither has one (the card then shows its equipment picture).
[[nodiscard]] std::string NodeAvatarDataUrl(const ClientState& state, const GraphNode& node);
/// A resource's artwork URL as the effect page may draw it: trimmed, and only http(s) or an image
/// data URL, so a stray metadata value never becomes a local file (visualization.ts
/// normalizeResourceArtworkUrl). Empty for anything else.
[[nodiscard]] std::string ResourceArtworkUrl(const std::string& value);

/// The artwork the capture author supplied for the model or IR in one of a node's slots
/// (the library entry's metadata.imageUrl), or empty. Only "nam" and "ir" slots have any.
[[nodiscard]] std::string NodeResourceSlotArtworkUrl(const ClientState& state, const GraphNode& node,
                                                     const std::string& resourceType, int resourceIndex);

/// The first artwork among a node's slots, as the web's getNodeResourceArtworkImage tries them:
/// each exposed slot (a composite's inner amp or cab, a Custom Effect's files), then the type's
/// own resource in each of the node's slots. Empty when none has a picture.
[[nodiscard]] std::string NodeResourceArtworkUrl(const ClientState& state, const GraphNode& node);
} // namespace guitarfx::uiclient
