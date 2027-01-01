/// @file
/// See plan_asset_checks.h.
#include "assets/screens/plans/plan_asset_checks.h"

#include <algorithm>
#include <map>

#include "assets/screens/plans/plan_limits.h"
#include "assets/screens/screen_colors.h"
#include "assets/screens/screen_tiles.h"
#include "text.h"

namespace jasper::plan_asset_checks
{

namespace
{

class AssetChecks
{
public:
   AssetChecks(const ScreenPlan& plan, PlanAssets& assets, const PlanMemory& memory)
      : plan_(plan), assets_(assets), memory_(memory)
   {
   }

   PlanProblems check()
   {
      check_layers();
      check_windows();
      check_memory();
      std::vector<SheetPlace> places = memory_.sheets();
      check_sheets(places);
      check_palettes();
      check_sprites(places);
      return std::move(found_);
   }

private:
   void error(const std::string& where, const std::string& text)
   {
      found_.push_back({true, where, text});
   }

   void warn(const std::string& where, const std::string& text)
   {
      found_.push_back({false, where, text});
   }

   std::string missing(const std::string& key) const
   {
      return message(key, ": ", assets_.problem(key).value_or(""));
   }

   void check_layers()
   {
      std::vector<PlanLayer> layers = plan_.layers();

      for (size_t i = 0; i < layers.size(); i++)
      {
         const PlanLayer& layer = layers[i];
         std::string where = message("layers ", i);
         const CompiledTiles* tiles = assets_.tiles(layer.tiles);

         if (!layer.tiles.empty() && tiles == nullptr)
         {
            error(where, missing(layer.tiles));
         }

         if (tiles != nullptr && tiles->bpp != layer.bpp())
         {
            error(where, message(layer.tiles, " is ", tiles->bpp, "bpp; BG", layer.bg, " takes ", layer.bpp(),
                                 "bpp tiles"));
         }

         const CompiledTilemap* map = assets_.tilemap(layer.tilemap);

         if (!layer.tilemap.empty() && map == nullptr)
         {
            error(where, missing(layer.tilemap));
         }

         if (map != nullptr)
         {
            check_map(where, layer, *map);
         }
      }
   }

   void check_map(const std::string& where, const PlanLayer& layer, const CompiledTilemap& map)
   {
      if (map.is_affine != layer.is_affine)
      {
         error(where, message(layer.tilemap, " is ", map.is_affine ? "an affine" : "a text", " map; BG", layer.bg,
                              " is ", layer.is_affine ? "affine" : "a text", " layer in mode ", plan_.mode()));
      }

      PlanSize cells = layer.cells();
      int room = cells.w * cells.h - layer.tilemap_offset;

      if (static_cast<int>(map.cells.size()) > room)
      {
         warn(where, message(layer.tilemap, " has ", map.cells.size(), " entries; the map has room for ",
                             std::max(room, 0), " from entry ", layer.tilemap_offset, " (the rest is not copied)"));
      }
   }

   void check_windows()
   {
      std::vector<PlanWindow> windows = plan_.windows();

      for (size_t i = 0; i < windows.size(); i++)
      {
         const PlanWindow& window = windows[i];
         auto layer = memory_.layers().find(window.bg);

         if (layer == memory_.layers().end())
         {
            error(message("windows ", i), message("BG", window.bg, " is not in the plan"));
            continue;
         }

         if (PlanSize cells = layer->second.cells(); window.x + window.w > cells.w || window.y + window.h > cells.h)
         {
            error(message("windows ", i),
                  message("it goes past BG", window.bg, "'s ", cells.w, " x ", cells.h, " map"));
         }
      }
   }

   void check_memory()
   {
      std::vector<MemoryRegion> regions = memory_.regions();

      for (const MemoryRegion& region : regions)
      {
         if (region.end > plan_limits::kBytes)
         {
            error(message("BG", region.bg), message(region.owner, " ends at ", address_text(region.end, 1), ", past "
                                                    "background video "
                                                    "memory (", address_text(plan_limits::kBytes, 1), ")"));
         }
      }

      for (size_t i = 0; i < regions.size(); i++)
      {
         for (size_t k = i + 1; k < regions.size(); k++)
         {
            check_overlap(regions[i], regions[k]);
         }
      }
   }

   void check_overlap(const MemoryRegion& first, const MemoryRegion& second)
   {
      bool is_tiles = !first.is_map && !second.is_map;

      // Two layers may load the same tiles to the same place.
      bool is_shared = is_tiles && first.source == second.source && first.start == second.start;

      if (is_shared || first.start >= second.end || second.start >= first.end)
      {
         return;
      }

      std::string where = message("BG", second.bg);

      if (is_tiles)
      {
         warn(where, message(second.owner, " overwrite ", first.owner));
      }
      else
      {
         error(where, message(second.owner, " (", second.span(), ") ", second.is_map ? "is written over" : "overwrite",
                              " ", first.owner, " (", first.span(), ")"));
      }
   }

   void check_sheets(const std::vector<SheetPlace>& places)
   {
      std::map<int, size_t> tags;
      std::vector<PlanSheet> sheets = plan_.sheets();

      for (size_t i = 0; i < sheets.size(); i++)
      {
         const PlanSheet& sheet = sheets[i];
         const SheetPlace& place = places[i];
         std::string where = message("sheets ", i);

         if (auto [first, is_new] = tags.try_emplace(place.tag, i); !is_new)
         {
            error(where, message("tag ", place.tag, " is sheets ", first->second, "'s too"));
         }

         if (!sheet.tiles.empty())
         {
            check_loaded(where, sheet, place);
         }
         else if (sheet.reserve == 0)
         {
            error(where, "neither tiles nor a reserve");
         }

         if (place.count != 0 && place.start < 0)
         {
            error(where, message("its ", place.count, " tiles do not fit in sprite memory after the sheets before it (",
                                 plan_limits::kSpriteTiles, " tiles)"));
         }
      }
   }

   void check_loaded(const std::string& where, const PlanSheet& sheet, const SheetPlace& place)
   {
      if (place.tiles == nullptr)
      {
         error(where, missing(sheet.tiles));
      }
      else if (place.tiles->bpp != screen_tiles::kBpp4)
      {
         error(where, message(sheet.tiles, " is 8bpp; sprite sheets are 4bpp"));
      }

      if (sheet.reserve != 0)
      {
         warn(where, "it loads tiles and reserves some: the reserve is ignored");
      }
   }

   void check_palettes()
   {
      PlanMemory::Banks banks = memory_.sprite_banks();
      std::vector<PlanPalette> palettes = plan_.palettes();

      for (size_t i = 0; i < palettes.size(); i++)
      {
         const PlanPalette& palette = palettes[i];
         std::string where = message("palettes ", i);
         const CompiledPalette* source = assets_.palette(palette.palette);

         if (source == nullptr)
         {
            error(where, message(palette.palette.empty() ? "no palette" : palette.palette, ": ",
                                 assets_.problem(palette.palette).value_or("pick a palette asset")));
            continue;
         }

         int size = static_cast<int>(source->colors.size());
         int have = (size + screen_colors::kBankSize - 1) / screen_colors::kBankSize - palette.from_bank;

         if (have < palette.banks)
         {
            warn(where, message(palette.palette, " has ", std::max(have, 0), " bank(s) from bank ", palette.from_bank,
                                "; ", palette.banks, " are loaded"));
         }

         if (!palette.is_for_sprites && palette.bank + palette.banks > MapEntry::kBanks)
         {
            error(where, message("banks ", palette.bank, "-", palette.bank + palette.banks - 1, ": BG memory has ",
                                 MapEntry::kBanks));
         }

         if (palette.is_for_sprites && !PlanMemory::bank_of(banks, palette.tag))
         {
            error(where, message("no OBJ bank is free for tag ", palette.tag));
         }
      }
   }

   void check_sprites(const std::vector<SheetPlace>& places)
   {
      PlanMemory::Banks banks = memory_.sprite_banks();
      std::vector<PlanSprite> sprites = plan_.sprites();
      int most = plan_.words().max_sprites;

      if (sprites.size() > static_cast<size_t>(most))
      {
         error("sprites", message(sprites.size(), " sprites; a screen has ", most));
      }

      for (size_t i = 0; i < sprites.size(); i++)
      {
         const PlanSprite& sprite = sprites[i];
         std::string where = message("sprites ", i);
         auto place = std::find_if(places.rbegin(), places.rend(),
                                   [&](const SheetPlace& known) { return known.tag == sprite.sheet; });

         if (place == places.rend())
         {
            error(where, message("no sheet has tag ", sprite.sheet));
         }
         else if (sprite.frame + sprite.tiles() > place->count)
         {
            warn(where, message("its frame shows tiles ", sprite.frame, "-", sprite.frame + sprite.tiles() - 1,
                                " of sheet ", place->tag, ", which has ", place->count));
         }

         if (!PlanMemory::bank_of(banks, sprite.palette_tag))
         {
            error(where, message("no OBJ palette has tag ", sprite.palette_tag));
         }
      }
   }

   const ScreenPlan& plan_;
   PlanAssets& assets_;
   const PlanMemory& memory_;
   PlanProblems found_;
};

} // namespace

PlanProblems check(const ScreenPlan& plan, PlanAssets& assets, const PlanMemory& memory)
{
   return AssetChecks(plan, assets, memory).check();
}

} // namespace jasper::plan_asset_checks
