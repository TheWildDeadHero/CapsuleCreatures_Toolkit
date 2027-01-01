using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Screens.Editors;

/// <summary>The fields of a map and the brush it is painted with.</summary>
/// <param name="edit">Changes the asset.</param>
/// <param name="refresh">Shows the panel again.</param>
internal sealed class MapForm(GraphicsEdit edit, Action refresh)
{
   private const int MAX_ROWS = 256;
   private const int MAX_BRUSH = ScreenGraphics.ROW_CELLS * 2;

   private MapEntry brush;
   private (int w, int h) area = (1, 1);
   private int step;

   /// <summary>The palette bank painted with.</summary>
   public int bank => brush.bank;

   /// <summary>The form.</summary>
   /// <param name="asset">The map.</param>
   /// <param name="compiled">What it compiled to, or null.</param>
   public Node view(JsonObject asset, CompiledTilemap? compiled)
   {
      bool is_file = asset.ContainsKey("data");
      bool is_affine = PythonValues.is_true(asset.get("affine"));
      int columns = ScreenGraphics.columns_of(asset);
      int count = is_file ? compiled?.cells.Count ?? 0 : asset.array("cells")?.Count ?? 0;
      int entry = entry_of(asset);
      return new Column(
         new Row(
            new Label($"Source: {(is_file ? $"data file {asset.text("data")}" : "cells in the manifest")}")
            {
               key = "source", weight = 1,
            },
            new Button("Turn into cells", () => edit("Tilemap to cells", ScreenGraphics.to_cells))
            {
               enabled = is_file && compiled is not null,
               tip = "Copy the file's entries into the manifest, so they can be painted (the file stays)",
            }),
         new NumberField("Columns", columns, 1, byte.MaxValue,
                         n => set("columns", (int)n == ScreenGraphics.ROW_CELLS ? null : (long)n)),
         new NumberField("Rows", Math.Max(1, (count + columns - 1) / columns), 1, MAX_ROWS,
                         n => edit("Tilemap rows", (manifest, key) => ScreenGraphics.set_rows(manifest, key, (int)n)))
         {
            enabled = !is_file,
         },
         new Check("affine (one tile byte a cell, 8bpp tiles)", is_affine, on => set("affine", on ? true : null)),
         new Row(
            new NumberField("Paint: tile", brush.tile, 0, MapEntry.MAX_TILE, n => use(brush with { tile = (int)n })),
            new NumberField("bank", brush.bank, 0, MapEntry.MAX_BANK, n => use(brush with { bank = (int)n })),
            new Check("h-flip", brush.is_flipped_h, on => use(brush with { is_flipped_h = on })),
            new Check("v-flip", brush.is_flipped_v, on => use(brush with { is_flipped_v = on }))) { wraps = true },
         new Row(
            new NumberField("Rectangle", area.w, 1, MAX_BRUSH, n => resize((int)n, area.h, step)),
            new NumberField("x", area.h, 1, MAX_BRUSH, n => resize(area.w, (int)n, step)),
            new NumberField("cells, tile step", step, 0, MapEntry.MAX_TILE, n => resize(area.w, area.h, (int)n))
            {
               tip = "0: the same tile everywhere; 1: a run of tiles, cell by cell, row by row",
            }) { wraps = true },
         new Label($"Entry: {MapEntry.text_of(entry, is_affine)} (0x{entry:X4})") { key = "entry" },
         new Label("Click a cell of the preview to paint the entry there; click the tiles strip to pick a tile.",
                   TextStyle.Muted));
   }

   /// <summary>Takes a tile to paint with.</summary>
   public void pick(int tile) => use(brush with { tile = Math.Clamp(tile, 0, MapEntry.MAX_TILE) });

   /// <summary>Paints the brush's rectangle from a cell on, as far as the map goes.</summary>
   public void paint(JsonObject asset, int x, int y)
   {
      int columns = ScreenGraphics.columns_of(asset);
      int rows = ((asset.array("cells")?.Count ?? 0) + columns - 1) / columns;
      (int w, int h) = (Math.Min(area.w, columns - x), Math.Min(area.h, rows - y));
      int entry = entry_of(asset);
      edit("Paint tilemap", (manifest, key) => ScreenGraphics.paint(manifest, key, x, y, entry, w, h, step));
   }

   private int entry_of(JsonObject asset)
   {
      return PythonValues.is_true(asset.get("affine")) ? brush.tile & MapEntry.MAX_AFFINE_TILE : brush.number;
   }

   private bool set(string name, object? value)
   {
      return edit($"Set {name}", (manifest, key) => ScreenGraphics.set_fields(manifest, key, (name, value)));
   }

   private void use(MapEntry chosen)
   {
      brush = chosen;
      refresh();
   }

   private void resize(int w, int h, int step)
   {
      (area, this.step) = ((w, h), step);
      refresh();
   }
}
