using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <content>The form of the chosen object.</content>
public sealed partial class ObjectsPanel
{
   private const string DEFAULT_FACING = "down";
   private const string SPOTTER = "spotter";

   private static readonly (string key, string label, string tip)[] options =
   [
      ("walk_anim", "walk anim", "animates while moving"), ("step_anim", "step anim", "animates while standing"),
      ("direction_fix", "fixed facing", "keeps its facing while moving"),
      ("through", "through", "walks through everything and is walked through"),
      ("on_top", "on top", "drawn above everything"),
   ];

   private Column form(World open, Compiled<ScriptNames> names, JsonObject data)
   {
      IReadOnlyList<string> flags = names.value?.flags ?? [];
      string movement = data.text("movement") ?? ObjectEdits.STATIC;
      JsonObject world_data = open.file.data;
      return new Column([
         new TextField("Name", data.text("name") ?? "", name => rename(name.Trim())),
         FormParts.cell("Cell (x, y)", cell, move),
         FormParts.number("Level", data.get("elevation") ?? 0L, 0, Rules.MAX_ELEVATION,
                          n => set("elevation", (long)n)) with
         {
            tip = "0: any level",
         },
         FormParts.named("Sprite", data.text("sprite"), sprite_names(open), name =>
         {
            if (name.Length > 0)
            {
               set("sprite", name);
            }
         }) with
         {
            tip = "The sprite asset ('sprite:NAME'); one the game's assets lack is invisible in game",
         },
         Choice.of("Facing", Rules.DIRECTIONS, data.text("facing") ?? DEFAULT_FACING, name => set("facing", name)),
         Choice.of("Movement", ObjectEdits.movements, movement, name => set("movement", name)) with
         {
            tip = "static: stands; look_around: turns now and then; wander: random steps in its range box; pace_*: " +
                  "walks " +
                  "to and fro within its range; approach: steps towards the player; custom: follows its move route. " +
                  "Other types: turn, roam, rotate, patrol, circuit, mirror (copies the player), in_place, invisible",
         },
         MovementSettings.view(movement, data.child("movement_args"), MovementModes.names(world_data),
                               given => set("movement_args", given)),
         range_row("Range (x, y)", "range", data.array("range"), ObjectEdits.RANGED.Contains(movement),
                   range => set("range", range)),
         new Row(FormParts.number("Speed", data.get("speed") ?? (long)ObjectCompiler.DEFAULT_SPEED,
                                  ObjectEdits.LOWEST_PACE,
                                  RouteCompiler.MAX_SPEED, n => set("speed", (long)n)),
                 FormParts.number("frequency", data.get("frequency") ?? (long)ObjectCompiler.DEFAULT_FREQUENCY,
                                  ObjectEdits.LOWEST_PACE, RouteCompiler.MAX_FREQUENCY,
                                     n => set("frequency", (long)n))),
         option_row("option", data.child("options"), true, set_option),
         new Label("Move route"),
         route_box.view(data.child("route"), $"{map_name}/{data.text("name")}", route_flags(names),
                        movement == ObjectEdits.CUSTOM),
         FormParts.named("Script", data.text("script"), names.value?.scripts ?? [],
                         name => set("script", name.Length > 0 ? name : null)),
         Choice.of("Trigger", ObjectCompiler.TRIGGERS, data.text("trigger") ?? ObjectEdits.ACTION,
                   name => set("trigger", name)) with
         {
            tip = "action: the player faces it and presses A; player_touch: the player walks into it; event_touch: " +
                  "it " +
                  "walks into the player (or the player into it); autorun: runs again and again, the player waits; " +
                  "parallel: runs alongside play",
         },
         optional("Kind", object_kinds(world_data), data.text("kind"), "kind") with
         {
            tip = "A kind of the world's object kinds (a bush, a boulder): the battle structure's field actions on " +
                  "that " +
                  "kind are offered when the player faces it and it has no script",
         },
         optional("Hidden while", flags, data.text("flag"), "flag") with
         {
            tip = "The object is hidden while this flag is set (a script sets it: items picked up, people who left)",
         },
         new Check("give it self switches A-D", data.get("self_switches") is true,
                   on => set("self_switches", on ? true : null))
         {
            tip = "Objects whose pages or scripts use self switches get them anyway",
         },
         .. spotter_rows(data.child(SPOTTER), flags),
      ]);
   }

   private IEnumerable<Node?> spotter_rows(JsonObject? spotter, IReadOnlyList<string> flags)
   {
      long sight = spotter?.integer("sight", 0) ?? 0;
      yield return FormParts.number("Spotter sight", sight, 0, ObjectCompiler.MAX_SIGHT,
                                    n => set("sight", n > 0 ? (long)n : null)) with
      {
         tip = "0: not a spotter. A spotter: when it faces the player within this many cells, it walks up and runs " +
               "its " +
               "script",
      };
      yield return optional("Sight off once", flags, spotter?.text("until"), "until") with
      {
         enabled = sight > 0,
            tip = "Once this flag is set (by its script, say), the spotter no longer spots the player",
      };
   }

   private Choice optional(string label, IReadOnlyList<string> names, string? chosen_name, string key)
   {
      return Choice.of(label, [NONE, .. names], chosen_name ?? NONE, name => set(key, name.Length > 0 ? name : null));
   }

   private static Row range_row(string label, string key, JsonArray? range, bool is_open, Action<JsonArray> set)
   {
      const int AXES = 2;
      long[] cells = range is { Count: AXES } && range.All(n => n is long) ? [(long)range[0]!, (long)range[1]!]
         : [1, 1];
      return new Row(
         new Label(label),
         FormParts.number(null, cells[0], 0, ObjectCompiler.MAX_RANGE, n => set([(long)n, cells[1]])) with
         {
            key = $"{key} x", enabled = is_open,
         },
         FormParts.number(null, cells[1], 0, ObjectCompiler.MAX_RANGE, n => set([cells[0], (long)n])) with
         {
            key = $"{key} y", enabled = is_open,
         });
   }

   private static Row option_row(string key, JsonObject? given, bool is_open, Action<string, bool> set)
   {
      return new Row([.. options.Select(option => new Check(
         option.label, (given?.get(option.key) ?? ObjectEdits.OPTIONS[option.key]) is true, on => set(option.key, on))
      {
         key = $"{key} {option.key}", tip = option.tip, enabled = is_open,
      })])
      {
         wraps = true,
      };
   }

   private static List<string> sprite_names(World open)
   {
      return ObjectEdits.sprites(open)?.Order(StringComparer.Ordinal).ToList() ?? [];
   }

   private static List<string> object_kinds(JsonObject world)
   {
      try
      {
         return WorldSettings.object_kinds(world);
      }
      catch (ManifestError)
      {
         return [];
      }
   }

   /// <summary>The flags routes can name; null (any) while the scripts can't be read.</summary>
   private static IReadOnlyList<string>? route_flags(Compiled<ScriptNames> names) => names.value?.flags;

   // -- changing it ----------------------------------------------------------------------------------------------

   private void set(string key, object? value)
   {
      if (chosen is not { } one)
      {
         return;
      }

      object? now = key is "sight" or "until" ? one.data.child(SPOTTER)?.get(key) : one.data.get(key) ?? key switch
      {
         "elevation" => 0L,
         "facing" => DEFAULT_FACING,
         "movement" => ObjectEdits.STATIC,
         "speed" => (long)ObjectCompiler.DEFAULT_SPEED,
         "frequency" => (long)ObjectCompiler.DEFAULT_FREQUENCY,
         "trigger" => ObjectEdits.ACTION,
         _ => null,
      };

      if (JsonValues.same(now, value) || (value is null && now is 0L))
      {
         refresh();
         return;
      }

      edit_map("Change object", data => ObjectEdits.set(data, one.index, new JsonObject { [key] = value }));
   }

   private void rename(string name)
   {
      if (chosen is { } one && name != one.data.text("name"))
      {
         edit_map("Rename object", data =>
         {
            ObjectEdits.rename(data, one.index, name);
            choice.select(map_name, one.index, name);
         });
      }
   }

   private void move(Cell to)
   {
      if (chosen is { } one && Cells.of(one.data.get("at")) != to)
      {
         edit_map("Move object", data => ObjectEdits.move(data, one.index, to));
      }
   }

   private void set_option(string option, bool on)
   {
      if (chosen is { } one)
      {
         edit_map("Change option", data => ObjectEdits.set_option(data, one.index, option,
                                                                  on == ObjectEdits.OPTIONS[option] ? null : on));
      }
   }

   private void set_route(string? text, bool? repeats, bool? skips, int? page)
   {
      if (chosen is { } one)
      {
         edit_map(text is null ? "Remove route" : "Set route",
                  data => ObjectEdits.set_route(data, one.index, text, repeats, skips, page));
      }
   }
}
