using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Drawing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Core.Editing;

/// <summary>The map tools, in toolbar order.</summary>
public enum MapTool
{
   /// <summary>Paints cells along a drag.</summary>
   Paint,

   /// <summary>Paints a rectangle.</summary>
   Rectangle,

   /// <summary>Fills the area that shows the same thing.</summary>
   Fill,

   /// <summary>Clears the current layer; the cells stay painted.</summary>
   Clear,

   /// <summary>Unpaints cells on every layer.</summary>
   Erase,

   /// <summary>Takes what a cell shows.</summary>
   Pick,
}

/// <summary>
/// The state and actions of the map editor without a window: the map and layer being edited, what is painted, and
/// every tool. The page shows it and passes input on; the command line and the tests drive the same code.
/// </summary>
public sealed class MapSession
{
   /// <summary>Letters of a behavior shown on a cell.</summary>
   private const int SHORT_NAME_LENGTH = 4;

   private static readonly MapTool[] stamp_tools = [MapTool.Paint, MapTool.Rectangle, MapTool.Fill];

   private readonly HashSet<int> hidden_bgs = [];

   /// <summary>The current tile layer's background, or null for the attribute layer.</summary>
   private int? current_bg;

   /// <summary>False until a map with tile layers was shown: it starts on its back one, not the attributes.</summary>
   private bool layer_chosen;

   /// <summary>What <see cref="atlas"/> was drawn for.</summary>
   private string? atlas_key;

   /// <summary>Whether the last edit changed the world file, which Undo then takes back first.</summary>
   private bool world_edited_last;

   /// <summary>What <see cref="notices"/> were read for.</summary>
   private string? checked_key;

   /// <summary>Starts editing a world, on its first map.</summary>
   /// <param name="world">The world.</param>
   /// <param name="additions">What the other parts of the world add to the map, or null.</param>
   public MapSession(World world, MapAdditions? additions = null)
   {
      this.world = world;
      this.additions = additions ?? new MapAdditions();
      select_map(first_map());
   }

   /// <summary>Raised when the map, the layers or anything shown changed: read everything again.</summary>
   public event Action? changed;

   /// <summary>Raised when only what is painted next changed.</summary>
   public event Action? pick_changed;

   /// <summary>Raised with a line for the status bar.</summary>
   public event Action<string>? status;

   /// <summary>What the other parts of the world add to the map.</summary>
   public MapAdditions additions { get; }

   /// <summary>The added tool in use, or null for one of the editor's own.</summary>
   public AddedTool? added_tool { get; private set; }

   /// <summary>The overlay drawn over painted cells, or null for the attributes.</summary>
   public AddedOverlay? overlay { get; private set; }

   /// <summary>What the checks of the added parts say about the open map.</summary>
   public IReadOnlyList<MapNotice> notices { get; private set; } = [];

   /// <summary>The world.</summary>
   public World world { get; }

   /// <summary>The map being edited, or null.</summary>
   public string? map_name { get; private set; }

   /// <summary>The tool in use.</summary>
   public MapTool tool { get; private set; }

   /// <summary>What Paint puts down, or null when nothing is chosen.</summary>
   public Stamp? stamp { get; private set; }

   /// <summary>The attribute painted and shown.</summary>
   public AttributeField field { get; private set; }

   /// <summary>The value painted for a numeric attribute (Encounter: 1 or 0).</summary>
   public long field_value { get; private set; } = 1;

   /// <summary>The behavior painted, or null when the world has none.</summary>
   public string? field_behavior { get; private set; }

   /// <summary>Whether the attribute is drawn over the cells.</summary>
   public bool attributes_shown { get; private set; } = true;

   /// <summary>Whether the layers in front of the current one are drawn see-through.</summary>
   public bool front_faded { get; private set; }

   /// <summary>The map's resolved metatile dictionary.</summary>
   public IReadOnlyList<string> names { get; private set; } = [];

   /// <summary>The tilesets the palette shows, with their metatiles.</summary>
   public IReadOnlyList<PaletteSection> palette { get; private set; } = [];

   /// <summary>The metatiles' pictures.</summary>
   public MetatileAtlas atlas { get; private set; } = new([]);

   /// <summary>Why the map does not compile, or null.</summary>
   public string? error { get; private set; }

   /// <summary>The map compiled, or null when it does not compile.</summary>
   public CompiledMap? compiled { get; private set; }

   /// <summary>The map's document, or null without a map.</summary>
   public Document? document => map_name is null ? null : world.map(map_name);

   /// <summary>The map's manifest, or null without a map.</summary>
   public JsonObject? map => document?.data;

   /// <summary>The map's tile layers.</summary>
   public IReadOnlyList<JsonObject> layers => map is null ? [] : MapLayers.of(map);

   /// <summary>The current tile layer's index, or null on the attribute layer.</summary>
   public int? layer
   {
      get
      {
         int found = current_bg is int bg ? layers.ToList().FindIndex(l => MapLayers.bg(l) == bg) : -1;
         return found >= 0 ? found : null;
      }
   }

   // -- choosing --------------------------------------------------------------------------------------------------

   /// <summary>Shows another map. One whose file cannot be read is not shown; the status line says why.</summary>
   public void select_map(string? name)
   {
      if (name is not null && world.map_problem(name) is string problem)
      {
         status?.Invoke($"{name}: {problem}");
         return;
      }

      map_name = name;
      world_edited_last = false;
      refresh();
   }

   /// <summary>Chooses a tool.</summary>
   public void select_tool(MapTool chosen)
   {
      (tool, added_tool) = (chosen, null);
      pick_changed?.Invoke();
   }

   /// <summary>Chooses an added tool.</summary>
   public void select_tool(AddedTool chosen)
   {
      added_tool = chosen;
      pick_changed?.Invoke();
   }

   /// <summary>Chooses what is drawn over painted cells; null: the attributes.</summary>
   public void select_overlay(AddedOverlay? chosen)
   {
      overlay = chosen;
      changed?.Invoke();
   }

   /// <summary>How the tool in use collects cells.</summary>
   /// <param name="shift">Whether Shift is held: an added line tool then takes a rectangle.</param>
   public StrokeShape stroke_shape(bool shift)
   {
      return added_tool?.shape switch
      {
         StrokeShape.Line when shift => StrokeShape.Rectangle,
         StrokeShape shape => shape,
         null => tool switch
         {
            MapTool.Rectangle => StrokeShape.Rectangle,
            MapTool.Fill or MapTool.Pick => StrokeShape.Click,
            _ => StrokeShape.Line,
         },
      };
   }

   /// <summary>Chooses the layer painted on: a tile layer's index, or null for the attribute layer.</summary>
   public void select_layer(int? index)
   {
      current_bg = index is int i ? MapLayers.bg(layers[i]) : null;
      changed?.Invoke();
   }

   /// <summary>Chooses what Paint puts down.</summary>
   public void select_stamp(Stamp? chosen)
   {
      stamp = chosen;
      pick_changed?.Invoke();
   }

   /// <summary>Chooses the attribute painted and shown.</summary>
   public void select_field(AttributeField chosen)
   {
      field = chosen;
      field_value = Math.Min(field_value, AttributeCell.highest(chosen));
      pick_changed?.Invoke();
   }

   /// <summary>Chooses the attribute value painted.</summary>
   public void select_value(long value)
   {
      field_value = Math.Clamp(value, 0, AttributeCell.highest(field));
      pick_changed?.Invoke();
   }

   /// <summary>Chooses the behavior painted.</summary>
   public void select_behavior(string? name)
   {
      field_behavior = name;
      pick_changed?.Invoke();
   }

   /// <summary>Whether a tile layer is drawn.</summary>
   public bool is_shown(int index) => !hidden_bgs.Contains(MapLayers.bg(layers[index]));

   /// <summary>Shows or hides a tile layer.</summary>
   public void show_layer(int index, bool shown)
   {
      int bg = MapLayers.bg(layers[index]);

      if (shown ? hidden_bgs.Remove(bg) : hidden_bgs.Add(bg))
      {
         changed?.Invoke();
      }
   }

   /// <summary>Shows or hides the attribute drawn over the cells.</summary>
   public void show_attributes(bool shown)
   {
      attributes_shown = shown;
      changed?.Invoke();
   }

   /// <summary>Draws the layers in front of the current one see-through, or not.</summary>
   public void fade_front(bool faded)
   {
      front_faded = faded;
      changed?.Invoke();
   }

   /// <summary>Whether a tile layer is drawn see-through: it lies in front of the current one.</summary>
   public bool is_faded(int index)
   {
      if (!front_faded || map is null || layer is not int current)
      {
         return false;
      }

      List<int> order = MapLayers.draw_order(map);
      return order.IndexOf(index) > order.IndexOf(current);
   }

   // -- undo and files --------------------------------------------------------------------------------------------

   /// <summary>The document Undo and Redo act on: the map, or the world right after a change to it.</summary>
   public Document? undo_target
   {
      get
      {
         bool world_first = world_edited_last && (world.file.undo_label ?? world.file.redo_label) is not null;
         return world_first ? world.file : document;
      }
   }

   /// <summary>Makes Undo act on the world: a change to it was made outside the session.</summary>
   public void undo_world_first() => world_edited_last = true;

   /// <summary>Takes the last change back.</summary>
   public void undo()
   {
      if (undo_target?.undo() == true)
      {
         refresh();
      }
   }

   /// <summary>Applies the last change taken back again.</summary>
   public void redo()
   {
      if (undo_target?.redo() == true)
      {
         refresh();
      }
   }

   /// <summary>Reads the world again after a change: palette, pictures and compile result.</summary>
   public void refresh()
   {
      if (map_name is null || !world.map_names.Contains(map_name))
      {
         map_name = first_map();
      }

      if (field_behavior is null || !world.behavior_names.Contains(field_behavior))
      {
         field_behavior = world.behavior_names.FirstOrDefault();
      }

      if (map is JsonObject data)
      {
         names = MapDictionary.names(data, world.metatile_names);
         read_palette(data);
         Compiled<CompiledMap> result = world.compiled_map(map_name!);
         (compiled, error) = (result.value, result.error);
         List<int> order = MapLayers.draw_order(data);

         // A layer that is gone, or none chosen yet: the back tile layer.
         if (layer is null && (current_bg is not null || !layer_chosen))
         {
            layer_chosen = order.Count > 0;
            current_bg = layer_chosen ? MapLayers.bg(layers[order[0]]) : null;
         }
      }
      else
      {
         (names, palette, compiled, error) = ([], [], null, null);
      }

      check();

      changed?.Invoke();
   }

   private void read_palette(JsonObject data)
   {
      List<string> uses = world.tilesets_of(data);
      palette = uses.Select(t => new PaletteSection(t, world.metatile_names(t).Select(m => $"{t}/{m}").ToList()))
                    .ToList();

      // Painted metatiles always draw, also from a tileset the map no longer lists.
      List<string> drawn = uses.Concat(names.Select(MapDictionary.tileset_of)).Distinct()
                               .Where(world.tileset_names.Contains).ToList();
      string key = string.Join('|', drawn.Select(t => world.tileset_key(t))
                                         .Append($"{world.file.revision}"));

      if (key != atlas_key)
      {
         List<Compiled<CompiledMap>> previews = drawn.Select(t => world.compiled_preview(t, uses)).ToList();
         atlas = new MetatileAtlas(previews.Select(p => p.value).OfType<CompiledMap>()
                                           .SelectMany(p => p.dictionary.Select((name, id) => (name, p, id)))
                                           .ToList());
         atlas_key = previews.All(p => p.error is null) ? key : null;
      }

      // What was picked may be gone.
      if (stamp is null || stamp.names.Any(name => !palette.Any(s => s.names.Contains(name))))
      {
         string? first = palette.SelectMany(s => s.names).FirstOrDefault();
         stamp = first is null ? null : new Stamp(first);
      }
   }

   // -- tools -----------------------------------------------------------------------------------------------------

   /// <summary>The stamp the current tool puts down on the current layer, or null.</summary>
   public Stamp? active_stamp => added_tool is null && layer is not null && stamp_tools.Contains(tool) ? stamp : null;

   /// <summary>The cells a stroke covers: with Paint, each cell gets the whole stamp.</summary>
   public List<Cell> footprint(IEnumerable<Cell> stroke)
   {
      return added_tool is null && tool == MapTool.Paint && active_stamp is { is_single: false } several
         ? stroke.SelectMany(several.cells_at).Distinct().ToList()
         : stroke.ToList();
   }

   /// <summary>Applies the current tool to cells, as one undo step.</summary>
   public void apply(IReadOnlyList<Cell> cells)
   {
      if (document is not Document target || cells.Count == 0)
      {
         return;
      }

      if (added_tool is not null)
      {
         added_tool.apply(this, cells);
         return;
      }

      if (tool == MapTool.Pick)
      {
         pick(cells[0]);
         return;
      }

      if (tool == MapTool.Erase)
      {
         run("Erase", target, () => erase(target.data, cells));
         return;
      }

      if (layer is not int on)
      {
         apply_attribute(target, cells);
         return;
      }

      if (tool == MapTool.Clear)
      {
         run("Clear", target, () =>
         {
            foreach (Cell cell in cells)
            {
               MapCells.paint(target.data, on, cell, null);
            }

            MapDictionary.compact(target.data);
         });
         return;
      }

      if (stamp is not Stamp painted)
      {
         status?.Invoke("Pick a metatile in the palette first (Tilesets... chooses what it shows)");
         return;
      }

      string label = tool switch { MapTool.Rectangle => "Paint rectangle", MapTool.Fill => "Fill", _ => "Paint" };
      run(label, target, () => paint(target.data, on, cells, painted));
   }

   private static void erase(JsonObject data, IReadOnlyList<Cell> cells)
   {
      foreach (Cell cell in cells)
      {
         MapCells.erase(data, cell);
      }

      MapCells.trim(data);
      MapDictionary.compact(data);
      MapDictionary.compact_behaviors(data);
   }

   private void paint(JsonObject data, int on, IReadOnlyList<Cell> cells, Stamp painted)
   {
      // Every metatile of the stamp joins the dictionary first; the ones not used leave it again below.
      Dictionary<string, int> index = [];

      foreach (string name in painted.names)
      {
         index[name] = MapDictionary.index_of(data, name, world.metatile_names);
      }

      // The stamp repeats from the stroke's first cell (a rectangle's top-left).
      Cell anchor = cells[0];
      int? tile(Cell cell) => painted.at(anchor, cell) is string name ? index[name] : null;

      if (tool == MapTool.Fill)
      {
         MapCells.fill(data, on, anchor, tile, painted.is_single);
      }
      else
      {
         MapCells.paint_all(data, on, footprint(cells), tile);
      }

      MapDictionary.compact(data);
   }

   private void apply_attribute(Document target, IReadOnlyList<Cell> cells)
   {
      if (tool == MapTool.Clear)
      {
         status?.Invoke("Clear removes metatiles; on the attribute layer, paint the value you want (Erase unpaints " +
                        "cells)");
         return;
      }

      if (field == AttributeField.Behavior && field_behavior is null)
      {
         status?.Invoke("The world has no behaviors");
         return;
      }

      if (!cells.Any(cell => MapCells.is_painted(target.data, cell)))
      {
         status?.Invoke("Attributes go on painted cells: paint a metatile there first (unpainted cells show the " +
                        "border and are always blocked)");
         return;
      }

      run($"Set {AttributeCell.name(field)}", target, () =>
      {
         long value = field == AttributeField.Behavior
            ? MapDictionary.behavior_index(target.data, field_behavior!, world.behavior_names)
            : field_value;

         foreach (Cell cell in cells)
         {
            if (tool == MapTool.Fill)
            {
               MapCells.fill_attribute(target.data, cell, field, value);
            }
            else
            {
               MapCells.set_attribute(target.data, cell, field, value);
            }
         }

         MapDictionary.compact_behaviors(target.data);
      });
   }

   /// <summary>Takes a cell's metatile on the current layer, or its attribute, as what is painted next.</summary>
   public void pick(Cell cell)
   {
      if (map is not JsonObject data || MapCells.get_attribute(data, cell) is not long found)
      {
         return;
      }

      if (layer is int on)
      {
         if (name_of(MapCells.get_tile(data, on, cell)) is string name)
         {
            select_stamp(new Stamp(name));
         }
      }
      else if (field == AttributeField.Behavior)
      {
         select_behavior(MapDictionary.behavior_name(data, found, world.behavior_names));
      }
      else
      {
         select_value(AttributeCell.get(found, field));
      }
   }

   /// <summary>Takes a rectangle of the current layer as a stamp; its empty cells paint nothing.</summary>
   public void pick(CellArea area)
   {
      if (map is not JsonObject data || layer is not int on || area is { w: 1, h: 1 })
      {
         pick(new Cell(area.x, area.y));
         return;
      }

      string?[][] rows = Enumerable.Range(area.y, area.h)
         .Select(y => Enumerable.Range(area.x, area.w)
                                .Select(x => name_of(MapCells.get_tile(data, on, new Cell(x, y)))).ToArray())
         .ToArray();

      if (rows.All(row => row.All(name => name is null)))
      {
         status?.Invoke("Nothing on this layer there to pick");
         return;
      }

      select_stamp(new Stamp(rows));
      status?.Invoke($"Picked {area.w}x{area.h} metatiles from the map: paint with them");
   }

   /// <summary>A dictionary entry's name, or null.</summary>
   public string? name_of(int? index) => index is int i && i >= 0 && i < names.Count ? names[i] : null;

   // -- the map's settings ----------------------------------------------------------------------------------------

   /// <summary>Adds a tile layer on a free background and chooses it.</summary>
   public void add_layer(int bg)
   {
      edit_map("Add layer", data =>
      {
         MapLayers.add(data, bg);
         current_bg = bg;
      });
   }

   /// <summary>Removes the current tile layer with everything painted on it.</summary>
   public void remove_layer()
   {
      if (layer is int on)
      {
         edit_map("Remove layer", data => MapLayers.remove(data, on));
      }
      else
      {
         status?.Invoke("Pick a tile layer (not Attributes) to remove");
      }
   }

   /// <summary>Changes the current tile layer; a hidden layer stays hidden on its new background.</summary>
   public void set_layer(int bg, int priority, string purpose)
   {
      if (layer is not int on)
      {
         return;
      }

      int old_bg = MapLayers.bg(layers[on]);
      edit_map("Layer", data =>
      {
         MapLayers.set(data, on, bg, priority, purpose);
         current_bg = bg;

         if (bg != old_bg && hidden_bgs.Remove(old_bg))
         {
            hidden_bgs.Add(bg);
         }
      });
   }

   /// <summary>Paints border cells of the current tile layer, or clears them.</summary>
   public void paint_border(IReadOnlyList<Cell> cells)
   {
      if (layer is not int on)
      {
         status?.Invoke("The border has no attributes (it is always blocked): pick a tile layer to paint it");
      }
      else if (tool is MapTool.Clear or MapTool.Erase)
      {
         edit_map("Clear border", data => MapBorder.clear(data, on, cells));
      }
      else if (stamp is Stamp painted && cells.Count > 0)
      {
         List<Cell> covered = tool == MapTool.Paint ? footprint(cells) : cells.ToList();
         edit_map("Paint border",
                  data => MapBorder.paint(data, on, covered, painted, cells[0], world.metatile_names));
      }
      else
      {
         status?.Invoke("Pick a metatile in the palette first");
      }
   }

   /// <summary>Takes a border cell's metatile on the current layer as what is painted next.</summary>
   public void pick_border(Cell cell)
   {
      if (map is not JsonObject data || layer is not int on)
      {
         return;
      }

      MapBorder border = MapBorder.of(data);

      if (border.area.contains(cell) && name_of(border.patterns[on][cell.y * border.w + cell.x]) is string name)
      {
         select_stamp(new Stamp(name));
      }
   }

   /// <summary>Changes the border's size.</summary>
   public void resize_border(int w, int h) => edit_map("Border size", data => MapBorder.resize(data, w, h));

   /// <summary>Changes the color behind every layer ("#rrggbb").</summary>
   public void set_backdrop(string color) => edit_map("Backdrop", data => data["backdrop"] = color);

   /// <summary>Removes the chunks without a painted cell.</summary>
   public void trim() => edit_map("Remove empty chunks", MapCells.trim);

   /// <summary>Sets the tilesets the map draws from.</summary>
   public void set_tilesets(IEnumerable<string> tilesets)
   {
      List<string> order = world.tileset_names.ToList();
      edit_map("Map tilesets", data => MapDictionary.set_tilesets(
         data, tilesets.OrderBy(order.IndexOf), world.tileset_names, world.metatile_names));
   }

   /// <summary>Makes the map's dictionary every metatile of its tilesets, or the metatiles painted.</summary>
   public void set_uses_all(bool all)
   {
      edit_map("Dictionary", data => MapDictionary.set_uses_all(data, all, world.metatile_names));
   }

   // -- the world's maps ------------------------------------------------------------------------------------------

   /// <summary>Adds a blank map and shows it.</summary>
   /// <param name="name">Its name.</param>
   /// <param name="tilesets">The tilesets it draws from.</param>
   /// <param name="group">The map group it goes into; empty: none.</param>
   /// <param name="subregion">The subregion of the worlds tree it goes into, or null for the start map's.</param>
   public void add_map(string name, IReadOnlyList<string> tilesets, IReadOnlyList<string> group,
                       string? subregion = null)
   {
      try
      {
         world.add_map(name, tilesets, group, subregion);
      }
      catch (DocumentError e)
      {
         status?.Invoke(e.Message);
         return;
      }

      select_map(name);
      world_edited_last = true;
   }

   /// <summary>Changes where maps are in the world's groups or worlds tree, as one undo step.</summary>
   public void edit_groups(string label, Action<JsonObject> change)
   {
      run(label, world.file, () => change(world.file.data));
   }

   // -- text ------------------------------------------------------------------------------------------------------

   /// <summary>What a cell holds, for the line under the map.</summary>
   public string describe(Cell cell)
   {
      if (map is not JsonObject data)
      {
         return "";
      }

      if (MapCells.get_attribute(data, cell) is not long found)
      {
         return $"{cell.x}, {cell.y}: unpainted (border, blocked)";
      }

      // The front layer comes first, as in the layer list.
      List<string> shown = Enumerable.Reverse(MapLayers.draw_order(data))
         .Select(on => (on, tile: MapCells.get_tile(data, on, cell)))
         .Where(entry => entry.tile is not null)
         .Select(entry => $"BG{MapLayers.bg(layers[entry.on])} {name_of(entry.tile) ?? "?"}")
         .ToList();

      long value(AttributeField wanted) => AttributeCell.get(found, wanted);
      string encounters = value(AttributeField.Encounter) != 0 ? $", encounters (slot {value(AttributeField.Slot)})"
                                                               : "";
      string env = value(AttributeField.Env) != 0 ? $", env {value(AttributeField.Env)}" : "";
      return $"{cell.x}, {cell.y}: {(shown.Count > 0 ? string.Join(", ", shown) : "no metatiles")}  |  " +
             $"{MapDictionary.behavior_name(data, found, world.behavior_names)}, " +
             $"collision {value(AttributeField.Collision)}, elevation {value(AttributeField.Elevation)}" +
             encounters + env + string.Concat(additions.hover_texts.Select(text => text(this, cell))
                                                       .OfType<string>().Select(text => $"  |  {text}"));
   }

   /// <summary>The map's size and what it uses of the GBA's limits.</summary>
   public string summary()
   {
      if (map is not JsonObject data)
      {
         return "No map. Use New map...";
      }

      string used = MapDictionary.uses_all(data) ? "every metatile of its tilesets" : "metatiles used";
      string limits = compiled is null ? "" :
         $", {compiled.tiles.Count}/{MapFormat.MAX_TILES} tiles, " +
         $"{compiled.palettes.Count}/{MapFormat.MAX_PALETTES} palettes, " +
         $"{compiled.animations.Count}/{MapFormat.MAX_ANIMATIONS} animations";
      return $"{map_name}: {MapCells.chunks(data).Count()} chunks, {layers.Count} tile layers, " +
             $"{names.Count} {used} (of {MapFormat.MAX_METATILES}){limits}";
   }

   /// <summary>The text drawn on a painted cell for the attribute shown, or null for none.</summary>
   public string? attribute_text(long cell)
   {
      long value = AttributeCell.get(cell, field);

      switch (field)
      {
         case AttributeField.Elevation:
            return value.ToString("X");

         case AttributeField.Slot when AttributeCell.get(cell, AttributeField.Encounter) != 0:
            return value.ToString();

         case AttributeField.Env when value != 0:
            return value.ToString();

         case AttributeField.Behavior when value != 0:
            string name = MapDictionary.behavior_name(map!, cell, world.behavior_names);
            return name[..Math.Min(name.Length, SHORT_NAME_LENGTH)];

         default:
            return null;
      }
   }

   // -- helpers ---------------------------------------------------------------------------------------------------

   /// <summary>The first map whose file can be read, or null.</summary>
   private string? first_map() => world.map_names.FirstOrDefault(name => world.map_problem(name) is null);

   /// <summary>Edits the open map as one undo step; a refusal goes to the status line.</summary>
   public void edit(string label, Action<JsonObject> change) => edit_map(label, change);

   /// <summary>Says something in the status line.</summary>
   public void tell(string message) => status?.Invoke(message);

   /// <summary>The notices as lines, the first few of them.</summary>
   public string notice_text(int most)
   {
      IEnumerable<string> lines = notices.Take(most).Select(n => $"{n.level}: {n.message}");
      return string.Join('\n', notices.Count > most ? lines.Append($"... and {notices.Count - most} more") : lines);
   }

   /// <summary>Checks the map again: a check has another answer than before.</summary>
   internal void check_again()
   {
      checked_key = null;
      check();
      changed?.Invoke();
   }

   private void check()
   {
      string key = $"{map_name}|{string.Join('|', world.open_documents.Select(d => $"{d.path}:{d.revision}"))}";

      if (key != checked_key)
      {
         checked_key = key;
         notices = map_name is null ? [] : additions.checks.SelectMany(c => c(world, map_name)).Where(
            notice => notice.map is null || notice.map == map_name).ToList();
      }
   }

   private void edit_map(string label, Action<JsonObject> change)
   {
      if (document is Document target)
      {
         run(label, target, () => change(target.data));
      }
      else
      {
         status?.Invoke("There is no map yet: use New map...");
      }
   }

   /// <summary>Runs an edit as one undo step; a refused one leaves everything as it was and says why.</summary>
   private void run(string label, Document target, Action change)
   {
      int? bg_before = current_bg;

      try
      {
         target.edit(label, change);
         world_edited_last = target == world.file;
      }
      catch (DocumentError e)
      {
         current_bg = bg_before;
         status?.Invoke(e.Message);
      }

      refresh();
   }
}
