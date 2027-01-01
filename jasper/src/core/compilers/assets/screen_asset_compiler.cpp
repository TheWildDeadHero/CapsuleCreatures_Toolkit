/// @file
/// See screen_asset_compiler.h.
#include "compilers/assets/screen_asset_compiler.h"

#include <climits>

#include "compilers/assets/tile_packing.h"
#include "files.h"
#include "json/json_text.h"

namespace jasper::screen_assets
{

namespace
{

constexpr int kBpp4 = 4;
constexpr int kBpp8 = 8;
constexpr int kMaxIndex8bpp = 255;
constexpr size_t kMaxCount = 0xFFFF;
constexpr int kMaxEntry = 0xFFFF;
constexpr int kMaxAffineEntry = 0xFF;
constexpr size_t kEntryBytes = 2;
constexpr size_t kMaxColors = 512;
constexpr int kMaxBgr555 = 0x7FFF;
constexpr size_t kPair = 2;
constexpr size_t kByteBits = 8;

int setting(const json::Object& asset, const char* key, const asset_input::Range& range, const std::string& where)
{
   return asset_input::number(asset, key, range, message(where, ": ", key, " must be ", range.lowest, "-",
                                                         range.highest));
}

/// The bytes of the raw file an asset names.
std::vector<uint8_t> read_data(const json::Object& asset, AssetInput& input, const std::string& where)
{
   const json::Value& value = asset.get("data");

   if (!asset_input::is_relative_path(value))
   {
      throw ManifestError(message(where, ": data paths are relative, with '/' separators: ", json::repr(value)));
   }

   std::filesystem::path path = input.file(*value.text());

   if (auto problem = asset_input::problem_of(path))
   {
      throw ManifestError(message(where, ": ", *value.text(), ": ", *problem));
   }

   return read_file(path);
}

/// A little-endian number in bytes.
uint32_t number_at(const std::vector<uint8_t>& bytes, size_t position, size_t width)
{
   uint32_t number = 0;

   for (size_t i = 0; i < width; i++)
   {
      number |= static_cast<uint32_t>(bytes[position + i]) << (kByteBits * i);
   }

   return number;
}

TileWords raw_tiles(const json::Object& asset, bool is_8bpp, AssetInput& input, const std::string& where)
{
   for (const char* key : {"width", "height", "fill", "block"})
   {
      if (asset.contains(key))
      {
         throw ManifestError(message(where, ": ", key, " belongs to shapes"));
      }
   }

   std::vector<uint8_t> bytes = read_data(asset, input, where);

   if (bytes.empty() || bytes.size() % (is_8bpp ? kTileBytes8bpp : kTileBytes4bpp) != 0)
   {
      throw ManifestError(message(where, ": ", *asset.text("data"), " is ", bytes.size(), " bytes, not whole ",
                                  is_8bpp ? kBpp8 : kBpp4, "bpp tiles"));
   }

   TileWords words;

   for (size_t at = 0; at < bytes.size(); at += tile_packing::kWordBytes)
   {
      words.push_back(number_at(bytes, at, tile_packing::kWordBytes));
   }

   return words;
}

TileWords drawn_tiles(const json::Object& asset, bool is_8bpp, const std::string& where)
{
   for (const char* key : {"width", "height"})
   {
      const json::Value& pixels = asset.get(key);

      if (!asset_input::is_number(pixels, 1, INT_MAX) || *pixels.integer() % Tile::kSize != 0)
      {
         throw ManifestError(where + ": width and height are positive multiples of 8 pixels");
      }
   }

   int highest = is_8bpp ? kMaxIndex8bpp : AssetInput::kMaxPixel;
   int fill = setting(asset, "fill", {0, highest, 0}, where);

   if (asset.array("shapes") == nullptr)
   {
      throw ManifestError(where + ": shapes is a list");
   }

   IndexedImage image = asset_input::draw(static_cast<int>(asset.integer("width", 0)),
                                          static_cast<int>(asset.integer("height", 0)), fill, asset.get("shapes"),
                                          highest, where);
   int across = image.w / Tile::kSize;
   int down = image.h / Tile::kSize;
   auto block = asset_input::numbers(asset.get("block", json::Array{across, down}), 1, INT_MAX);

   if (!block || block->size() != kPair || across % block->front() != 0 || down % block->back() != 0)
   {
      throw ManifestError(where + ": block is [columns, rows] of tiles that divide the canvas");
   }

   int block_w = block->front();
   int block_h = block->back();
   std::vector<Tile> tiles;

   // The tiles of each block stay together, as an object's do.
   for (int row = 0; row < down; row += block_h)
   {
      for (int column = 0; column < across; column += block_w)
      {
         for (int i = 0; i < block_w * block_h; i++)
         {
            tiles.push_back(tile_packing::cut(image, column + i % block_w, row + i / block_w));
         }
      }
   }

   return tile_packing::pack(tiles, is_8bpp);
}

std::vector<int> raw_cells(const json::Object& asset, bool is_affine, AssetInput& input, const std::string& where)
{
   std::vector<uint8_t> bytes = read_data(asset, input, where);

   if (is_affine)
   {
      return {bytes.begin(), bytes.end()};
   }

   if (bytes.size() % kEntryBytes != 0)
   {
      throw ManifestError(message(where, ": ", *asset.text("data"), " is ", bytes.size(),
                                  " bytes, not whole 16-bit entries"));
   }

   std::vector<int> cells;

   for (size_t at = 0; at < bytes.size(); at += kEntryBytes)
   {
      cells.push_back(static_cast<int>(number_at(bytes, at, kEntryBytes)));
   }

   return cells;
}

} // namespace

const manifests::Keys kTilesKeys = {"key",   "kind",   "data", "bpp",   "shapes",
                                    "width", "height", "fill", "block", "columns"};

const manifests::Keys kTilemapKeys = {"key", "kind", "data", "cells", "affine", "columns"};

const manifests::Keys kPaletteKeys = {"key", "kind", "colors"};

CompiledTiles compile_tiles(const json::Object& asset, AssetInput& input, const std::string& where)
{
   json::Value bpp = asset.get("bpp", kBpp4);

   if (bpp.integer() == nullptr || (*bpp.integer() != kBpp4 && *bpp.integer() != kBpp8))
   {
      throw ManifestError(where + ": bpp must be 4 or 8");
   }

   bool is_8bpp = *bpp.integer() == kBpp8;
   int columns = setting(asset, "columns", {0, kMaxColumns, 0}, where);

   if (asset.contains("data") == asset.contains("shapes"))
   {
      throw ManifestError(where + ": tiles take \"data\" (raw tile bytes) or \"shapes\", one of them");
   }

   TileWords words = asset.contains("data") ? raw_tiles(asset, is_8bpp, input, where)
                                            : drawn_tiles(asset, is_8bpp, where);
   size_t count = words.size() * tile_packing::kWordBytes / (is_8bpp ? kTileBytes8bpp : kTileBytes4bpp);

   if (count > kMaxCount)
   {
      throw ManifestError(message(where, ": ", count, " tiles (at most ", kMaxCount, ")"));
   }

   return {json::words(asset.get("key")), std::move(words), count, is_8bpp ? kBpp8 : kBpp4, columns};
}

CompiledTilemap compile_tilemap(const json::Object& asset, AssetInput& input, const std::string& where)
{
   json::Value form = asset.get("affine", false);

   if (form.flag() == nullptr)
   {
      throw ManifestError(where + ": affine is true or false");
   }

   bool is_affine = *form.flag();
   int columns = setting(asset, "columns", {1, kMaxColumns, kDefaultColumns}, where);

   if (asset.contains("data") == asset.contains("cells"))
   {
      throw ManifestError(where + ": a tilemap takes \"data\" (a raw file) or \"cells\", one of them");
   }

   int highest = is_affine ? kMaxAffineEntry : kMaxEntry;
   std::optional<std::vector<int>> cells = asset.contains("data")
                                              ? raw_cells(asset, is_affine, input, where)
                                              : asset_input::numbers(asset.get("cells"), 0, highest);

   if (!cells)
   {
      throw ManifestError(message(where, ": cells are entries 0-", highest));
   }

   if (cells->empty() || cells->size() > kMaxCount)
   {
      throw ManifestError(message(where, ": a tilemap has 1-", kMaxCount, " entries"));
   }

   return {json::words(asset.get("key")), std::move(*cells), is_affine, columns};
}

CompiledPalette compile_palette(const json::Object& asset, const std::string& where)
{
   const json::Array* colors = asset.array("colors");

   if (colors == nullptr || colors->empty() || colors->size() > kMaxColors)
   {
      throw ManifestError(message(where, ": colors lists 1-", kMaxColors, " colours"));
   }

   CompiledPalette palette = {json::words(asset.get("key")), {}};

   for (size_t i = 0; i < colors->size(); i++)
   {
      const json::Value& color = (*colors)[i];

      if (color.integer() == nullptr)
      {
         palette.colors.push_back(Color5::parse(color, message(where, " colour ", i)).bgr555());
      }
      else if (asset_input::is_number(color, 0, kMaxBgr555))
      {
         palette.colors.push_back(static_cast<int>(*color.integer()));
      }
      else
      {
         throw ManifestError(message(where, ": colour ", i, " is a BGR555 value 0-", kMaxBgr555));
      }
   }

   return palette;
}

} // namespace jasper::screen_assets
