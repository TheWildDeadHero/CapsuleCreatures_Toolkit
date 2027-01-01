/// @file
/// The pictures of metatiles on one sheet, which a view turns into a bitmap once and draws every cell from.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

#include "compilers/compiled_map.h"
#include "compilers/images.h"
#include "drawing/map_picture.h"
#include "worlds/map_format.h"

namespace jasper
{

/// A sheet of metatile pictures. Slot 0 is a magenta square: what a metatile without a picture shows.
class MetatileAtlas
{
public:
   /// Metatiles per row of the sheet.
   static constexpr int kColumns = 64;

   /// Draws the sheet from compiled maps: a picture for each entry of their dictionaries.
   explicit MetatileAtlas(const std::vector<std::shared_ptr<const CompiledMap>>& sources);

   /// The sheet: transparent where a metatile shows nothing.
   const PixelImage& image() const;

   /// Whether a metatile has a picture.
   bool contains(const std::string& name) const;

   /// The top-left pixel of a metatile's picture (without one: the magenta square's).
   Cell corner_of(const std::optional<std::string>& name) const;

private:
   static Cell corner(int slot);

   PixelImage image_;
   std::unordered_map<std::string, int> slots_;
};

} // namespace jasper
