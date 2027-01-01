/// @file
/// See plan_memory.h.
#include "assets/screens/plans/plan_memory.h"

#include <algorithm>
#include <climits>
#include <cstdio>

#include "assets/screens/plans/plan_limits.h"
#include "assets/screens/screen_tiles.h"
#include "compilers/assets/screen_asset_compiler.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Letters of the longest number written, with room to spare.
constexpr size_t kNumberRoom = 24;

constexpr int kSpriteTileBytes = static_cast<int>(screen_assets::kTileBytes4bpp);

/// A text filled up with spaces.
std::string padded(const std::string& text, size_t width)
{
   return text.size() < width ? text + std::string(width - text.size(), ' ') : text;
}

/// Copies bytes into a memory as far as they fit.
void write(PlanMemory::Bytes& memory, int64_t at, std::span<const uint8_t> bytes)
{
   auto size = static_cast<int64_t>(memory.size());

   if (at >= 0 && at < size)
   {
      auto fitting = static_cast<size_t>(std::min(static_cast<int64_t>(bytes.size()), size - at));
      std::ranges::copy(bytes.first(fitting), memory.begin() + at);
   }
}

} // namespace

std::string address_text(int64_t address, int digits)
{
   std::array<char, kNumberRoom> text{};
   std::snprintf(text.data(), text.size(), "0x%0*llX", digits, static_cast<unsigned long long>(address));
   return text.data();
}

std::string MemoryRegion::span() const
{
   return message(address_text(start), "-", address_text(end - 1));
}

PlanMemory::PlanMemory(const ScreenPlan& plan, PlanAssets& assets, bool is_later)
   : plan_(plan), assets_(assets), layers_(plan.active_layers(is_later)), windows_(plan.windows())
{
}

const std::map<int, PlanLayer>& PlanMemory::layers() const
{
   return layers_;
}

std::vector<MemoryRegion> PlanMemory::regions() const
{
   std::vector<MemoryRegion> found;

   for (const auto& [bg, layer] : layers_)
   {
      int64_t block = static_cast<int64_t>(layer.char_block) * plan_limits::kCharBlockBytes;
      int64_t tile_bytes = layer.tile_bytes();

      if (const CompiledTiles* tiles = assets_.tiles(layer.tiles))
      {
         int64_t start = block + (layer.first_tile + layer.tiles_offset) * tile_bytes;
         found.push_back({message("BG", bg, " tiles (", layer.tiles, ")"), false, start,
                          start + static_cast<int64_t>(tiles->count) * tile_bytes, bg, layer.tiles});
      }

      for (const PlanWindow& window : windows_)
      {
         if (window.bg == bg)
         {
            int64_t start = block + window.first_tile * tile_bytes;
            found.push_back({message("window ", window.name, " tiles (BG", bg, ")"), false, start,
                             start + window.tiles() * tile_bytes, bg, "window:" + window.name});
         }
      }

      int64_t map = static_cast<int64_t>(layer.screen_block) * plan_limits::kScreenBlockBytes;
      found.push_back({message("BG", bg, " map"), true, map, map + layer.map_bytes(), bg, message("map", bg)});
   }

   return found;
}

std::vector<SheetPlace> PlanMemory::sheets() const
{
   std::vector<bool> used(plan_limits::kSpriteTiles);
   std::vector<SheetPlace> places;

   for (const PlanSheet& sheet : plan_.sheets())
   {
      const CompiledTiles* tiles = assets_.tiles(sheet.tiles);
      int count = tiles != nullptr ? static_cast<int>(tiles->count) : sheet.reserve;
      auto gap = count > 0 ? std::search_n(used.begin(), used.end(), count, false) : used.end();

      if (gap != used.end())
      {
         std::fill_n(gap, count, true);
      }

      int start = gap != used.end() ? static_cast<int>(gap - used.begin()) : -1;
      places.push_back({sheet.tag, start, count, tiles});
   }

   return places;
}

PlanMemory::Banks PlanMemory::sprite_banks() const
{
   Banks banks;

   for (const PlanPalette& palette : plan_.palettes())
   {
      if (palette.is_for_sprites && banks.size() < MapEntry::kBanks && !bank_of(banks, palette.tag))
      {
         banks.emplace_back(palette.tag, static_cast<int>(banks.size()));
      }
   }

   return banks;
}

std::optional<int> PlanMemory::bank_of(const Banks& banks, int tag)
{
   auto found = std::ranges::find(banks, tag, &Banks::value_type::first);
   return found != banks.end() ? std::optional(found->second) : std::nullopt;
}

std::pair<PlanMemory::Colors, PlanMemory::Colors> PlanMemory::palettes() const
{
   std::pair<Colors, Colors> colors{};
   Banks banks = sprite_banks();

   for (const PlanPalette& palette : plan_.palettes())
   {
      std::optional<int> bank = palette.is_for_sprites ? bank_of(banks, palette.tag) : palette.bank;
      const CompiledPalette* source = assets_.palette(palette.palette);

      if (!bank || *bank < 0 || source == nullptr)
      {
         continue;
      }

      Colors& target = palette.is_for_sprites ? colors.second : colors.first;
      int first = *bank * screen_colors::kBankSize;
      int skipped = palette.from_bank * screen_colors::kBankSize;
      int count = std::min(palette.banks * screen_colors::kBankSize, static_cast<int>(source->colors.size()) - skipped);

      for (int i = 0; i < count && first + i < static_cast<int>(target.size()); i++)
      {
         target.at(static_cast<size_t>(first + i)) = source->colors.at(static_cast<size_t>(skipped + i));
      }
   }

   return colors;
}

PlanMemory::Bytes PlanMemory::backgrounds() const
{
   Bytes memory(plan_limits::kBytes);

   for (const auto& [bg, layer] : layers_)
   {
      write_tiles(memory, layer);
   }

   // The maps come after all tiles, as a screen's setup loads them.
   for (const auto& [bg, layer] : layers_)
   {
      write_map(memory, layer);
   }

   return memory;
}

PlanMemory::Bytes PlanMemory::sprite_tiles(const std::vector<SheetPlace>& places) const
{
   Bytes memory(static_cast<size_t>(plan_limits::kSpriteTiles * kSpriteTileBytes));

   for (const SheetPlace& place : places)
   {
      if (place.start >= 0 && place.tiles != nullptr && place.tiles->bpp == screen_tiles::kBpp4)
      {
         write(memory, place.start * kSpriteTileBytes, screen_tiles::bytes_of(place.tiles->words));
      }
   }

   return memory;
}

std::vector<std::string> PlanMemory::lines() const
{
   constexpr size_t kBlocksWidth = 20;
   std::vector<std::string> made;
   std::vector<MemoryRegion> sorted = regions();
   std::ranges::stable_sort(sorted, {}, [](const MemoryRegion& region) { return std::pair(region.start, region.end); });

   for (const MemoryRegion& region : sorted)
   {
      std::array<char, kNumberRoom> size{};
      std::snprintf(size.data(), size.size(), "%6lld", static_cast<long long>(region.end - region.start));
      std::string blocks = region.is_map
                              ? message("screen blocks ", region.start / plan_limits::kScreenBlockBytes, "-",
                                        (region.end - 1) / plan_limits::kScreenBlockBytes)
                              : message("char block ", region.start / plan_limits::kCharBlockBytes);
      made.push_back(
         message(region.span(), "  ", size.data(), " B  ", padded(blocks, kBlocksWidth), " ", region.owner));
   }

   for (const SheetPlace& place : sheets())
   {
      if (place.start >= 0)
      {
         made.push_back(message("OBJ tiles ", place.start, "-", place.start + place.count - 1, "  sheet tag ",
                                place.tag, place.tiles == nullptr ? " (reserved)" : " (loaded)"));
      }
   }

   for (const auto& [tag, bank] : sprite_banks())
   {
      made.push_back(message("OBJ bank ", bank, "  palette tag ", tag));
   }

   return made;
}

void PlanMemory::write_tiles(Bytes& memory, const PlanLayer& layer) const
{
   constexpr int kNibbleBits = 4;
   int64_t block = static_cast<int64_t>(layer.char_block) * plan_limits::kCharBlockBytes;
   int64_t tile_bytes = layer.tile_bytes();

   if (const CompiledTiles* tiles = assets_.tiles(layer.tiles))
   {
      write(memory, block + (layer.first_tile + layer.tiles_offset) * tile_bytes, screen_tiles::bytes_of(tiles->words));
   }

   for (const PlanWindow& window : windows_)
   {
      if (window.bg == layer.bg)
      {
         int64_t count = std::clamp<int64_t>(window.tiles() * tile_bytes, 0, plan_limits::kBytes);
         int fill = layer.is_8bpp() ? window.fill : window.fill | window.fill << kNibbleBits;
         write(memory, block + window.first_tile * tile_bytes,
               Bytes(static_cast<size_t>(count), static_cast<uint8_t>(fill)));
      }
   }
}

void PlanMemory::write_map(Bytes& memory, const PlanLayer& layer) const
{
   int64_t start = static_cast<int64_t>(layer.screen_block) * plan_limits::kScreenBlockBytes;
   int entry_bytes = layer.is_affine ? 1 : plan_limits::kEntryBytes;
   auto write_entry = [&](int64_t cell, int entry)
   {
      std::array<uint8_t, plan_limits::kEntryBytes> bytes = {static_cast<uint8_t>(entry),
                                                             static_cast<uint8_t>(entry >> CHAR_BIT)};
      write(memory, start + cell * entry_bytes, std::span(bytes).first(static_cast<size_t>(entry_bytes)));
   };

   if (const CompiledTilemap* map = assets_.tilemap(layer.tilemap))
   {
      int room = std::max(0, layer.map_bytes() / entry_bytes - layer.tilemap_offset);

      for (int i = 0; i < std::min(room, static_cast<int>(map->cells.size())); i++)
      {
         write_entry(layer.tilemap_offset + i, map->cells[static_cast<size_t>(i)]);
      }
   }

   for (const PlanWindow& window : windows_)
   {
      // No window the engine opens has more cells than this.
      int64_t count = window.bg == layer.bg ? std::min<int64_t>(window.tiles(), plan_limits::kBytes) : 0;

      for (int i = 0; i < count; i++)
      {
         MapEntry entry = {(window.first_tile + i) & MapEntry::kMaxTile,
                           std::clamp(window.palette, 0, MapEntry::kMaxBank)};
         write_entry(layer.cell_at(window.x + i % window.w, window.y + i / window.w), entry.number());
      }
   }
}

} // namespace jasper
