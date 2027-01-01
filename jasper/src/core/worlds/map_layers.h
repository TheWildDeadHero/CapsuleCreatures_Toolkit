/// @file
/// A map's tile layers. A layer is addressed by its position in the manifest's "layers", which is also the position of
/// its grid in every chunk.
///
/// Functions that change a map belong inside its document's edit().
#pragma once

#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::map_layers
{

/// A map's tile layers.
std::vector<const json::Object*> of(const json::Object& map);

/// The background a layer is drawn on.
int bg(const json::Object& layer);

/// A layer's draw priority (0 is the front); without one it is the background's number.
int priority(const json::Object& layer);

/// A layer's purpose.
std::string purpose(const json::Object& layer);

/// Layer indices back to front, the way the GBA stacks them: higher priority numbers behind, and on a tie the higher
/// background behind.
std::vector<int> draw_order(const json::Object& map);

/// Backgrounds no tile layer uses yet.
std::vector<int> free_bgs(const json::Object& map);

/// A short name for a layer, like "BG2 terrain (priority 2)".
std::string label(const json::Object& layer);

/// Adds an empty tile layer.
/// @return its index
int add(json::Object& map, int new_bg);

/// Removes a tile layer and everything painted on it.
void remove(json::Object& map, int layer);

/// Changes a tile layer's background, priority and purpose.
void set(json::Object& map, int layer, int new_bg, int new_priority, const std::string& new_purpose);

/// Whether something is painted on a layer.
bool is_used(const json::Object& map, int layer);

/// Refuses a layer index the map does not have.
void check_layer(const json::Object& map, int layer);

} // namespace jasper::map_layers
