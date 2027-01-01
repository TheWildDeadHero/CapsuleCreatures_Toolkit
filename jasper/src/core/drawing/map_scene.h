/// @file
/// Pictures of the map being edited: its shown layers, the border, the attribute's tints and what the mouse would do.
/// One pixel per map pixel; the view enlarges them and draws lines and texts on top.
#pragma once

#include <optional>
#include <vector>

#include "compilers/colors.h"
#include "compilers/images.h"
#include "editing/map_session.h"
#include "worlds/map_format.h"

namespace jasper
{

/// A color with its opacity (0: invisible, 255: solid).
struct Tint
{
   Rgb color;
   uint8_t alpha;
};

/// The colors of the map views, the Python editor's.
namespace view_colors
{

inline constexpr Tint kBackground = {{30, 30, 36}, 255};
inline constexpr Tint kBorderShade = {{0, 0, 0}, 120};
inline constexpr Tint kStrokeShade = {{255, 255, 255}, 70};
inline constexpr Tint kGrid = {{0, 0, 0}, 60};
inline constexpr Tint kChunkLine = {{255, 220, 0}, 140};
inline constexpr Tint kPickArea = {{80, 200, 255}, 255};
inline constexpr Tint kHover = {{255, 255, 255}, 255};
inline constexpr Tint kText = {{255, 255, 255}, 255};
inline constexpr Tint kTextShade = {{0, 0, 0}, 200};
inline constexpr Tint kBlocked = {{255, 40, 40}, 110};
inline constexpr Tint kEncounter = {{40, 220, 80}, 110};
inline constexpr Tint kPicked = {{255, 255, 255}, 60};

/// Tints of behaviors by the map's behavior index; they repeat past the list.
inline constexpr std::array<Tint, 8> kBehaviors = {{
   {{230, 230, 50}, 110}, {{50, 230, 110}, 110}, {{50, 170, 230}, 110}, {{230, 110, 50}, 110},
   {{80, 50, 230}, 110}, {{110, 230, 50}, 110}, {{50, 230, 200}, 110}, {{50, 80, 230}, 110},
}};

} // namespace view_colors

/// What the mouse is doing on the map.
struct MapOverlay
{
   std::vector<Cell> stroke;            ///< The cells of the stroke being drawn, shaded.
   std::optional<Cell> stamp_corner;    ///< Where the stamp of the current tool is shown see-through.
};

namespace map_scene
{

/// The tint an attribute cell gets for the attribute shown, or nothing.
std::optional<Tint> attribute_tint(const MapSession& session, int64_t cell);

/// The color behind a map's layers (black when the manifest's is broken).
Rgb backdrop_of(const json::Object& map);

/// Draws cells of the session's map. Without a map the picture is black.
PixelImage render_map(const MapSession& session, const CellArea& area, const MapOverlay& overlay);

/// Draws the map's border pattern: every layer shown, and always the current one.
PixelImage render_border(const MapSession& session, const std::vector<Cell>& stroke);

} // namespace map_scene

} // namespace jasper
