using Jade.Core.Assets.Editors;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Screens.Editors;

/// <summary>The tiles, maps and palettes full screens load: made here, or from palette PNG files.</summary>
public sealed class ScreenGraphicsPanel : AssetPanel
{
   private const string GRAY = "(gray ramp)";
   private const string NO_TILES = "(none)";
   private const string NEW_NAME = "NEW";
   private const int START_ZOOM = 3;
   private const int MAX_ZOOM = 9;
   private const int PICKER_ZOOM = 2;
   private const int LIST_WEIGHT = 1;
   private const int FORM_WEIGHT = 2;
   private const int PREVIEW_WEIGHT = 3;

   private static readonly string[] import_ways =
      ["a screen background (tiles, tilemap, palette)", "sprite frames (tiles in reading order, palette)"];

   private readonly TileForm tile_form;
   private readonly MapForm map_form;
   private readonly PaletteForm palette_form;
   private string? key;
   private string? palette_key;
   private string? tiles_key;
   private bool is_palette_chosen;
   private bool is_tiles_chosen;
   private int bank;
   private int first_tile;
   private int zoom = START_ZOOM;

   /// <summary>Makes the panel.</summary>
   public ScreenGraphicsPanel(AssetsPage page) : base(page)
   {
      tile_form = new TileForm(change, () => attempt(export), refresh);
      map_form = new MapForm(change, refresh);
      palette_form = new PaletteForm(change, refresh, say);
   }

   /// <inheritdoc/>
   public override string id => "screen_graphics";

   /// <inheritdoc/>
   public override string title => "Screen graphics";

   private JsonObject? asset => manifest.graphics().FirstOrDefault(a => a.text("key") == key);

   /// <inheritdoc/>
   protected override Node content()
   {
      if (asset is null)
      {
         show_asset(manifest.graphics().FirstOrDefault()?.text("key"));
      }

      // The first palette and tiles are shown until others are chosen.
      palette_key = chosen_key(ScreenGraphics.PALETTE, palette_key, is_palette_chosen);
      tiles_key = chosen_key(ScreenGraphics.TILES, tiles_key, is_tiles_chosen);
      return new Split(true, list_view(), form(), preview());
   }

   private string? chosen_key(string kind, string? current, bool is_chosen)
   {
      List<string> keys = manifest.graphics_keys(kind);
      return current is not null && keys.Contains(current) || current is null && is_chosen ? current
         : keys.FirstOrDefault();
   }

   private void show_asset(string? shown)
   {
      key = shown;
      tile_form.reset();
   }

   private bool change(string label, Action<Document, string> edits)
   {
      return key is string shown && edit(label, () => edits(manifest, shown));
   }

   // -- the list ----------------------------------------------------------------------------------------------------

   private Column list_view()
   {
      return new Column(
         new Label("Tiles, tilemaps and palettes"),
         new EntryList(manifest.graphics().Select(a =>
            new ListEntry(a.text("key") ?? "", a.text("key") ?? "")).ToList(), key,
                       chosen =>
                       {
                          show_asset(chosen);
                          refresh();
                       }) { key = "assets", weight = 1 },
         new Row(
            new Button("New tiles...", () => attempt(() => add(ScreenGraphics.TILES, ScreenGraphics.new_tiles)))
            {
               tip = "An empty canvas of index 0 to draw shapes on",
            },
            new Button("New tilemap...", () => attempt(() => add(ScreenGraphics.TILEMAP, ScreenGraphics.new_tilemap)))
            {
               tip = "32 x 32 cells of tile 0",
            },
            new Button("New palette...", () => attempt(() => add(ScreenGraphics.PALETTE, ScreenGraphics.new_palette)))
            {
               tip = "A bank of gray ramp colours",
            }) { wraps = true },
         new Row(
            new Button("Import PNG...", () => attempt(import))
            {
               tip = "An indexed PNG becomes tiles (a file beside the manifest), a tilemap and a palette",
            },
            new Button("Rename...", () => attempt(rename)), new Button("Delete", delete)) { wraps = true })
      {
         weight = LIST_WEIGHT,
      };
   }

   private async Task add(string kind, Func<Document, string, string> make)
   {
      if (await ask_name($"New {kind}", "Name:", NEW_NAME) is string name)
      {
         string? added = null;

         if (edit($"New {kind}", () => added = make(manifest, name)))
         {
            show_asset(added);
         }
      }
   }

   private async Task import()
   {
      const string TITLE = "Import indexed PNG";

      if (await host.open_file(new FileQuestion(TITLE, ".png")) is string path &&
          await host.ask_choice(TITLE, "Import as:", import_ways) is int way &&
          await ask_name(TITLE, "Name:", Path.GetFileNameWithoutExtension(path).ToUpperInvariant()) is string name)
      {
         List<string> added = [];

         if (edit("Import screen graphics", () => added = ScreenImages.import(manifest, name, path, way == 0)))
         {
            show_asset(added[0]);
            say($"Imported {string.Join(", ", added)}");
         }
      }
   }

   private async Task export()
   {
      if (asset is not JsonObject tiles || tiles.text("kind") != ScreenGraphics.TILES || key is null)
      {
         return;
      }

      FileQuestion question = new("Export tiles", ".png")
      {
         folder = manifest.folder, name = $"{ScreenGraphics.stem(key).ToLowerInvariant()}.png",
      };

      if (await host.save_file(question) is string path)
      {
         ScreenImages.export(manifest, key, path, palette_key, bank);
         say($"Wrote {path}");
      }
   }

   private async Task rename()
   {
      if (key is string old && await ask_name("Rename", "Key:", old) is string name &&
          edit("Rename asset", () => manifest.rename_asset(old, name)))
      {
         key = name;
      }
   }

   private void delete()
   {
      if (key is string deleted && edit("Delete asset", () => manifest.remove_asset(deleted)))
      {
         show_asset(null);
         refresh();
      }
   }

   // -- the form ----------------------------------------------------------------------------------------------------

   private Column form()
   {
      if (asset is not JsonObject shown)
      {
         return new Column { weight = FORM_WEIGHT };
      }

      AssetReport report = manifest.compile_asset(shown);
      Node fields = shown.text("kind") switch
      {
         ScreenGraphics.TILES => tile_form.view(shown),
         ScreenGraphics.TILEMAP => map_form.view(shown, report.compiled?.tilemaps.FirstOrDefault()),
         _ => palette_form.view(report.compiled?.palettes.FirstOrDefault()),
      };
      return new Column(new Scroll(fields) { weight = 1 },
                        new Label(report.error ?? "", TextStyle.Error) { key = "problem" })
      {
         weight = FORM_WEIGHT,
      };
   }

   // -- the preview -------------------------------------------------------------------------------------------------

   private Column preview()
   {
      string? kind = asset?.text("kind");
      bool is_map = kind == ScreenGraphics.TILEMAP;
      return new Column(
         choice("Palette", ScreenGraphics.PALETTE, GRAY, palette_key,
                chosen => (palette_key, is_palette_chosen) = (chosen, true)),
         new Row(
            new NumberField("Bank", bank, 0, MapEntry.MAX_BANK, n => show_with(() => bank = (int)n))
            {
               enabled = kind == ScreenGraphics.TILES,
            },
            new NumberField("Zoom", zoom, 1, MAX_ZOOM, n => show_with(() => zoom = (int)n))) { wraps = true },
         new Row(
            choice("Tiles", ScreenGraphics.TILES, NO_TILES, tiles_key,
                   chosen => (tiles_key, is_tiles_chosen) = (chosen, true)) with { enabled = is_map },
            new NumberField("First tile", first_tile, 0, MapEntry.MAX_TILE, n => show_with(() => first_tile = (int)n))
            {
               enabled = is_map, tip = "The tile number the tiles' first tile has (where a layer loads them)",
            }) { wraps = true },
         new Scroll(picture()) { weight = 1 }, is_map ? tile_strip() : null) { weight = PREVIEW_WEIGHT };
   }

   private Choice choice(string label, string kind, string none, string? current, Action<string?> choose)
   {
      List<string> options = [none, .. manifest.graphics_keys(kind)];
      return new Choice(label, options, current is null ? 0 : options.IndexOf(current),
                        i => show_with(() => choose(i == 0 ? null : options[i])));
   }

   private void show_with(Action set)
   {
      set();
      refresh();
   }

   private Node picture()
   {
      if (key is null || asset is null)
      {
         return new Label("");
      }

      try
      {
         PixelImage image = ScreenPictures.preview(manifest, key, palette_key, bank, tiles_key, first_tile);
         return show(image, zoom, (manifest.revision, key, palette_key, bank, tiles_key, first_tile), "picture") with
         {
            pointer = input => click(input, clicked),
         };
      }
      catch (DocumentError e)
      {
         return new Label(e.Message, TextStyle.Error) { key = "no picture" };
      }
   }

   /// <summary>The tiles in the order of their numbers, in the painted bank.</summary>
   private Canvas? tile_strip()
   {
      if (manifest.find_asset(tiles_key) is not JsonObject source ||
          manifest.compile_asset(source).compiled?.tiles.FirstOrDefault() is not CompiledTiles tiles)
      {
         return null;
      }

      PixelImage strip = ScreenPictures.sheet(ScreenTiles.decode(tiles), ScreenColors.of(manifest, palette_key),
                                              map_form.bank,
                                              tiles.bpp);
      return show(strip, PICKER_ZOOM, (manifest.revision, tiles_key, palette_key, map_form.bank), "tiles") with
      {
         tip = "Click a tile to paint with it",
         pointer = input => click(input, (x, y) => map_form.pick(
            first_tile + y / Tile.SIZE * ScreenPictures.SHEET_COLUMNS + x / Tile.SIZE)),
      };
   }

   private static void click(PointerInput input, Action<int, int> act)
   {
      if (input is { phase: PointerPhase.Press, is_right: false })
      {
         act(input.x, input.y);
      }
   }

   private void clicked(int x, int y)
   {
      switch (asset?.text("kind"))
      {
         case ScreenGraphics.PALETTE:
            palette_form.choose(y / ScreenPictures.SWATCH * ScreenColors.BANK_SIZE + x / ScreenPictures.SWATCH);
            break;

         case ScreenGraphics.TILEMAP when !asset.ContainsKey("cells"):
            say("This tilemap reads a data file: Turn into cells first to paint it");
            break;

         case ScreenGraphics.TILEMAP:
            map_form.paint(asset, x / Tile.SIZE, y / Tile.SIZE);
            break;
      }
   }
}
