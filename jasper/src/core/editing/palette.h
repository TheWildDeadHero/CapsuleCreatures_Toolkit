/// @file
/// The palette of metatiles: its content, and where its pictures go.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "drawing/map_picture.h"
#include "worlds/stamp.h"

namespace jasper
{

/// A tileset's metatiles in the palette.
struct PaletteSection
{
   std::string tileset;
   std::vector<std::string> names;   ///< Its metatiles as "tileset/metatile", in order.
};

/// A place in the palette.
struct PalettePosition
{
   size_t section = 0;   ///< Section index.
   int column = 0;       ///< Column inside it.
   int row = 0;          ///< Row inside it.

   bool operator==(const PalettePosition&) const = default;
};

/// A picture of the palette and its top-left pixel.
struct PalettePicture
{
   const std::string* name;
   int x;
   int y;
};

/// Where the palette's pictures go at a width: a grid one pixel apart, each tileset starting a new row.
class PaletteLayout
{
public:
   /// Screen pixels per picture.
   static constexpr int kPicture = map_picture::kMetatile + map_picture::kMetatile;

   PaletteLayout(std::vector<PaletteSection> sections, double width);

   /// Pictures per row.
   int columns() const;

   /// Pixels the whole palette is high.
   int height() const;

   /// Every picture. Good as long as the layout is.
   std::vector<PalettePicture> pictures() const;

   /// The place under a pixel, or nothing between and beside pictures.
   std::optional<PalettePosition> position_at(double x, double y) const;

   /// The metatile at a place, or nothing past the tileset's end.
   std::optional<std::string> name_at(const PalettePosition& position) const;

   /// The metatiles between two places of one tileset as a stamp, or nothing across tilesets.
   std::optional<Stamp> stamp_between(const PalettePosition& a, const PalettePosition& b) const;

private:
   std::vector<PaletteSection> sections_;
   std::vector<int> tops_;
   int columns_;
   int height_;
};

} // namespace jasper
