/// @file
/// See door_picture.h.
#include "assets/doors/door_picture.h"

#include <algorithm>
#include <vector>

#include "assets/doors/door_edits.h"
#include "compilers/assets/tile_packing.h"
#include "drawing/map_picture.h"

namespace jasper::door_picture
{

namespace
{

constexpr int kMargin = 1;   ///< Cells shown around a door on a map.

std::vector<Bank> grays()
{
   constexpr int kGrayStep = 2;
   constexpr size_t kBanks = 16;
   Bank bank{};

   for (int i = 0; i < kPaletteColors; i++)
   {
      int gray = kGrayStep * (i + 1);
      bank[static_cast<size_t>(i)] = {gray, gray, gray};
   }

   return std::vector<Bank>(kBanks, bank);
}

/// The entries of a frame's cells and layers; none for the closed door.
/// @param top  the cell its first one is at
std::vector<map_picture::ShownCell> cells_of(const CompiledDoor& door, std::optional<size_t> frame, Cell top)
{
   std::vector<map_picture::ShownCell> cells;

   if (!frame || *frame >= door.frames)
   {
      return cells;
   }

   size_t slots = door_assets::kSlots.size();
   auto layers = static_cast<size_t>(door.layers);
   size_t count = static_cast<size_t>(door.width * door.height) * layers;
   size_t first = door.entry_frames > 1 ? *frame * count * slots : 0;

   for (size_t i = 0; i < count; i++)
   {
      auto cell = static_cast<int>(i / layers);
      map_picture::ShownCell shown = {{top.x + cell % door.width, top.y + cell / door.width}, i % layers,
                                       map_picture::Entries{}};
      std::copy_n(door.entries.begin() + static_cast<ptrdiff_t>(first + i * slots), slots, shown.entries->begin());
      cells.push_back(shown);
   }

   return cells;
}

/// The tiles loaded while a frame shows.
std::vector<Tile> with_frame(std::vector<Tile> tiles, const CompiledDoor& door, std::optional<size_t> frame)
{
   if (door.is_override || !frame || *frame >= door.frames)
   {
      return tiles;
   }

   auto count = static_cast<size_t>(door.frame_tiles);
   auto first = static_cast<size_t>(door.load_at);
   size_t words = count * tile_packing::kWords4bpp;
   std::vector<uint8_t> pixels = tile_packing::unpack(door.tiles.data() + *frame * words, words);
   tiles.resize(std::max(tiles.size(), first + count));

   for (size_t i = 0; i < count; i++)
   {
      std::copy_n(pixels.begin() + static_cast<ptrdiff_t>(i * Tile::kPixels), Tile::kPixels,
                  tiles[first + i].pixels.begin());
   }

   return tiles;
}

} // namespace

PixelImage alone(const CompiledDoor& door, std::optional<size_t> frame)
{
   static const std::vector<Bank> kGrays = grays();
   PixelImage image = PixelImage::blank(door.width * map_picture::kMetatile, door.height * map_picture::kMetatile);
   std::vector<Tile> tiles = with_frame({}, door, frame);

   for (const map_picture::ShownCell& shown : cells_of(door, frame, {}))
   {
      map_picture::draw_metatile(image, shown.cell.x * map_picture::kMetatile, shown.cell.y * map_picture::kMetatile,
                                 {tiles, kGrays}, *shown.entries);
   }

   return image;
}

std::optional<PixelImage> on_map(World& world, const std::string& map_name, Cell anchor, const CompiledDoor& door,
                                 std::optional<size_t> frame)
{
   std::shared_ptr<const CompiledMap> map = world.compiled_map(map_name).value;

   if (map == nullptr)
   {
      return std::nullopt;
   }

   Cell top = {anchor.x, anchor.y - (door.height - 1)};
   std::vector<Tile> tiles = with_frame(map->tiles, door, frame);
   CellArea area = {top.x - kMargin, top.y - kMargin, door.width + kMargin + kMargin, door.height + kMargin + kMargin};
   return map_picture::render(*map, area, {cells_of(door, frame, top), &tiles});
}

} // namespace jasper::door_picture
