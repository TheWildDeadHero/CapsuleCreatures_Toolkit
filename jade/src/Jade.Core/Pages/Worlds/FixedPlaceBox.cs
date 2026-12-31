using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Tilesets;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>A fixed tileset's place in VRAM, its palette banks and the raw entries of the chosen metatile.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class FixedPlaceBox(TilesetPanel panel)
{
   private const double SWATCH = 26;
   private const int MAX_BANK = 15;
   private static readonly string[] slots = ["top-left", "top-right", "bottom-left", "bottom-right"];

   /// <summary>What it shows.</summary>
   public Node view()
   {
      JsonObject? data = panel.document?.data;
      JsonObject? place = data is null ? null : FixedTilesets.place_of(data);
      IReadOnlyList<string> sheets = data is null ? [] : TilesetEdits.names(data, "sheets");
      return new Scroll(new Column(
         new Row(
            data is not null && place is null
               ? new Button("Make fixed placement", make_fixed)
               {
                  tip = "Turn this (empty) tileset into a fixed-placement one: indexed sheets used as they are, raw " +
                        "tilemap entries, its own palette banks",
               }
               : null,
            new Button("Import indexed sheet...", import)
            {
               enabled = data is not null && (place is not null || sheets.Count == 0),
               tip = "A palette PNG whose pixels are palette indices 0-15 (copied next to the tileset)",
            },
            new Button("Remove last bank", remove_bank)) { wraps = true },
         new Row(place_form(place, sheets), banks(data, place) with { weight = 1 }),
         new Label("Raw entries of the chosen metatile"), entries(data)));
   }

   private Column place_form(JsonObject? place, IReadOnlyList<string> sheets)
   {
      Node number(string label, string key, long lowest, long highest, string tip)
      {
         return new NumberField(label, place?.integer(key, lowest) ?? lowest, lowest, highest,
                                value => set_place(key, (long)value)) { tip = tip, enabled = place is not null };
      }

      return new Column(
         Choice.of("Sheet", sheets, place?.text("sheet"), name => set_place("sheet", name)) with
         {
            enabled = place is not null, tip = "The indexed sheet loaded at the first tile (the tileset's VRAM tiles)",
         },
         number("First tile", "tile", 0, MapFormat.MAX_TILES - 1, "First VRAM tile the tileset's sheet is loaded at"),
         number("Tiles owned", "tiles", 1, MapFormat.MAX_TILES,
                "VRAM tiles the tileset owns (no other tileset of a map may place them)"),
         number("First bank", "palette", 0, MapFormat.MAX_PALETTES - 1,
                "First palette bank the tileset's banks load to"),
         number("Banks owned", "palettes", 0, MapFormat.MAX_PALETTES, "Palette banks the tileset owns"));
   }

   private void set_place(string key, object? value)
   {
      if (panel.document is Document open && FixedTilesets.place_of(open.data) is JsonObject place &&
          !Equals(place.get(key), value))
      {
         panel.edit("Placement", document => FixedTilesets.set_place(document.data, new JsonObject { [key] = value }));
      }
   }

   private void make_fixed()
   {
      string? first = TilesetEdits.names(panel.document!.data, "sheets").FirstOrDefault();
      panel.edit("Make fixed",
                 document => FixedTilesets.set_place(document.data, new JsonObject { ["sheet"] = first }));
   }

   private async void import() => await panel.import_indexed_sheet();

   private void remove_bank()
   {
      if (panel.document is null)
      {
         panel.miss("Remove last bank", "tileset");
      }
      else
      {
         panel.edit("Remove bank", document => FixedTilesets.remove_last_bank(document.data));
      }
   }

   private Table banks(JsonObject? data, JsonObject? place)
   {
      List<List<string>> listed = data is null ? [] : FixedTilesets.bank_colors(data);
      long first = place?.integer("palette", 0) ?? 0;
      int count = Math.Max(listed.Count, (int)(place?.integer("palettes", 0) ?? 0));
      List<TableColumn> columns =
      [
         new TableColumn("Bank"),
         .. Enumerable.Range(0, TilesetCompiler.BANK_COLORS).Select(c => new TableColumn($"{c}") { width = SWATCH }),
      ];
      List<IReadOnlyList<TableCell>> rows = Enumerable.Range(0, count).Select(IReadOnlyList<TableCell> (r) =>
      [
         $"{first + r}",
         .. Enumerable.Range(0, TilesetCompiler.BANK_COLORS).Select(c => r < listed.Count
               ? new TableCell("") { background = listed[r][c], tip = $"bank {first + r} entry {c}: {listed[r][c]}" }
               : new TableCell("-")),
      ]).ToList();
      return new Table(columns, rows)
      {
         key = "banks", enabled = place is not null, select = (row, column) => choose_color(row, column - 1),
         tip = "Palette banks (16 colors each, entry 0 included): click a color to change it; the row after the last " +
               "adds a bank",
      };
   }

   private async void choose_color(int bank, int entry)
   {
      if (entry < 0 || panel.document is not Document open)
      {
         return;
      }

      List<List<string>> listed = FixedTilesets.bank_colors(open.data);
      string color = bank < listed.Count ? listed[bank][entry] : FixedTilesets.BLACK;
      FormPanel form = new(self => new ColorField("Color", color, value =>
      {
         color = value;
         self.refresh();
      }));

      if (await panel.host.show_form($"Bank {bank} entry {entry}", form, "Set"))
      {
         panel.edit("Bank color", document => FixedTilesets.set_bank_color(document.data, bank, entry, color));
      }
   }

   private Table entries(JsonObject? data)
   {
      JsonArray? raw = data is not null && panel.metatile is string name
         ? TilesetEdits.metatile(data, name).array("entries")
         : null;
      List<TableColumn> columns =
      [
         new TableColumn(""), new TableColumn("Tile", CellKind.Text), new TableColumn("H", CellKind.Check),
         new TableColumn("V", CellKind.Check), new TableColumn("Bank", CellKind.Text),
      ];
      List<IReadOnlyList<TableCell>> rows = slots.Select(IReadOnlyList<TableCell> (label, slot) =>
      {
         TileEntry entry = TileEntry.of((int)(raw?.ElementAtOrDefault(slot) as long? ?? 0));
         return [label, $"{entry.tile}", entry.h ? "true" : "false", entry.v ? "true" : "false", $"{entry.bank}"];
      }).ToList();
      return new Table(columns, rows)
      {
         key = "entries", enabled = raw is not null, commit = (row, column, text) => set_entry(raw!, row, column, text),
         tip = "The chosen metatile's tilemap entries: VRAM tile, mirrors and palette bank (any tile of any fixed " +
               "tileset the map loads)",
      };
   }

   private void set_entry(JsonArray raw, int slot, int column, string text)
   {
      TileEntry old = TileEntry.of((int)(long)raw[slot]!);
      int.TryParse(text, out int number);
      TileEntry next = column switch
      {
         1 => old with { tile = Math.Clamp(number, 0, CompiledMap.ENTRY_TILE_MASK) },
         2 => old with { h = text == "true" },
         3 => old with { v = text == "true" },
         _ => old with { bank = Math.Clamp(number, 0, MAX_BANK) },
      };
      string name = panel.metatile!;

      if (next != old)
      {
         panel.edit("Set entry", document => FixedTilesets.set_entry(document.data, name, slot, next.packed));
      }
      else
      {
         panel.refresh();
      }
   }
}
