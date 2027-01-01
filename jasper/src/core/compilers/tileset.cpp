/// @file
/// See tileset.h.
#include "compilers/tileset.h"

#include <algorithm>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

int Sheet::tile_count() const
{
   return image.w / Tile::kSize * (image.h / Tile::kSize);
}

Tile Sheet::tile(int index, const std::string& where) const
{
   if (index < 0 || index >= tile_count())
   {
      throw ManifestError(message(where, ": sheet ", json::repr(name), " has tiles 0-", tile_count() - 1, ", not ",
                                  index));
   }

   int columns = image.w / Tile::kSize;
   int start = index / columns * Tile::kSize * image.w + index % columns * Tile::kSize;
   Tile cut;

   for (int row = 0; row < Tile::kSize; row++)
   {
      std::copy_n(image.indices.begin() + start + row * image.w, Tile::kSize,
                  cut.pixels.begin() + row * Tile::kSize);
   }

   return cut;
}

} // namespace jasper
