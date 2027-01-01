using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Events tab: a map's warps, triggers and signs, and the world's step hooks.</summary>
public sealed class EventsPanel : MapTabPanel
{
   private const string OWN_AREA = "its own area";
   private const string WORLD_TRANSITION = "(world default)";
   private const string ANY_FACING = "any";
   private const string NONE = "";
   private const string DEFAULT_DIRECTION = "down";
   private const int MAX_WARP = EventCompiler.MAX_WARPS - 1;
   private const int DEFAULT_HOOK_PERIOD = 16;
   private const double EVENTS_WEIGHT = 3;
   private const double WORLD_WEIGHT = 1;

   private static readonly TableColumn[] columns = [new("Event"), new("Cell"), new("What")];

   private readonly EventChoice choice = new();
   private Cell cell;
   private string? picked_hook;

   /// <summary>Creates the tab.</summary>
   /// <param name="page">The page it is on.</param>
   /// <param name="additions">Where it adds its map tool, overlay, hover text and check.</param>
   public EventsPanel(WorldPage page, MapAdditions additions) : base(page)
   {
      additions.tools.Add(new EventTool(choice));
      additions.overlays.Add(EventChoice.overlay);
      additions.hover_texts.Add(EventChoice.hover_text);
      additions.checks.Add(EventEdits.notices);
   }

   /// <inheritdoc/>
   public override string id => "events";

   /// <inheritdoc/>
   public override string title => "Events";

   private PlacedEvent? chosen => choice.of(map?.data, map_name);

   /// <inheritdoc/>
   protected override void map_changed() => choice.clear();

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      if (map is not Document document)
      {
         return new Column(map_row(open), new Label("This world has no map to show."));
      }

      ScriptNames? names = open.names().value;
      List<PlacedEvent> events = EventEdits.all(document.data);
      PlacedEvent? shown = chosen;

      if (shown is not null)
      {
         cell = Cells.of(shown.data.get("at")) ?? cell;
      }

      Column list = new(
         map_row(open), area_row(open, document),
         new Table(columns, events.Select(event_row).ToList())
         {
            key = "events", weight = 1, select = (row, _) => pick(events, row),
            selected_row = events.FindIndex(e => e.kind == shown?.kind && e.index == shown.index),
         },
         new Row([
            .. EventEdits.KINDS.Select(kind => new Button($"Add {kind.Value}", () => add(kind.Key))
            {
               tip = $"A new {kind.Value} at the cell in the form (or use the Events map tool to click one)",
            }),
            new Button("Remove", remove)
            {
               tip = "Remove the chosen event (warps after it are renumbered everywhere)",
            },
         ]),
         new Group("Chosen event", form(open, names, shown)), problems(open))
      {
         weight = 1,
      };
      return new Split(true, list with { weight = EVENTS_WEIGHT },
                       new Group("World", world_box(open, names)) { weight = WORLD_WEIGHT });
   }

   private static IReadOnlyList<TableCell> event_row(PlacedEvent placed)
   {
      string at = Cells.of(placed.data.get("at")) is Cell found ? $"{found.x},{found.y}" : "?,?";
      return [$"{EventEdits.KINDS[placed.kind]} {placed.index}", at, EventEdits.describe(placed.kind, placed.data)];
   }

   private Row area_row(World open, Document document)
   {
      string name = map_name!;
      string root = EventEdits.area(document.data, name);
      List<string> areas = [OWN_AREA, .. open.map_names.Where(n => n != name)];
      return new Row(
         Choice.of("Area", areas, areas.Contains(root) ? root : OWN_AREA, picked =>
         {
            string? given = picked == OWN_AREA ? null : picked;

            if ((given ?? name) != root)
            {
               edit_map("Set area", data => EventEdits.set_area(data, name, given));
            }
         }) with
         {
            weight = 1,
            tip = "The outdoor map whose area this map is in: leaving the area clears its area flags and variables. " +
                  "Interiors name their town; outdoor maps are their own area.",
         },
         new Check("Events on unpainted cells", EventEdits.takes_unpainted(document.data),
                   on => edit_map("Unpainted events", data => EventEdits.set_takes_unpainted(data, on)))
         {
            tip = "Lets this map's warps, triggers and objects stand on unpainted cells, and warps land on them " +
                  "(imported data kept as its source has it; the walker never steps onto such a cell by itself)",
         });
   }

   private Label problems(World open)
   {
      return new Label(MapNotice.lines(EventEdits.notices(open, map_name!), "No event problems.")) { key = "problems" };
   }

   // -- the chosen event ------------------------------------------------------------------------------------------

   private Column form(World open, ScriptNames? names, PlacedEvent? placed)
   {
      if (placed is null)
      {
         return new Column(new Label("Choose an event, or add one.", TextStyle.Muted), cell_row(NONE, null));
      }

      List<Node?> rows =
      [
         cell_row(placed.kind, placed),
         FormParts.number("Level", placed.data.get("elevation"), 0, Rules.MAX_ELEVATION,
                          n => set("elevation", (long)n)) with
         {
            tip = "0: any level",
         },
         .. placed.kind switch
         {
            EventEdits.WARPS => warp_rows(open, placed.data),
            EventEdits.TRIGGERS => trigger_rows(names, placed.data),
            _ => sign_rows(names, placed.data),
         },
      ];
      return new Column(rows);
   }

   private Row cell_row(string kind, PlacedEvent? placed)
   {
      void move(Cell to)
      {
         cell = to;

         if (placed is null)
         {
            refresh();
         }
         else if (Cells.of(placed.data.get("at")) != to)
         {
            edit_map($"Move {EventEdits.KINDS[kind]}", data =>
            {
               EventEdits.move(data, kind, placed.index, to);
               choice.select(map_name, kind, placed.index, to);
            });
         }
      }

      return FormParts.cell("Cell (x, y)", cell, move);
   }

   private IEnumerable<Node?> warp_rows(World open, JsonObject data)
   {
      string trigger = data.text("trigger") ?? EventEdits.STEP;
      string direction = data.text("direction") ?? DEFAULT_DIRECTION;
      yield return Choice.of("To map", [.. open.map_names, EventCompiler.DYNAMIC], data.text("to"),
                             name => set("to", name)) with
      {
         tip = $"The map it lands on; '{EventCompiler.DYNAMIC}': the game decides when the warp fires (the exit of a " +
               "shared interior back to where the player came from)",
      };
      yield return FormParts.number("Its warp", data.get("warp"), 0, MAX_WARP, n => set("warp", (long)n));
      yield return Choice.of("Fires on", EventCompiler.WARP_TRIGGERS, trigger, set_trigger) with
      {
         tip = "step: arriving on the cell warps; press: pressing the direction while standing on it warps; arrow: " +
               "the " +
               "same, facing that way already (map-edge arrows); door: pressing the direction facing it from the " +
               "cell " +
               "before it (the game opens the door); none: never fires (a landing other warps name)",
      };
      yield return Choice.of("Direction", Rules.DIRECTIONS, direction, name => set("direction", name)) with
      {
         enabled = EventEdits.DIRECTED.Contains(trigger),
      };
      yield return Choice.of("Transition", [WORLD_TRANSITION, .. EventCompiler.TRANSITIONS],
                             data.text("transition") ?? WORLD_TRANSITION,
                             name => set("transition", name == WORLD_TRANSITION ? null : name)) with
      {
         tip = "How the screen changes on this warp; the world's default when not set (the Locations tab sets it)",
      };
      yield return FormParts.named("Door", data.text("door"), WorldDoors.doors(open),
                                   name => set("door", given(name))) with
      {
         tip = "The door animation (an asset door:NAME of the game's asset manifest) this warp's cell plays when the " +
               "warp sequence opens it; it wins over a binding by metatile (Doors and draw order). Empty: none",
      };
   }

   private IEnumerable<Node?> trigger_rows(ScriptNames? names, JsonObject data)
   {
      string? variable = data.text("var");
      yield return script_field(names, data);
      yield return Choice.of("While variable", [NONE, .. names?.variables.Keys ?? []], variable ?? NONE, name =>
         set(name.Length > 0 ? new JsonObject { ["var"] = name, ["value"] = data.integer("value", 0) }
                             : new JsonObject { ["var"] = null, ["value"] = null }));
      yield return FormParts.number("Holds", data.get("value") ?? 0L, int.MinValue, int.MaxValue,
                                    n => set("value", (long)n)) with
      {
         enabled = variable is not null,
      };
      yield return Choice.of("Runs", EventCompiler.TRIGGER_RUNS, data.text("run") ?? EventEdits.STEP,
                             name => set("run", name == EventEdits.STEP ? null : name)) with
      {
         tip = "step: the walker stops and the script runs (it may show messages and wait); immediate: the script " +
               "runs " +
               "to its end at once, the walker keeps walking and the cell's next events are still checked (its " +
               "script " +
               "may not wait)",
      };
      yield return FormParts.problem(EventEdits.immediate_problem(data, names?.waiting ?? new HashSet<string>()));
   }

   private IEnumerable<Node?> sign_rows(ScriptNames? names, JsonObject data)
   {
      yield return script_field(names, data);
      yield return Choice.of("Read facing", [ANY_FACING, .. Rules.DIRECTIONS], data.text("facing") ?? ANY_FACING,
                             name => set("facing", name == ANY_FACING ? null : name));
      yield return Choice.of("Gone once", [NONE, .. names?.flags ?? []], data.text("flag") ?? NONE,
                             name => set("flag", given(name))) with
      {
         tip = "Once this flag is set the sign is gone (hidden items: the script sets it)",
      };
   }

   private TextField script_field(ScriptNames? names, JsonObject data)
   {
      return FormParts.named("Script", data.text("script"), names?.scripts ?? [], name => set("script", given(name)));
   }

   private static string? given(string name) => name.Length > 0 ? name : null;

   private void set_trigger(string trigger)
   {
      set(EventEdits.DIRECTED.Contains(trigger)
             ? new JsonObject
             {
                ["trigger"] = trigger, ["direction"] = chosen?.data.text("direction") ?? DEFAULT_DIRECTION,
             }
             : new JsonObject
             {
                ["trigger"] = trigger == EventEdits.LANDING ? trigger : null, ["direction"] = null,
             });
   }

   private void set(string key, object? value) => set(new JsonObject { [key] = value });

   private void set(JsonObject fields)
   {
      if (chosen is not PlacedEvent placed || fields.All(f => JsonValues.same(placed.data.get(f.Key), f.Value)))
      {
         refresh();
         return;
      }

      edit_map($"Change {EventEdits.KINDS[placed.kind]}",
               data => EventEdits.set(data, placed.kind, placed.index, fields));
   }

   // -- adding and removing --------------------------------------------------------------------------------------

   private void pick(List<PlacedEvent> events, int row)
   {
      if (row >= 0 && row < events.Count)
      {
         PlacedEvent placed = events[row];
         choice.select(map_name, placed.kind, placed.index, Cells.of(placed.data.get("at")));
         refresh();
      }
   }

   private void add(string kind)
   {
      edit_map($"Add {EventEdits.KINDS[kind]}",
               data => choice.select(map_name, kind, EventEdits.add(data, kind, cell), cell));
   }

   private void remove()
   {
      if (chosen is not PlacedEvent placed)
      {
         explain("Remove", "event");
      }
      else if (edit_map($"Remove {EventEdits.KINDS[placed.kind]}",
                        _ => EventEdits.remove(world!, map_name!, placed.kind, placed.index)))
      {
         choice.clear();
         refresh();
      }
   }

   // -- the world -------------------------------------------------------------------------------------------------

   private Column world_box(World open, ScriptNames? names)
   {
      string? manifest = open.file.data.text("scripts");
      List<JsonObject> hooks = EventEdits.hooks(open.file.data);
      string about = names is not null
         ? $"\n{names.scripts.Count} scripts, {names.flags.Count} flags, {names.variables.Count} variables"
         : $"\n{open.names().error}";
      return new Column(
         new Label(manifest is null ? "Scripts: none (events that run scripts need one)"
                   : $"Scripts: {manifest}{about}")
         {
            key = "scripts",
         },
         new Button("Scripts manifest...", () => attempt(choose_scripts))
         {
            tip = "The scripts manifest events take scripts, flags and variables from; the game's project.json must " +
                  "name the same file",
         },
         new Label("Step hooks (game code runs every period-th step)"),
         FormParts.list("hooks", hooks.Select(hook_entry), picked_hook, name =>
         {
            picked_hook = name;
            refresh();
         }),
         new Row(new Button("Add", () => attempt(add_hook)) { key = "add hook" },
                 new Button("Remove", remove_hook) { key = "remove hook", tip = "Hook IDs after it shift down" }))
      {
         weight = 1,
      };
   }

   private static ListEntry hook_entry(JsonObject hook)
   {
      string name = Rules.text_of(hook.get("name"));
      string phase = hook.get("phase") is object given ? $", phase {Rules.text_of(given)}" : "";
      return new ListEntry(name, $"{name}: every {Rules.text_of(hook.get("period"))} steps{phase}");
   }

   private async Task choose_scripts()
   {
      if (world is not World open)
      {
         explain("Scripts manifest", "world");
      }
      else if (await host.open_file(new FileQuestion("Scripts manifest", ".json")) is string path)
      {
         edit_world("Set scripts manifest", data => World.set_scripts(data, open.file.folder, path));
      }
   }

   private async Task add_hook()
   {
      if ((await host.ask_text("Step hook",
                               "Name (an identifier, e.g. step_counter):"))?.Trim() is not { Length: > 0 } name ||
          await host.ask_text("Step hook", "Every how many steps (a power of two)?", $"{DEFAULT_HOOK_PERIOD}")
             is not string text)
      {
         return;
      }

      if (int.TryParse(text, out int period))
      {
         edit_world("Add step hook", data => EventEdits.add_hook(data, name, period));
      }
      else
      {
         say($"Step hook: {text} is not a number");
      }
   }

   private void remove_hook()
   {
      if (picked_hook is not string name)
      {
         explain("Remove step hook", "step hook");
      }
      else if (edit_world("Remove step hook", data => EventEdits.remove_hook(data, name)))
      {
         picked_hook = null;
         refresh();
      }
   }
}
