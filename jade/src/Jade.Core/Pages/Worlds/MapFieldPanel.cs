using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Field tab: what the field asks of the world and a map.</summary>
/// <param name="page">The page it is on.</param>
public sealed class MapFieldPanel(WorldPage page) : MapTabPanel(page)
{
   private const string NOTE =
      "Field actions are used on what the walker faces: a behavior (water), or a map object of a kind (a bush). Menu " +
      "actions may need the map to carry a tag (a dark cave). A dark map draws a lit box around the walker (0: lit). " +
      "Leaving an escape point (outdoors) for a map that is not one records where `escape` returns to. Flight points " +
      "are the flight menu's places; `flight record NAME` marks one visited. A warp's fade is black unless a fade " +
      "rule " +
      "matches its maps' kinds (the first that matches wins).";
   private const string ANY_KIND = "(any)";
   private const string NO_KIND = "(none)";

   /// <summary>How much smaller a new level's lit half is than the last one's.</summary>
   private const int LIT_STEP = 8;

   private const double LIST_HEIGHT = 110;

   private static readonly (string key, string title, string what)[] name_lists =
   [
      (MapField.OBJECT_KINDS, "Object kinds", "object kind"), (MapField.MAP_TAGS, "Map tags", "map tag"),
      (MapField.MAP_KINDS, "Map kinds", "map kind"),
   ];
   private static readonly TableColumn[] level_columns =
      [new("Level"), new("Lit half size (px)", CellKind.Text), new("Brightness (0-16)", CellKind.Text)];
   private static readonly string[] rule_keys = [.. MapField.rule_sides, .. MapField.rule_colors];

   private readonly Dictionary<string, string> picked_names = [];
   private int picked_rule = -1;
   private string? picked_flight;

   /// <inheritdoc/>
   public override string id => "map_field";

   /// <inheritdoc/>
   public override string title => "Field";

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      JsonObject data = open.file.data;
      return new Scroll(new Column(
         new Label(NOTE),
            new Row([.. name_lists.Select(l => name_list(data, l.key, l.title, l.what))]) { wraps = true },
         new Row(map_group(open), levels_group(data)) { wraps = true },
         new Row(flights_group(open), rules_group(data)) { wraps = true }, FormParts.problem(MapField.problem(data))));
   }

   // -- names -----------------------------------------------------------------------------------------------------

   private Group name_list(JsonObject world, string key, string title, string what)
   {
      List<string> names = MapField.names(world, key);
      return new Group(title, new Column(
         FormParts.list(key, names.Select(n => new ListEntry(n, n)), picked(names, key), name =>
         {
            picked_names[key] = name;
            refresh();
         }) with
         {
            height = LIST_HEIGHT, weight = 0,
         },
         new Row(new Button("Add...", () => attempt(() => add_name(key, what))) { key = $"add {key}" },
                 new Button("Rename...", () => attempt(() => rename_name(key, what)))
                 {
                    key = $"rename {key}",
                    tip = "Rename it; the maps follow (the battle field actions on save, the fade rules)",
                 },
                 new Button("Remove", () => remove_name(key))
                 {
                    key = $"remove {key}", tip = "Refused while a map, a field action or a fade rule names it",
                 })))
      {
         weight = 1,
      };
   }

   private string? picked(List<string> names, string key)
   {
      return picked_names.GetValueOrDefault(key) is string name && names.Contains(name) ? name : null;
   }

   private async Task add_name(string key, string what)
   {
      if (await host.ask_text($"Add {what}", "Name (lower case):") is string name)
      {
         edit_world($"Add {what}", data => MapField.add_name(data, key, name));
      }
   }

   private async Task rename_name(string key, string what)
   {
      if (picked_names.GetValueOrDefault(key) is not string old)
      {
         explain($"Rename {what}", what);
      }
      else if (await host.ask_text($"Rename {what}", "New name:", old) is string name &&
               edit_world_and_maps(open => MapField.rename_name(open, key, old, name)))
      {
         picked_names[key] = name.Trim();
         refresh();
      }
   }

   private void remove_name(string key)
   {
      if (picked_names.GetValueOrDefault(key) is not string name)
      {
         explain("Remove name", "name");
      }
      else if (edit_world("Remove name", _ => MapField.remove_name(world!, key, name)))
      {
         picked_names.Remove(key);
      }
   }

   // -- the map and the levels ------------------------------------------------------------------------------------

   private Group map_group(World open)
   {
      JsonObject data = open.file.data;
      (int darkness, IReadOnlyList<string> tags, bool is_escape_point, string? kind) = MapField.of_map(map?.data ?? []);
      List<string> kinds = MapField.names(data, MapField.MAP_KINDS);
      void edit(string label, Action<JsonObject> change) => edit_map(label, change);
      return new Group("Map", new Column(
         map_row(open),
         new Column(
            FormParts.number("Darkness (0: lit)", (long)darkness, 0, MapField.darkness_levels(data).Count,
                             level => edit("Map darkness", m => MapField.set_darkness(m, data, level))),
            new Label("Tags"),
            FormParts.checks("tags", MapField.names(data, MapField.MAP_TAGS), [.. tags],
                             ticked => edit("Map tags", m => MapField.set_tags(m, data, ticked))),
            new Check("Escape point (outdoors: `escape` returns to where the walker left it)", is_escape_point,
                      on => edit("Escape point", m => MapField.set_escape_point(m, data, on))),
            new Choice("Kind", [NO_KIND, .. kinds], kinds.IndexOf(kind ?? "") + 1,
                       i => edit("Map kind", m => MapField.set_map_kind(m, data, i > 0 ? kinds[i - 1] : null))))
         {
            enabled = map is not null,
         }))
      {
         weight = 1,
      };
   }

   private Group levels_group(JsonObject world)
   {
      IReadOnlyList<DarknessLevel> levels = MapField.darkness_levels(world);
      return new Group("Darkness levels", new Column(
         new Table(level_columns, levels.Select(
            (level, i) => (IReadOnlyList<TableCell>)[$"{i + 1}", $"{level.lit}", $"{level.brightness}"]).ToList())
         {
            key = "levels", height = LIST_HEIGHT, commit = set_level,
         },
         new Label(MapField.has_default_levels(world)
                      ? "The engine's default levels (the world states none: an edit writes them out)."
                      : $"{levels.Count} levels: a map's darkness and `darkness N;` go up to {levels.Count}; a level " +
                        $"is " +
                        "kept across a save until the next map."),
         new Row(new Button("Add level", () => add_level(levels)) { tip = "A darker level after the others" },
                 new Button("Remove darkest",
                            () => edit_world("Remove darkness level", _ => MapField.remove_level(this.world!)))
                 {
                    tip = "Refused while a map is that dark",
                 })))
      {
         weight = 1,
      };
   }

   private void set_level(int row, int column, string text)
   {
      if (int.TryParse(text.Trim(), out int value))
      {
         edit_world("Darkness level",
                    data => MapField.set_level(data, row + 1, MapField.level_keys[column - 1], value));
      }
      else
      {
         refresh();
      }
   }

   private void add_level(IReadOnlyList<DarknessLevel> levels)
   {
      DarknessLevel last = levels.LastOrDefault() ??
                           new DarknessLevel(WorldSettings.MAX_LIT_HALF, WorldSettings.MAX_BRIGHTNESS);
      edit_world("Add darkness level",
                 data => MapField.add_level(data, Math.Max(0, last.lit - LIT_STEP), last.brightness));
   }

   // -- flight points ---------------------------------------------------------------------------------------------

   private Group flights_group(World open)
   {
      List<FlightPoint> points = MapField.flight_points(open.file.data);
      FlightPoint? point = points.Find(p => p.name == picked_flight) ?? points.FirstOrDefault();
      picked_flight = point?.name;
      void set(string key, object? value) => edit_world(
         "Flight point", data => MapField.set_flight_point(data, point!.name, key, value));
      return new Group("Flight points", new Row(
         FormParts.list("flights", points.Select(p => new ListEntry(p.name, p.name)), picked_flight, name =>
         {
            picked_flight = name;
            refresh();
         }),
         new Column(
            new TextField("Label", point?.label ?? "", text => set("label", text)),
            Choice.of("Lands on", open.map_names, point?.map, name => set("map", name)),
            new Row(new Label("Cell (x, y)"), coordinate("x", point?.cell.x), coordinate("y", point?.cell.y)),
            new Choice("Facing", Rules.DIRECTIONS, point?.facing ?? -1, i => set("facing", Rules.DIRECTIONS[i])))
         {
            weight = 1, enabled = point is not null,
         },
         new Column(new Button("Add...", () => attempt(add_flight))
                    {
                       key = "add flight", tip = "A flight point on the map shown above",
                    },
                    new Button("Remove", remove_flight) { key = "remove flight" })))
      {
         weight = 1,
      };

      NumberField coordinate(string key, int? value)
      {
         return FormParts.number(null, (long)(value ?? 0), Rules.MIN_COORDINATE, Rules.MAX_COORDINATE,
                                 n => set(key, (long)n)) with
         {
            key = $"flight {key}",
         };
      }
   }

   private async Task add_flight()
   {
      if (map_name is not string map)
      {
         explain("Add flight point", "map");
      }
      else if ((await host.ask_text("Add flight point", "Name (lower case):"))?.Trim() is string name &&
               edit_world("Add flight point", data => MapField.add_flight_point(
                  data, name, map, new Cell(Rules.MIN_COORDINATE, Rules.MIN_COORDINATE))))
      {
         picked_flight = name;
         refresh();
      }
   }

   private void remove_flight()
   {
      if (picked_flight is string name)
      {
         edit_world("Remove flight point", data => MapField.remove_flight_point(data, name));
      }
      else
      {
         explain("Remove flight point", "flight point");
      }
   }

   // -- fade rules ------------------------------------------------------------------------------------------------

   private Group rules_group(JsonObject world)
   {
      List<string> kinds = MapField.names(world, MapField.MAP_KINDS);
      TableColumn kind(string title) => new(title, CellKind.Choice) { options = [ANY_KIND, .. kinds] };
      TableColumn color(string title) => new(title, CellKind.Choice) { options = MapField.fade_colors };
      List<IReadOnlyList<TableCell>> rows = MapField.fade_rules(world).Select(IReadOnlyList<TableCell> (rule) =>
         rule_keys.Select((key, i) => new TableCell(Rules.text_of(rule.get(
            key, i < MapField.rule_sides.Count ? ANY_KIND : MapField.fade_colors[0])))).ToList()).ToList();
      return new Group("Fade rules (the first that matches a warp's maps' kinds)", new Row(
         new Table([kind("From kind"), kind("To kind"), color("Fade out"), color("Fade in")], rows)
         {
            key = "rules", weight = 1, selected_row = picked_rule < rows.Count ? picked_rule : -1,
            select = (row, _) =>
            {
               picked_rule = row;
               refresh();
            },
            commit = (row, column, text) =>
            {
               picked_rule = row;
               edit_world("Fade rule", data => MapField.set_fade_rule(data, row, rule_keys[column],
                                                                      text == ANY_KIND ? null : text));
            },
         },
         new Column(
            new Button("Add", () => edit_world("Add fade rule", data => picked_rule = MapField.add_fade_rule(data)))
            {
               key = "add rule", tip = "Any kind to any kind, white out and in",
            },
            new Button("Remove",
                       () => edit_rule("Remove fade rule", MapField.remove_fade_rule)) { key = "remove rule" },
            new Button("Up", () => move_rule(-1)) { tip = "Earlier: checked first" },
            new Button("Down", () => move_rule(1)))))
      {
         weight = 1,
      };
   }

   private void move_rule(int by)
   {
      edit_rule("Move fade rule", (data, row) => picked_rule = MapField.move_fade_rule(data, row, by));
   }

   private void edit_rule(string label, Action<JsonObject, int> change)
   {
      if (picked_rule < 0 || picked_rule >= MapField.fade_rules(world!.file.data).Count)
      {
         explain(label, "fade rule");
      }
      else
      {
         edit_world(label, data => change(data, picked_rule));
      }
   }
}
