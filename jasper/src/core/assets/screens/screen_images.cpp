/// @file
/// See screen_images.h.
#include "assets/screens/screen_images.h"

#include <algorithm>
#include <cctype>
#include <optional>
#include <set>
#include <unordered_map>

#include "assets/asset_list.h"
#include "assets/screens/map_entry.h"
#include "assets/screens/screen_colors.h"
#include "assets/screens/screen_graphics.h"
#include "assets/screens/screen_pictures.h"
#include "compilers/assets/tile_packing.h"
#include "compilers/png_file.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper::screen_images
{

namespace
{

constexpr const char* kDataFolder = "screen";
constexpr const char* kSuffix4bpp = ".4bpp";
constexpr const char* kSuffix8bpp = ".8bpp";
constexpr const char* kUnnamed = "graphics";
constexpr size_t kRgbBytes = 3;

using Seen = std::unordered_map<Tile, int, TileHash>;

/// The one bank a tile's pixels use; it is taken out of them.
int take_bank(Tile& tile, int column, int row)
{
   constexpr int kNibbleBits = 4;
   constexpr int kNibbleMask = 0xF;
   std::set<int> banks;

   for (uint8_t& pixel : tile.pixels)
   {
      if ((pixel & kNibbleMask) != 0)
      {
         banks.insert(pixel >> kNibbleBits);
      }

      pixel &= kNibbleMask;
   }

   if (banks.size() > 1)
   {
      std::vector<std::string> names;
      std::ranges::transform(banks, std::back_inserter(names), [](int bank) { return to_text(bank); });
      throw DocumentError(message("tile ", column, ",", row, " mixes palette banks [", join(names, ", "),
                                  "]; a 4bpp tile uses one bank of 16"));
   }

   return banks.empty() ? 0 : *banks.begin();
}

/// How a stored tile shows these pixels, or nothing.
std::optional<MapEntry> find(const Tile& tile, const Seen& seen)
{
   for (int flips : Tile::kOrientations)
   {
      if (auto found = seen.find(tile.flipped(flips)); found != seen.end())
      {
         MapEntry entry = MapEntry::of(flips);
         entry.tile = found->second;
         return entry;
      }
   }

   return std::nullopt;
}

/// A file name of small letters, digits and "_".
std::string slug_of(const std::string& name)
{
   std::string slug;
   bool is_replacing = false;

   for (char letter : name)
   {
      auto c = static_cast<unsigned char>(letter);

      // In the C locale only plain letters and digits count.
      bool is_usual = std::isalnum(c) != 0;

      if (is_usual || letter == '_')
      {
         slug += static_cast<char>(std::tolower(c));
         is_replacing = false;
      }
      else if (!is_replacing)
      {
         slug += '_';
         is_replacing = true;
      }
   }

   size_t first = slug.find_first_not_of('_');
   return first == std::string::npos ? kUnnamed : slug.substr(first, slug.find_last_not_of('_') - first + 1);
}

int highest_of(const IndexedImage& image)
{
   return *std::ranges::max_element(image.indices);
}

/// A picture's colors up to its last index, filled up to whole banks.
json::Array colors_of(const std::filesystem::path& path, const IndexedImage& image)
{
   std::vector<uint8_t> colors = png::read_palette(path).colors;
   int banks = highest_of(image) / screen_colors::kBankSize + 1;
   json::Array made;

   for (size_t i = 0; i < static_cast<size_t>(banks * screen_colors::kBankSize); i++)
   {
      Rgb color;

      if ((i + 1) * kRgbBytes <= colors.size())
      {
         auto at = colors.begin() + static_cast<ptrdiff_t>(i * kRgbBytes);
         color.r = *at++;
         color.g = *at++;
         color.b = *at;
      }

      made.add(color.text());
   }

   return made;
}

} // namespace

CutImage cut(const IndexedImage& image, int bpp, bool is_sharing)
{
   if (image.w % Tile::kSize != 0 || image.h % Tile::kSize != 0 || image.w == 0 || image.h == 0)
   {
      throw DocumentError(message(image.w, " x ", image.h, ": an image of tiles is a multiple of 8 pixels each way"));
   }

   CutImage made;
   Seen seen;
   int across = image.w / Tile::kSize;

   for (int i = 0; i < image.w * image.h / Tile::kPixels; i++)
   {
      int column = i % across;
      int row = i / across;
      Tile tile = tile_packing::cut(image, column, row);
      int bank = bpp == screen_tiles::kBpp4 ? take_bank(tile, column, row) : 0;
      std::optional<MapEntry> found = is_sharing ? find(tile, seen) : std::nullopt;

      if (!found)
      {
         auto number = static_cast<int>(made.tiles.size());

         if (number > MapEntry::kMaxTile)
         {
            throw DocumentError(message("more than ", MapEntry::kMaxTile + 1, " tiles"));
         }

         found = MapEntry{number};
         seen.try_emplace(tile, number);
         made.tiles.push_back(tile);
      }

      found->bank = bank;
      made.entries.push_back(found->number());
   }

   return made;
}

std::vector<int> screen_order(const std::vector<int>& entries, int columns, int rows)
{
   constexpr int kCells = screen_graphics::kRowCells;
   constexpr int kWide = kCells + kCells;

   if (columns > kWide)
   {
      throw DocumentError(message(columns, " tiles across: a layer's map is at most ", kWide, " cells wide"));
   }

   std::vector<int> order;
   auto add_screen = [&](int left, int top, int height)
   {
      for (int i = 0; i < height * kCells; i++)
      {
         int column = left + i % kCells;
         int row = top + i / kCells;
         order.push_back(column < columns && row < rows ? entries[static_cast<size_t>(row * columns + column)] : 0);
      }
   };

   if (columns <= kCells)
   {
      add_screen(0, 0, rows);
      return order;
   }

   for (int top = 0; top < rows; top += kCells)
   {
      add_screen(0, top, kCells);
      add_screen(kCells, top, kCells);
   }

   return order;
}

std::vector<std::string> import(Document& manifest, const AssetRules& rules, const std::string& name,
                                const std::filesystem::path& path, bool is_screen, int bpp)
{
   IndexedImage image = png::read_indices(path);
   CutImage cut_image = cut(image, bpp, is_screen);
   std::string stem = screen_graphics::stem(name);
   std::string file = message(kDataFolder, "/", slug_of(stem), bpp == screen_tiles::kBpp8 ? kSuffix8bpp : kSuffix4bpp);

   for (const std::string kind : screen_graphics::kKinds)
   {
      if (is_screen || kind != screen_graphics::kTilemap)
      {
         asset_list::check_new_key(manifest.data(), screen_graphics::full_key(kind, stem));
      }
   }

   int columns = image.w / Tile::kSize;
   auto asset_of = [&](const char* kind) -> json::Object
   {
      return {{"key", screen_graphics::full_key(kind, stem)}, {"kind", kind}};
   };
   json::Object tiles = asset_of(screen_graphics::kTiles);
   tiles.set("data", file);
   tiles.set("bpp", bpp);

   if (!is_screen)
   {
      tiles.set("columns", columns);
   }

   std::filesystem::path folder = manifest.path().parent_path();
   std::filesystem::create_directories(folder / kDataFolder);
   write_file(folder / file,
              screen_tiles::bytes_of(tile_packing::pack(cut_image.tiles, bpp == screen_tiles::kBpp8)));
   ScreenGraphics graphics(manifest, rules);
   std::vector<std::string> keys = {graphics.add(tiles)};

   if (is_screen)
   {
      json::Object map = asset_of(screen_graphics::kTilemap);
      json::Array cells;
      std::ranges::for_each(screen_order(cut_image.entries, columns, image.h / Tile::kSize),
                            [&](int entry) { cells.add(entry); });
      map.set("cells", cells);
      keys.push_back(graphics.add(map));
   }

   json::Object palette = asset_of(screen_graphics::kPalette);
   palette.set("colors", colors_of(path, image));
   keys.push_back(graphics.add(palette));
   return keys;
}

void export_tiles(const Document& manifest, const AssetRules& rules, const std::string& key,
                  const std::filesystem::path& path, const std::string& palette_key, int bank)
{
   const json::Object& asset = asset_list::get(manifest.data(), key);

   if (!asset.get("kind").is(screen_graphics::kTiles))
   {
      throw DocumentError(message(key, " is not tiles"));
   }

   auto made = screen_graphics::compile(manifest, asset, rules);
   const CompiledTiles& compiled = made->tiles.front();
   std::vector<Tile> tiles = screen_tiles::decode(compiled);
   int columns = screen_pictures::columns_of(asset, compiled);
   int first = compiled.bpp == screen_tiles::kBpp8 ? 0 : bank * screen_colors::kBankSize;
   int rows = std::max(1, (static_cast<int>(tiles.size()) + columns - 1) / columns);
   IndexedImage image = {columns * Tile::kSize, rows * Tile::kSize,
                         std::vector<uint8_t>(static_cast<size_t>(columns * rows * Tile::kPixels))};

   for (int i = 0; i < static_cast<int>(tiles.size()) * Tile::kPixels; i++)
   {
      int tile = i / Tile::kPixels;
      int pixel = i % Tile::kPixels;
      int x = tile % columns * Tile::kSize + pixel % Tile::kSize;
      int y = tile / columns * Tile::kSize + pixel / Tile::kSize;
      int color = first + tiles[static_cast<size_t>(tile)].pixels.at(static_cast<size_t>(pixel));
      image.indices[static_cast<size_t>(y * image.w + x)] = static_cast<uint8_t>(color);
   }

   PaletteWords colors = screen_colors::of(manifest, palette_key, rules);
   png::Palette palette;

   for (int i = 0; i < std::max(static_cast<int>(colors.size()), highest_of(image) + 1); i++)
   {
      Rgb color = screen_colors::shown(colors, i);
      palette.colors.insert(palette.colors.end(), {color.r, color.g, color.b});
   }

   png::write(path, image, palette);
}

} // namespace jasper::screen_images
