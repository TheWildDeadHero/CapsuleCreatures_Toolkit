using Jade.Core.Compilers.Assets;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>Checks a plan against the assets it names and the memory they need.</summary>
/// <param name="plan">The plan.</param>
/// <param name="assets">Its assets.</param>
/// <param name="memory">Where they go.</param>
internal sealed class PlanAssetChecks(ScreenPlan plan, PlanAssets assets, PlanMemory memory)
{
   private readonly List<PlanProblem> found = [];

   /// <summary>What is wrong.</summary>
   public List<PlanProblem> check()
   {
      check_layers();
      check_windows();
      check_memory(memory.regions());
      List<SheetPlace> places = memory.sheets();
      check_sheets(places);
      check_palettes();
      check_sprites(places);
      return found;
   }

   private void error(string where, string message) => found.Add(new PlanProblem(true, where, message));

   private void warn(string where, string message) => found.Add(new PlanProblem(false, where, message));

   private void check_layers()
   {
      foreach ((int i, PlanLayer layer) in plan.layers.Index())
      {
         string where = $"layers {i}";
         CompiledTiles? tiles = assets.tiles(layer.tiles);

         if (layer.tiles.Length > 0 && tiles is null)
         {
            error(where, $"{layer.tiles}: {assets.problem(layer.tiles)}");
         }

         if (tiles is not null && tiles.bpp != layer.bpp)
         {
            error(where, $"{layer.tiles} is {tiles.bpp}bpp; BG{layer.bg} takes {layer.bpp}bpp tiles");
         }

         CompiledTilemap? map = assets.tilemap(layer.tilemap);

         if (layer.tilemap.Length > 0 && map is null)
         {
            error(where, $"{layer.tilemap}: {assets.problem(layer.tilemap)}");
         }

         if (map is not null)
         {
            check_map(where, layer, map);
         }
      }
   }

   private void check_map(string where, PlanLayer layer, CompiledTilemap map)
   {
      if (map.is_affine != layer.is_affine)
      {
         error(where, $"{layer.tilemap} is {(map.is_affine ? "an affine" : "a text")} map; BG{layer.bg} is " +
                      $"{(layer.is_affine ? "affine" : "a text")} layer in mode {plan.mode}");
      }

      int room = layer.cells.w * layer.cells.h - layer.tilemap_offset;

      if (map.cells.Count > room)
      {
         warn(where, $"{layer.tilemap} has {map.cells.Count} entries; the map has room for {Math.Max(room, 0)} from entry " +
                     $"{layer.tilemap_offset} (the rest is not copied)");
      }
   }

   private void check_windows()
   {
      foreach ((int i, PlanWindow window) in plan.windows.Index())
      {
         if (!memory.layers.TryGetValue(window.bg, out PlanLayer? layer))
         {
            error($"windows {i}", $"BG{window.bg} is not in the plan");
         }
         else if (window.x + window.w > layer.cells.w || window.y + window.h > layer.cells.h)
         {
            error($"windows {i}", $"it goes past BG{window.bg}'s {layer.cells.w} x {layer.cells.h} map");
         }
      }
   }

   private void check_memory(List<MemoryRegion> regions)
   {
      foreach (MemoryRegion region in regions.Where(r => r.end > PlanMemory.BYTES))
      {
         error($"BG{region.bg}", $"{region.owner} ends at 0x{region.end:X}, past background video memory " +
                                 $"(0x{PlanMemory.BYTES:X})");
      }

      foreach ((int i, MemoryRegion first) in regions.Index())
      {
         foreach (MemoryRegion second in regions.Skip(i + 1))
         {
            bool is_tiles = !first.is_map && !second.is_map;

            // Two layers may load the same tiles to the same place.
            if (first.start < second.end && second.start < first.end &&
                !(is_tiles && first.source == second.source && first.start == second.start))
            {
               report_overlap(first, second, is_tiles);
            }
         }
      }
   }

   private void report_overlap(MemoryRegion first, MemoryRegion second, bool is_tiles)
   {
      string where = $"BG{second.bg}";

      if (is_tiles)
      {
         warn(where, $"{second.owner} overwrite {first.owner}");
      }
      else
      {
         error(where, $"{second.owner} ({second.span}) {(second.is_map ? "is written over" : "overwrite")} {first.owner} " +
                      $"({first.span})");
      }
   }

   private void check_sheets(List<SheetPlace> places)
   {
      Dictionary<int, int> tags = [];

      foreach ((int i, (PlanSheet sheet, SheetPlace place)) in plan.sheets.Zip(places).Index())
      {
         string where = $"sheets {i}";

         if (!tags.TryAdd(place.tag, i))
         {
            error(where, $"tag {place.tag} is sheets {tags[place.tag]}'s too");
         }

         if (sheet.tiles.Length > 0)
         {
            if (place.tiles is null)
            {
               error(where, $"{sheet.tiles}: {assets.problem(sheet.tiles)}");
            }
            else if (place.tiles.bpp != ScreenTiles.BPP_4)
            {
               error(where, $"{sheet.tiles} is 8bpp; sprite sheets are 4bpp");
            }

            if (sheet.reserve != 0)
            {
               warn(where, "it loads tiles and reserves some: the reserve is ignored");
            }
         }
         else if (sheet.reserve == 0)
         {
            error(where, "neither tiles nor a reserve");
         }

         if (place.count != 0 && place.start < 0)
         {
            error(where, $"its {place.count} tiles do not fit in sprite memory after the sheets before it " +
                         $"({PlanMemory.SPRITE_TILES} tiles)");
         }
      }
   }

   private void check_palettes()
   {
      OrderedDictionary<int, int> banks = memory.sprite_banks();

      foreach ((int i, PlanPalette palette) in plan.palettes.Index())
      {
         string where = $"palettes {i}";

         if (assets.palette(palette.palette) is not CompiledPalette source)
         {
            error(where, $"{(palette.palette.Length > 0 ? palette.palette : "no palette")}: " +
                         $"{assets.problem(palette.palette) ?? "pick a palette asset"}");
            continue;
         }

         int have = (source.colors.Count + ScreenColors.BANK_SIZE - 1) / ScreenColors.BANK_SIZE - palette.from_bank;

         if (have < palette.banks)
         {
            warn(where, $"{palette.palette} has {Math.Max(have, 0)} bank(s) from bank {palette.from_bank}; {palette.banks} " +
                        "are loaded");
         }

         if (!palette.is_for_sprites && palette.bank + palette.banks > MapEntry.BANKS)
         {
            error(where, $"banks {palette.bank}-{palette.bank + palette.banks - 1}: BG memory has {MapEntry.BANKS}");
         }

         if (palette.is_for_sprites && !banks.ContainsKey(palette.tag))
         {
            error(where, $"no OBJ bank is free for tag {palette.tag}");
         }
      }
   }

   private void check_sprites(List<SheetPlace> places)
   {
      OrderedDictionary<int, int> banks = memory.sprite_banks();

      if (plan.sprites.Count > PlanWords.max_sprites)
      {
         error("sprites", $"{plan.sprites.Count} sprites; a screen has {PlanWords.max_sprites}");
      }

      foreach ((int i, PlanSprite sprite) in plan.sprites.Index())
      {
         string where = $"sprites {i}";

         if (places.LastOrDefault(p => p.tag == sprite.sheet) is not SheetPlace place)
         {
            error(where, $"no sheet has tag {sprite.sheet}");
         }
         else if (sprite.frame + sprite.tiles > place.count)
         {
            warn(where, $"its frame shows tiles {sprite.frame}-{sprite.frame + sprite.tiles - 1} of sheet {place.tag}, which " +
                        $"has {place.count}");
         }

         if (!banks.ContainsKey(sprite.palette_tag))
         {
            error(where, $"no OBJ palette has tag {sprite.palette_tag}");
         }
      }
   }
}
