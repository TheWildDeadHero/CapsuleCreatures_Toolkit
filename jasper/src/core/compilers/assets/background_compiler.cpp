/// @file
/// See background_compiler.h.
#include "compilers/assets/background_compiler.h"

#include <unordered_map>

#include "compilers/assets/asset_input.h"
#include "compilers/assets/tile_packing.h"
#include "json/json_text.h"

namespace jasper::backgrounds
{

namespace
{

constexpr int kRegularSize = 256;
constexpr int kDefaultAffineSize = 128;

/// Most different tiles of a layer that turns: its map entries have 8 bits.
constexpr size_t kMaxAffineTiles = 256;

constexpr int kBackPriority = 3;
constexpr const char* kBoth = "both";

/// The tiles of a picture, each once, and the map that shows them. Tile 0 is empty.
struct TiledPicture
{
   std::vector<Tile> tiles = {Tile()};
   std::vector<int> map;
};

/// Shares equal tiles.
/// @param is_affine  the map of a layer that turns has no flips; on others a tile that equals an earlier one in any
///                   flip reuses it
TiledPicture share_tiles(const IndexedImage& image, bool is_affine)
{
   TiledPicture picture;
   std::unordered_map<Tile, int, TileHash> known = {{Tile(), 0}};

   for (const Tile& tile : tile_packing::cut_all(image))
   {
      if (!known.contains(tile))
      {
         int place = static_cast<int>(picture.tiles.size());

         for (int flips : Tile::kOrientations)
         {
            if (flips == 0 || !is_affine)
            {
               known.try_emplace(tile.flipped(flips), place | flips);
            }
         }

         picture.tiles.push_back(tile);
      }

      picture.map.push_back(known.at(tile));
   }

   return picture;
}

json::Value size_of(const json::Object& asset, bool is_affine)
{
   return asset.get("size", is_affine ? kDefaultAffineSize : kRegularSize);
}

CompiledBackground compile_form(const json::Object& asset, const json::Value& size, const PaletteWords& palette,
                                bool is_affine, const std::string& where)
{
   int priority = asset_input::number(asset, "priority", {0, kBackPriority, 0},
                                      where + ": priority must be 0 (front) to 3 (back)");
   int64_t side = size.integer() != nullptr ? *size.integer() : 0;

   if (is_affine && side != kDefaultAffineSize && side != kRegularSize)
   {
      throw ManifestError(where + ": affine size must be 128 or 256");
   }

   if (!is_affine && side != kRegularSize)
   {
      throw ManifestError(where + ": regular backgrounds are 256x256 (omit 'size')");
   }

   json::Value fill = asset.get("fill", 0);

   if (!asset_input::is_number(fill, 0, kPaletteColors))
   {
      throw ManifestError(message(where, ": color must be 0 (transparent) or 1-", kPaletteColors, ", got ",
                                  json::repr(fill)));
   }

   const json::Array* given = asset.array("palette");
   int colors = given != nullptr ? static_cast<int>(given->size()) : kPaletteColors;
   int pixels = static_cast<int>(side);
   IndexedImage image = asset_input::draw(pixels, pixels, static_cast<int>(*fill.integer()),
                                          asset.get("shapes", json::Array()), colors, where);
   TiledPicture picture = share_tiles(image, is_affine);

   if (is_affine && picture.tiles.size() > kMaxAffineTiles)
   {
      throw ManifestError(message(where, ": ", picture.tiles.size(), " unique tiles; an affine layer holds at most ",
                                  kMaxAffineTiles));
   }

   return {tile_packing::pack(picture.tiles, is_affine), picture.tiles.size(), std::move(picture.map), palette,
           pixels / Tile::kSize, is_affine, priority};
}

} // namespace

const manifests::Keys kKeys = {"key", "kind", "palette", "affine", "size", "fill", "priority", "shapes"};

std::vector<CompiledBackground> compile(const json::Object& asset, const json::Object& named, const std::string& where)
{
   PaletteWords palette = asset_input::palette(asset.get("palette"), named, where);
   json::Value form = asset.get("affine", false);

   if (form.is(kBoth))
   {
      // The size is the turning form's.
      CompiledBackground regular = compile_form(asset, kRegularSize, palette, false, where);
      return {std::move(regular), compile_form(asset, size_of(asset, true), palette, true, where)};
   }

   if (form.flag() == nullptr)
   {
      throw ManifestError(where + ": affine must be false, true or \"both\"");
   }

   bool is_affine = *form.flag();
   return {compile_form(asset, size_of(asset, is_affine), palette, is_affine, where)};
}

} // namespace jasper::backgrounds
