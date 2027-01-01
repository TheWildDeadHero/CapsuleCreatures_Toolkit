using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Fields;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>
/// The field's settings of a world and its maps, and the profile of the runner's frame (the Python editor's core
/// modules
/// map_field and field_profile, and the engine's field_compiler).
/// </summary>
internal static class FieldProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("field.map", map_field);
      table.add("field.check", request =>
      {
         FieldProfile found = FieldProfile.check(request.get("data"), "profile");
         return WorldDump.row(WorldDump.keyed(found.hooks, on => on), WorldDump.keyed(found.typed_hooks, kind => kind),
                              found.uses_intent, found.steps_fade);
      });
      table.add("field.edits", request =>
      {
         Document profile = new(request.child("data")!, "/nowhere/field.json", FieldProfile.SCHEMA);
         JsonArray outcome = EditRunner.run(profile, request.array("edits")!, (name, given) =>
            edit_frame(profile.data, name, given) ?? edit_rest(profile.data, name, given));
         outcome.Add(profile.data);
         outcome.Add(shown(profile.data));
         return outcome;
      });
      table.add("field.create", request =>
      {
         string path = request.text("path")!;
         Document project = Document.open(path, GameFile.PROJECT_SCHEMA);
         JsonArray outcome =
            EditRunner.run(project, new JsonArray([new JsonArray(["create"]), new JsonArray(["create"])]),
                                            (_, _) => FieldProfileFile.create(project));
         project.save();
         outcome.Add(FieldProfileFile.open(project, new Workspace(), project)?.data);
         return outcome;
      });
   }

   // -- the world and its maps --------------------------------------------------------------------------------------

   private static JsonArray map_field(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      List<string> followed = [];
      world.followed += followed.AddRange;
      Document map = world.map(request.text("map")!);
      JsonArray outcome = [];

      foreach (JsonArray edit in request.array("edits")!.OfType<JsonArray>())
      {
         Document target = edit[0] is string name && name.StartsWith("map_", StringComparison.Ordinal) ? map
            : world.file;
         outcome.AddRange(EditRunner.run(target, new JsonArray([edit]), (what, given) =>
            edit_world(world, what, given) ?? edit_map(map, world.file.data, what, given)));
      }

      outcome.Add(new JsonArray(MapField.lines(world)));
      outcome.Add(MapField.problem(world.file.data));
      world.save_all();
      outcome.Add(new JsonArray(followed));
      return outcome;
   }

   private static object? edit_world(World world, string name, EditArguments given)
   {
      JsonObject data = world.file.data;

      switch (name)
      {
         case "add_name":
            MapField.add_name(data, given.text(0), given.text(1));
            return null;
         case "remove_name":
            MapField.remove_name(world, given.text(0), given.text(1));
            return null;
         case "rename_name":
            return new JsonArray(MapField.rename_name(world, given.text(0), given.text(1), given.text(2)));
         case "add_level":
            return (long)MapField.add_level(data, given.number(0), given.number(1));
         case "set_level":
            MapField.set_level(data, given.number(0), given.text(1), given.number(2));
            return null;
         case "remove_level":
            MapField.remove_level(world);
            return null;
         case "add_rule":
            return (long)MapField.add_fade_rule(data);
         case "set_rule":
            MapField.set_fade_rule(data, given.number(0), given.text(1), given.name(2));
            return null;
         case "remove_rule":
            MapField.remove_fade_rule(data, given.number(0));
            return null;
         case "move_rule":
            return (long)MapField.move_fade_rule(data, given.number(0), given.number(1));
         case "add_flight":
            MapField.add_flight_point(data, given.text(0), given.text(1), given.cell(2), given.name(3), given.text(4));
            return null;
         case "set_flight":
            MapField.set_flight_point(data, given.text(0), given.text(1), given[2]);
            return null;
         case "remove_flight":
            MapField.remove_flight_point(data, given.text(0));
            return null;
         default:
            return null;
      }
   }

   private static object? edit_map(Document map, JsonObject world, string name, EditArguments given)
   {
      switch (name)
      {
         case "map_darkness":
            MapField.set_darkness(map.data, world, given.number(0));
            break;
         case "map_tags":
            MapField.set_tags(map.data, world, given.texts(0)!);
            break;
         case "map_escape":
            MapField.set_escape_point(map.data, world, given[0] is true);
            break;
         case "map_kind":
            MapField.set_map_kind(map.data, world, given.name(0));
            break;
         default:
            break;
      }

      return null;
   }

   // -- the profile -------------------------------------------------------------------------------------------------

   private static object? edit_frame(JsonObject profile, string name, EditArguments given)
   {
      List<int> at() => ((JsonArray)given[0]!).OfType<long>().Select(i => (int)i).ToList();
      JsonArray path(IReadOnlyList<int> found) => WorldDump.numbers(found);

      switch (name)
      {
         case "insert":
            return path(FieldFrame.insert(profile, at(), given[1]!, given.name(2)));
         case "add_branch":
            return path(FieldFrame.add_branch(profile, at(), given.name(1), given.name(2)));
         case "set_condition":
            FieldFrame.set_condition(profile, at(), given.text(1), given.name(2));
            return null;
         case "remove":
            FieldFrame.remove(profile, at(), given.name(1));
            return null;
         case "move":
            return path(FieldFrame.move(profile, at(), given.number(1), given.name(2)));
         case "add_part":
            FieldFrame.add_part(profile, given.text(0));
            return null;
         case "remove_part":
            FieldFrame.remove_part(profile, given.text(0));
            return null;
         default:
            return null;
      }
   }

   private static object? edit_rest(JsonObject profile, string name, EditArguments given)
   {
      switch (name)
      {
         case "fade_style":
            FieldProfileEdits.set_fade_style(profile, given.name(0));
            break;
         case "fade_value":
            FieldProfileEdits.set_fade_value(profile, given.text(0), given[1]!);
            break;
         case "warp_choice":
            FieldProfileEdits.set_warp_choice(profile, given.text(0), given.text(1));
            break;
         case "warp_hooks":
            FieldProfileEdits.set_warp_hooks(profile, given.text(0), given.texts(1)!);
            break;
         case "warp_hook":
            FieldProfileEdits.set_warp_hook(profile, given.text(0), given.name(1));
            break;
         case "load_frames":
            FieldProfileEdits.set_load_frames(profile, given.number(0));
            break;
         case "load_frame_hook":
            FieldProfileEdits.set_load_frame_hook(profile, given.number(0), given.name(1));
            break;
         case "field_runs":
            FieldProfileEdits.set_field_runs(profile, given[0] is true);
            break;
         case "fade_in":
            FieldProfileEdits.set_fade_in(profile, given.name(0), given.number(1));
            break;
         case "warp_starting":
            FieldProfileEdits.set_warp_starting(profile, given.name(0));
            break;
         case "intent":
            FieldProfileEdits.set_intent(profile, given.name(0));
            break;
         case "add_step":
            return (long)FieldProfileEdits.add_step(profile, given.text(0), given.name(1));
         case "remove_step":
            FieldProfileEdits.remove_step(profile, given.number(0));
            break;
         case "move_step":
            return (long)FieldProfileEdits.move_step(profile, given.number(0), given.number(1));
         case "no_step_on":
            FieldProfileEdits.set_no_step_on(profile, given.texts(0)!);
            break;
         case "script_hook":
            FieldProfileEdits.set_script_hook(profile, given.text(0), given.name(1));
            break;
         case "cell_hook":
            FieldProfileEdits.set_cell_hook(profile, given.text(0), given.name(1));
            break;
         case "spotters_stop":
            FieldProfileEdits.set_spotters_stop(profile, given[0] is true);
            break;
         default:
            break;
      }

      return null;
   }

   private static JsonArray shown(JsonObject profile)
   {
      JsonArray lines(string? part) => WorldDump.list(FieldFrame.lines(profile, part), line => WorldDump.row(
         WorldDump.numbers(line.path), line.depth, line.text));
      return WorldDump.row(
         lines(null), WorldDump.list(FieldFrame.parts(profile), part => WorldDump.row(part, lines(part))),
         WorldDump.list(FieldProfileEdits.step_order(profile), step => WorldDump.row(step.item, step.hook)),
         WorldDump.list(FieldProfileEdits.no_step_on(profile), move => move),
         WorldDump.list(FieldProfileEdits.script_hooks, key => FieldProfileEdits.script_hook(profile, key)),
         WorldDump.list(FieldProfile.cell_hooks,
                        key => FieldProfileEdits.cell_hook(profile, key)),
         FieldProfileEdits.spotters_stop(profile), FieldProfileEdits.intent(profile),
         FieldProfileEdits.warp_starting(profile), FieldProfileFile.problem(profile));
   }
}
