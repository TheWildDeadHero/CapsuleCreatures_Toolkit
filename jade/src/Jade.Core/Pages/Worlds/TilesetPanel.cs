using Jade.Core.Assets.Images;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Drawing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Tilesets;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Tileset tab: sheets, metatiles, fixed placement and tile animations of the world's tilesets.</summary>
public sealed class TilesetPanel : WorldPanel
{
   private const double LISTS_WIDTH = 210;
   private const double METATILES_WIDTH = 330;
   private const double SHEET_WEIGHT = 5;
   private const double FORMAT_WEIGHT = 3;
   private const int SHEET_ZOOM = 3;
   private const int GRID_COLUMNS = 8;
   private const int GRID_ZOOM = 2;
   private const int PREVIEW_ZOOM = 2;
   private const string DEFAULT_KEY = "#ff00ff";
   private const string NEW_NAME = "metatile";
   private const string FIXED_TAB = "fixed";
   private const string ANIMATIONS_TAB = "animations";
   private static readonly (byte, byte, byte) pick_color = (255, 255, 255);

   private readonly FixedPlaceBox fixed_box;
   private readonly AnimationBox animation_box;
   private readonly MetatileMaker maker;
   private readonly PictureGrid grid = new(MetatileAtlas.METATILE, GRID_COLUMNS);
   private string format_tab = FIXED_TAB;
   private string? tileset_name;
   private bool is_picking_color;
   private Cell? pick_start;

   /// <summary>Creates the panel.</summary>
   public TilesetPanel(WorldPage page) : base(page)
   {
      fixed_box = new FixedPlaceBox(this);
      animation_box = new AnimationBox(this);
      maker = new MetatileMaker(this);
   }

   /// <inheritdoc/>
   public override string id => "tileset";

   /// <inheritdoc/>
   public override string title => "Tileset";

   /// <inheritdoc/>
   public override Document? undo_document => document;

   /// <summary>The tileset shown, or null.</summary>
   public string? tileset
   {
      get => world?.tileset_names.Contains(tileset_name ?? "") == true ? tileset_name
                                                                       : world?.tileset_names.FirstOrDefault();
      set
      {
         if (tileset_name != value)
         {
            tileset_name = value;
            (sheet_name, metatile_name, picked) = (null, null, null);
         }

         refresh();
      }
   }

   /// <summary>The tileset's document, or null.</summary>
   public Document? document => tileset is string name && world!.file.data.child("tilesets")?.text(name) is not null
      ? world.tileset(name)
      : null;

   /// <summary>The tileset compiled, or null.</summary>
   internal Tileset? compiled => tileset is string name ? world!.compiled_tileset(name).value : null;

   /// <summary>The sheet shown, or null.</summary>
   public string? sheet
   {
      get
      {
         List<string> names = document is null ? [] : TilesetEdits.names(document.data, "sheets");
         return sheet_name is not null && names.Contains(sheet_name) ? sheet_name : names.FirstOrDefault();
      }
      set
      {
         (sheet_name, picked) = (value, null);
         refresh();
      }
   }

   /// <summary>The metatile being made, or null.</summary>
   public string? metatile
   {
      get
      {
         List<string> names = document is null ? [] : TilesetEdits.names(document.data, "metatiles");
         return is_new_metatile ? null
            : metatile_name is not null && names.Contains(metatile_name) ? metatile_name : names.FirstOrDefault();
      }
      set
      {
         metatile_name = value;
         refresh();
      }
   }

   /// <summary>The tiles picked on the sheet, or null.</summary>
   public PickedTiles? picked { get; private set; }

   /// <summary>Whether tiles are put down mirrored left to right.</summary>
   public bool flip_h { get; private set; }

   /// <summary>Whether tiles are put down mirrored top to bottom.</summary>
   public bool flip_v { get; private set; }

   /// <summary>The palette bank a fixed tileset's sheet is shown in.</summary>
   public int bank
   {
      get
      {
         int first = compiled?.place?.palette ?? 0;
         int last = first + Math.Max(0, (compiled?.place?.palettes ?? 1) - 1);
         return Math.Clamp(chosen_bank, first, last);
      }
   }

   private string? sheet_name;
   private string? metatile_name;
   private bool is_new_metatile;
   private int chosen_bank;

   private Compiled<CompiledMap> preview => tileset is string name && compiled is not null
      ? world!.compiled_preview(name, world.companions(name))
      : new Compiled<CompiledMap>(null, null);

   private string revision => tileset is string name ? $"{world!.tileset_key(name)}|{world.file.revision}|{bank}" : "";

   /// <inheritdoc/>
   public override void stop() => animation_box.stop();

   // -- what is shown ---------------------------------------------------------------------------------------------

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      return new Split(true, lists(open) with { width = LISTS_WIDTH }, sheet_side(open) with { weight = 1 },
                       metatile_side() with { width = METATILES_WIDTH });
   }

   private static EntryList names(string key, IEnumerable<string> names, string? selected, Action<string> select)
   {
      return new EntryList(names.Select(n => new ListEntry(n, n)).ToList(), selected, select)
      {
         key = key, weight = 1,
      };
   }

   private Column lists(World open)
   {
      IReadOnlyList<string> sheets = document is null ? [] : TilesetEdits.names(document.data, "sheets");
      return new Column(
         new Label("Tilesets"), names("tilesets", open.tileset_names, tileset, name => tileset = name),
         new Button("New tileset...", () => attempt(new_tileset)), new Label("Sheets"),
         names("sheets", sheets, sheet, name => sheet = name),
         new Button("Import sheet image...", () => attempt(import_sheet))
         {
            tip = "A picture of 8x8 tiles; its colors become the palette (up to 15)",
         },
         new Button("Metatiles from sheet blocks", metatiles_from_sheet)
         {
            tip = "One metatile per non-empty 16x16 block of the shown sheet",
         });
   }

   private Column sheet_side(World open)
   {
      JsonObject? shown = shown_sheet;
      bool has_image = shown?.ContainsKey("image") == true;
      string? key = has_image ? shown!.text("transparent") : null;
      bool is_fixed = document is not null && FixedTilesets.is_fixed(document.data);
      string about = picked is not { } tiles
         ? "Pick tiles (click, or drag across up to 2x2), then drag them onto the metatile."
         : $"Picked {tiles.sheet}:{tiles.index}{(tiles is { w: 1, h: 1 } ? "" : $" ({tiles.w}x{tiles.h} tiles)")}: " +
           "drag it onto the metatile, or click a tile there";
      return new Column(
         new Scroll(sheet_canvas()) { weight = SHEET_WEIGHT },
         new Row(
            new Label("Transparent color:"),
            new Label(shown is null ? "" : key ?? (has_image ? "none" : "shape sheets use palette entry 0")),
            new Toggle("Pick from sheet", is_picking_color, set_picking)
            {
               enabled = has_image,
               tip = "Click a pixel of the sheet: every pixel of that color becomes transparent",
            },
            new ColorField(null, key ?? DEFAULT_KEY, color => set_transparent(color))
            {
               key = "transparent", enabled = has_image,
            },
            new Button("None", () => set_transparent(null)) { enabled = has_image, tip = "No transparent color" })
         {
            wraps = true,
         },
         new Row(
            new NumberField("Bank:", bank, 0, MapFormat.MAX_PALETTES - 1, value =>
            {
               (chosen_bank, picked) = ((int)value, null);
               refresh();
            })
            {
               enabled = is_fixed,
               tip = "Fixed tileset: the palette bank the sheet is shown in, and the bank of the entries picked " +
                     "tiles make",
            },
            new Label(is_fixed ? $"Pictures drawn with: {string.Join(", ", open.companions(tileset!))}" : "")),
         new Row(
            new Label(about) { weight = 1 },
            new Check("Flip H", flip_h, on =>
            {
               flip_h = on;
               refresh();
            })
            {
               tip = "Place the picked tiles mirrored left to right (a 2x2 block mirrors as a whole)",
            },
            new Check("Flip V", flip_v, on =>
            {
               flip_v = on;
               refresh();
            })
            {
               tip = "Place the picked tiles mirrored top to bottom (a 2x2 block mirrors as a whole)",
            }),
         new Tabs([new Tab(FIXED_TAB, "Fixed placement"), new Tab(ANIMATIONS_TAB, "Animations")], format_tab,
                  tab =>
                  {
                     animation_box.stop();
                     format_tab = tab;
                     refresh();
                  },
                  (format_tab == FIXED_TAB ? fixed_box.view() : animation_box.view()) with { key = format_tab })
         {
            weight = FORMAT_WEIGHT,
         });
   }

   private Column metatile_side()
   {
      List<string> all = document is null ? [] : TilesetEdits.names(document.data, "metatiles");
      Compiled<CompiledMap> pictures = preview;
      string? chosen = metatile;
      string? problem = tileset is string name ? open_problem(name) ?? pictures.error : null;
      return new Column(
         new Label("Metatiles"),
         new Scroll(grid.view("metatiles", revision, all, i => pictures.value is CompiledMap map
                                 ? SheetPictures.metatile(map, i)
                                 : null, chosen, choose_metatile) with
         {
            zoom = GRID_ZOOM, drop = (carried, _, _) => drop_for_new(carried),
         })
         {
            weight = 1,
         },
         new Label(chosen is null ? "No metatile chosen: drop tiles on the maker below, or New"
                                  : $"Metatile: {chosen}"),
         new Row(new Button("New", new_metatile), new Button("Rename...", () => attempt(rename_metatile)),
                 new Button("Delete", delete_metatile)),
         new Row(maker.view(revision), chosen is not null && pictures.value is CompiledMap drawn
                    ? new Canvas(MetatileAtlas.METATILE, MetatileAtlas.METATILE, (revision, chosen),
                                 () => SheetPictures.metatile(drawn, all.IndexOf(chosen)))
                    {
                       zoom = PREVIEW_ZOOM, key = "preview",
                    }
                    : null),
         new Label("Drag tiles from the sheet onto the metatile (or onto the list above for a new one). Click stamps " +
                   "the picked tiles, right click clears, H / V mirror the tile under the mouse."),
         new Label("Metatiles are graphics only. Behavior, collision, elevation, encounters and environment tags are " +
                   "painted on the map's attribute layer (Map tab).", TextStyle.Muted),
         problem is null ? null : new Label($"Not compiling: {problem}", TextStyle.Error));
   }

   private string? open_problem(string name) => world!.compiled_tileset(name).error;

   private Canvas sheet_canvas()
   {
      const int EMPTY_SIZE = 24;
      (Tileset? made, string? name) = (compiled, sheet);

      if (made is null || name is null || !made.sheets.TryGetValue(name, out Sheet? shown))
      {
         return new Canvas(EMPTY_SIZE, EMPTY_SIZE, null, () => new PixelImage(EMPTY_SIZE, EMPTY_SIZE))
         {
            key = "sheet", zoom = SHEET_ZOOM,
         };
      }

      (int w, int h) = (shown.w * Tile.SIZE, shown.tile_count / shown.w * Tile.SIZE);
      return new Canvas(w * SHEET_ZOOM, h * SHEET_ZOOM, (revision, name, picked), () => draw_sheet(made, shown))
      {
         key = "sheet", drag = () => picked?.text(tileset!), pointer = input => point_sheet(input, shown),
         tip = "Click a tile, or drag across up to 2x2 tiles, then drag them out onto the metatile",
      };
   }

   private PixelImage draw_sheet(Tileset made, Sheet shown)
   {
      const int TILE = Tile.SIZE * SHEET_ZOOM;
      PixelImage image = SheetPictures.sheet(made, shown.name, bank).enlarged(SHEET_ZOOM);

      for (int tile = 0; tile < shown.tile_count; tile++)
      {
         (int x, int y) = (tile % shown.w, tile / shown.w);
         image.fill(new CellArea(x * TILE, y * TILE, TILE, 1), line(y).color, line(y).strength);
         image.fill(new CellArea(x * TILE, y * TILE, 1, TILE), line(x).color, line(x).strength);
      }

      if (picked is { } tiles)
      {
         CellArea area = new(tiles.index % shown.w * TILE, tiles.index / shown.w * TILE, tiles.w * TILE,
                             tiles.h * TILE);
         image.outline(area, pick_color);
         image.outline(new CellArea(area.x + 1, area.y + 1, area.w - 2, area.h - 2), pick_color);
      }

      return image;

      // Every second line is a metatile's edge.
      static ((byte, byte, byte) color, int strength) line(int position)
      {
         const int TILE_LINE = 70;
         const int BLOCK_LINE = 160;
         (byte, byte, byte) yellow = (255, 220, 0);
         return position % TileText.SIDE == 0 ? (yellow, BLOCK_LINE) : (default, TILE_LINE);
      }
   }

   private void point_sheet(PointerInput input, Sheet shown)
   {
      if (input.phase == PointerPhase.Release)
      {
         pick_start = null;
      }

      if (!input.is_down || input.is_right)
      {
         return;
      }

      if (is_picking_color && input.phase == PointerPhase.Press)
      {
         pick_color_at(input.x / SHEET_ZOOM, input.y / SHEET_ZOOM);
         return;
      }

      const int TILE = Tile.SIZE * SHEET_ZOOM;
      Cell at = new(Math.Clamp(input.x / TILE, 0, shown.w - 1),
                    Math.Clamp(input.y / TILE, 0, shown.tile_count / shown.w - 1));
      pick_start = input.phase == PointerPhase.Press ? at : pick_start;

      if (pick_start is Cell start)
      {
         pick(shown, start, at);
      }
   }

   /// <summary>Picks the tiles between two, at most two each way next to the first one.</summary>
   public void pick(Sheet shown, Cell start, Cell end)
   {
      int x = end.x >= start.x ? start.x : Math.Max(start.x - 1, end.x);
      int y = end.y >= start.y ? start.y : Math.Max(start.y - 1, end.y);
      PickedTiles next = new(shown.name, y * shown.w + x, Math.Min(Math.Abs(end.x - start.x) + 1, TileText.SIDE),
                             Math.Min(Math.Abs(end.y - start.y) + 1, TileText.SIDE));

      if (next != picked)
      {
         picked = next;
         refresh();
      }
   }

   // -- the transparent color -------------------------------------------------------------------------------------

   private JsonObject? shown_sheet => document is Document open && sheet is string name
      ? TilesetEdits.sheet(open.data, name)
      : null;

   private void set_picking(bool on)
   {
      is_picking_color = on;
      refresh();

      if (on)
      {
         say("Click the color on the sheet that should become transparent");
      }
   }

   private void pick_color_at(int x, int y)
   {
      is_picking_color = false;

      if (document is Document open && TilesetEdits.source_color(open, sheet!, x, y) is string color)
      {
         set_transparent(color);
      }
      else
      {
         refresh();
         say("Could not read that pixel of the source image");
      }
   }

   private void set_transparent(string? color)
   {
      if (sheet is not string name)
      {
         explain("Transparent color", document is null ? "tileset" : "sheet");
      }
      else if (edit("Transparent color", open => TilesetEdits.set_transparent(open.data, name, color)))
      {
         say($"Transparent color of {name}: {color ?? "none"}");
      }
   }

   // -- edits -----------------------------------------------------------------------------------------------------

   /// <summary>Edits the tileset as one undo step; maps that use all of it follow.</summary>
   internal bool edit(string label, Action<Document> change)
   {
      if (tileset is not string name)
      {
         return false;
      }

      List<string> followed = [];
      bool is_done = attempt(() => followed = world!.edit_tileset(name, label, change));

      if (followed.Count > 0)
      {
         say($"Renumbered {followed.Count} map(s) with an \"all\" dictionary");
      }

      return is_done;
   }

   /// <summary>Draws a raw map entry with the tiles of every tileset the maps load with this one.</summary>
   internal void draw_entry(PixelImage image, int entry)
   {
      if (preview.value is CompiledMap map)
      {
         MapPicture.draw_entry(image, 0, 0, map, entry);
      }
   }

   /// <summary>Shows a line in the status bar.</summary>
   internal void tell(string message) => say(message);

   /// <summary>Says why a button does nothing now.</summary>
   internal void miss(string action, string missing) => explain(action, missing);

   /// <summary>Puts tiles onto the metatile; without one, a new metatile is made.</summary>
   internal bool put(string label, IReadOnlyList<int> slots, string?[][] rows)
   {
      string? made = null;
      string? name = metatile;
      bool is_done = edit(name is null ? "New metatile" : label, open =>
      {
         string on = name ?? (made = add_metatile(open.data));

         foreach (int slot in slots)
         {
            if (FixedTilesets.place_of(open.data) is JsonObject place)
            {
               put_entries(open.data, on, slot, rows, place);
            }
            else
            {
               TilesetEdits.place(open.data, on, slot, rows);
            }
         }
      });

      if (is_done && made is not null)
      {
         metatile = made;
      }

      return is_done;
   }

   private void put_entries(JsonObject data, string name, int slot, string?[][] rows, JsonObject place)
   {
      foreach ((int at, string? text) in TilesetEdits.covered(slot, rows))
      {
         int entry = 0;

         if (TileText.parse(text) is TileRef tile)
         {
            entry = tile.sheet == place.text("sheet")
               ? new TileEntry((int)place.integer("tile", 0) + tile.index, (tile.flips & Tile.FLIP_H) != 0,
                               (tile.flips & Tile.FLIP_V) != 0, bank).packed
               : throw new DocumentError("raw entries name VRAM tiles: pick tiles of the placement's sheet " +
                                         $"({place.text("sheet") ?? "None"}), not {tile.sheet}");
         }

         FixedTilesets.set_entry(data, name, at, entry);
      }
   }

   /// <summary>The tiles that are put down for some picked ones, or null when their sheet is gone.</summary>
   internal string?[][]? rows_of(PickedTiles? tiles)
   {
      return tiles is not null && compiled?.sheets.TryGetValue(tiles.sheet, out Sheet? from) == true
         ? TileText.block(tiles.sheet, from.w, tiles.index, tiles.w, tiles.h, flip_h, flip_v)
         : null;
   }

   /// <summary>Tiles carried here from the sheet, or null when they are another tileset's.</summary>
   internal bool drop(string carried, int slot)
   {
      return rows_of(PickedTiles.parse(carried, tileset)) is string?[][] rows && put("Drop tiles", [slot], rows);
   }

   private void drop_for_new(string carried)
   {
      if (PickedTiles.parse(carried, tileset) is null)
      {
         return;
      }

      is_new_metatile = true;

      try
      {
         drop(carried, 0);
      }
      finally
      {
         is_new_metatile = false;
      }

      // What was put down is the newest metatile.
      metatile = TilesetEdits.names(document!.data, "metatiles").LastOrDefault();
   }

   /// <summary>Mirrors a tile of the metatile.</summary>
   internal void flip(int slot, bool horizontal)
   {
      if (document is not Document open || metatile is not string name)
      {
         return;
      }

      if (TilesetEdits.metatile(open.data, name).array("entries") is JsonArray entries)
      {
         TileEntry entry = TileEntry.of((int)(long)entries[slot]!);
         entry = horizontal ? entry with { h = !entry.h } : entry with { v = !entry.v };
         edit("Flip tile", document => FixedTilesets.set_entry(document.data, name, slot, entry.packed));
      }
      else
      {
         edit("Flip tile", document => TilesetEdits.toggle_flip(document.data, name, slot, horizontal));
      }
   }

   private static string add_metatile(JsonObject data)
   {
      return FixedTilesets.is_fixed(data) ? FixedTilesets.add_metatile(data, NEW_NAME)
                                          : TilesetEdits.add_metatile(data, NEW_NAME);
   }

   // -- buttons ---------------------------------------------------------------------------------------------------

   private void choose_metatile(string name) => metatile = name;

   private async Task new_tileset()
   {
      if (await ask_name("New tileset") is not string name)
      {
         return;
      }

      try
      {
         world!.add_tileset(name);
         tileset = name;
      }
      catch (DocumentError e)
      {
         await host.tell("New tileset", e.Message);
      }
   }

   private async Task import_sheet()
   {
      if (document is null)
      {
         explain("Import sheet image", "tileset");
         return;
      }

      if (await host.open_file(new FileQuestion("Import sheet", ImageFiles.EXTENSIONS)) is not string path)
      {
         return;
      }

      PixelImage image;

      try
      {
         image = ImageFiles.read(path);
      }
      catch (DocumentError e)
      {
         await host.tell("Import sheet", e.Message);
         return;
      }

      string? added = null;

      if (edit("Import sheet",
               open => added = TilesetEdits.add_sheet(open, Path.GetFileNameWithoutExtension(path), image)))
      {
         sheet = added;
      }
   }

   /// <summary>Asks for a palette PNG and adds it to the fixed tileset.</summary>
   internal async Task import_indexed_sheet()
   {
      if (document is null)
      {
         explain("Import indexed sheet", "tileset");
      }
      else if (await host.open_file(new FileQuestion("Import indexed sheet", ".png")) is string path)
      {
         string? added = null;

         if (edit("Import indexed sheet",
                  open => added = FixedTilesets.add_sheet(open, Path.GetFileNameWithoutExtension(path), path)))
         {
            sheet = added;
         }
      }
   }

   private void metatiles_from_sheet()
   {
      if (document is not Document open || compiled is not Tileset made || sheet is not string name)
      {
         explain("Metatiles from sheet blocks", document is null ? "tileset" : "sheet");
         return;
      }

      if (FixedTilesets.is_fixed(open.data))
      {
         say("A fixed tileset's metatiles are raw entries: make them in the maker");
         return;
      }

      int count = 0;

      if (edit("Metatiles from sheet",
               changed => count = TilesetEdits.metatiles_from_sheet(changed.data, made.sheets[name]).Count))
      {
         say($"{count} metatiles added");
      }
   }

   private void new_metatile()
   {
      string? added = null;

      if (document is null)
      {
         explain("New metatile", "tileset");
      }
      else if (edit("New metatile", open => added = add_metatile(open.data)))
      {
         metatile = added;
      }
   }

   private async Task rename_metatile()
   {
      if (metatile is not string old)
      {
         explain("Rename metatile", "metatile");
         return;
      }

      if (await ask_name("Rename metatile", old) is not string name || name == old)
      {
         return;
      }

      try
      {
         List<string> changed = world!.rename_metatile(tileset!, old, name);
         metatile = name;
         say($"Renamed; maps updated: {(changed.Count > 0 ? string.Join(", ", changed) : "none")}");
      }
      catch (DocumentError e)
      {
         await host.tell("Rename metatile", e.Message);
      }
   }

   private void delete_metatile()
   {
      if (metatile is not string name)
      {
         explain("Delete metatile", "metatile");
      }
      else if (edit("Delete metatile", open => TilesetEdits.remove_metatile(open.data, name)))
      {
         metatile = null;
      }
   }
}
