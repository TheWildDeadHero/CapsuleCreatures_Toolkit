using Jade.Core.Compilers;
using Jade.Core.Drawing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Tilesets;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>Tiles picked on a sheet.</summary>
/// <param name="sheet">The sheet.</param>
/// <param name="index">The top-left tile.</param>
/// <param name="w">Tiles across.</param>
/// <param name="h">Tiles down.</param>
public sealed record PickedTiles(string sheet, int index, int w, int h)
{
   /// <summary>The text that is carried when they are dragged.</summary>
   public string text(string tileset)
   {
      return JsonText.format_flat(new JsonObject
      {
         ["tileset"] = tileset, ["sheet"] = sheet, ["index"] = (long)index, ["w"] = (long)w, ["h"] = (long)h,
      });
   }

   /// <summary>Reads a carried text; null when it holds no tiles of a tileset.</summary>
   public static PickedTiles? parse(string carried, string? tileset)
   {
      try
      {
         return JsonText.parse(carried) is JsonObject given && given.text("tileset") == tileset &&
                given.text("sheet") is string sheet
            ? new PickedTiles(sheet, (int)given.integer("index", 0), (int)given.integer("w", 1),
                              (int)given.integer("h", 1))
            : null;
      }
      catch (System.Text.Json.JsonException)
      {
         return null;
      }
   }
}

/// <summary>The enlarged metatile that tiles are put on.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class MetatileMaker(TilesetPanel panel)
{
   private const int ZOOM = 8;
   private const int TILE = Tile.SIZE * ZOOM;
   private const int SIZE = TILE * TileText.SIDE + 1;
   private const int CLEARING = 170;
   private static readonly (byte, byte, byte) line_color = (30, 30, 36);
   private static readonly (byte, byte, byte) mark_color = (255, 255, 255);

   private readonly List<int> stroke = [];
   private bool is_clearing;
   private int? hover;

   /// <summary>The control.</summary>
   /// <param name="revision">What the pictures depend on.</param>
   public Canvas view(string revision)
   {
      string marks = string.Join(',', stroke);
      return new Canvas(SIZE, SIZE, (revision, panel.metatile, panel.picked, marks, is_clearing, hover), paint)
      {
         key = "maker", pointer = point, press_key = press, drop = (carried, x, y) => drop(carried, x, y),
         tip = "Drag tiles here from the sheet, or click to stamp the picked tiles. Right click clears a tile; H / V " +
               "mirror the tile under the mouse.",
      };
   }

   private static int? slot_at(int x, int y)
   {
      return x >= 0 && y >= 0 && x < SIZE - 1 && y < SIZE - 1 ? y / TILE * TileText.SIDE + x / TILE : null;
   }

   private static CellArea area_of(int slot)
   {
      return new CellArea(slot % TileText.SIDE * TILE, slot / TileText.SIDE * TILE, TILE + 1, TILE + 1);
   }

   private PixelImage paint()
   {
      PixelImage image = new(SIZE, SIZE);

      for (int slot = 0; slot < MapFormat.METATILE_TILES; slot++)
      {
         CellArea area = area_of(slot);

         if (picture(slot) is PixelImage drawn)
         {
            image.draw(drawn.enlarged(ZOOM), area.x, area.y);
         }

         if (is_clearing && stroke.Contains(slot))
         {
            image.fill(area, line_color, CLEARING);
         }

         image.outline(area, line_color);
      }

      foreach (int slot in stroke.Count > 0 ? stroke : hover is int over ? footprint(over) : [])
      {
         CellArea area = area_of(slot);
         image.outline(area, mark_color);
         image.outline(new CellArea(area.x + 1, area.y + 1, area.w - 2, area.h - 2), mark_color);
      }

      return image;
   }

   /// <summary>The slots the picked tiles would cover.</summary>
   private List<int> footprint(int slot)
   {
      string[][] rows = Enumerable.Repeat(Enumerable.Repeat("", panel.picked?.w ?? 1).ToArray(),
                                          panel.picked?.h ?? 1).ToArray();
      return TilesetEdits.covered(slot, rows).Select(covered => covered.slot).ToList();
   }

   private PixelImage? picture(int slot)
   {
      if (panel.document is not { } document || panel.metatile is not string name || panel.compiled is not Tileset made)
      {
         return null;
      }

      JsonObject metatile = TilesetEdits.metatile(document.data, name);
      PixelImage image = new(Tile.SIZE, Tile.SIZE);

      if (metatile.array("entries")?.ElementAtOrDefault(slot) is long entry)
      {
         // A raw entry may show a tile another tileset of the map places.
         panel.draw_entry(image, (int)entry);
         return image;
      }

      if (TileText.parse(metatile.array("tiles")?.ElementAtOrDefault(slot) as string) is not TileRef tile ||
          !made.sheets.TryGetValue(tile.sheet, out Sheet? sheet) || tile.index >= sheet.tile_count)
      {
         return null;
      }

      SheetPictures.draw(image, 0, 0, sheet.tile(tile.index, tile.sheet),
                         SheetPictures.colors(made, tile.sheet, panel.bank), tile.flips);
      return image;
   }

   private void point(PointerInput input)
   {
      int? slot = slot_at(input.x, input.y);

      switch (input.phase)
      {
         case PointerPhase.Press when slot is int first:
            if (!input.is_right && panel.picked is null)
            {
               panel.tell("Pick a tile on the sheet first (or drag tiles here from it)");
               return;
            }

            stroke.Clear();
            stroke.Add(first);
            is_clearing = input.is_right;
            break;

         case PointerPhase.Move:
            if (hover == slot)
            {
               return;
            }

            hover = slot;

            if (stroke.Count > 0 && slot is int next && !stroke.Contains(next))
            {
               stroke.Add(next);
            }

            break;

         case PointerPhase.Release:
            finish();
            return;

         case PointerPhase.Leave:
            hover = null;
            break;

         default:
            return;
      }

      panel.refresh();
   }

   private void finish()
   {
      List<int> slots = stroke.Order().ToList();
      stroke.Clear();
      bool clears = is_clearing;
      is_clearing = false;

      if (slots.Count > 0)
      {
         put(slots, clears);
      }

      panel.refresh();
   }

   /// <summary>Stamps the picked tiles on some slots, or clears them.</summary>
   private void put(List<int> slots, bool clears)
   {
      if (clears)
      {
         if (panel.metatile is not null)
         {
            panel.put("Clear tile", slots, [[null]]);
         }
      }
      else if (panel.rows_of(panel.picked) is string?[][] rows)
      {
         panel.put("Set tile", slots, rows);
      }
      else
      {
         panel.tell("Pick a tile on the sheet first.");
      }
   }

   private bool press(string key)
   {
      if (key is not ("H" or "V") || hover is not int slot)
      {
         return false;
      }

      panel.flip(slot, key == "H");
      return true;
   }

   private void drop(string carried, int x, int y)
   {
      if (slot_at(x, y) is int slot)
      {
         panel.drop(carried, slot);
      }
   }
}
