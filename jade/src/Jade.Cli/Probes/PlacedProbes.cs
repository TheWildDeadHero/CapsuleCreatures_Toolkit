using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>What stands on maps: events and objects (the Python editor's core modules events and objects).</summary>
internal static class PlacedProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("placed.events", events);
      table.add("placed.objects", objects);
      table.add("placed.names", names);
      table.add("placed.import", request =>
      {
         JsonObject map = request.child("map")!;
         World world = World.open(request.text("path")!);
         return WorldDump.row(ObjectEdits.import(map, request.get("known") is true ? world.names().value : null), map);
      });
   }

   /// <summary>What the scripts declare, and what is wrong with the events and locations that use them.</summary>
   private static JsonArray names(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      Compiled<ScriptNames> found = world.names();
      JsonObject variables = [];

      foreach ((string name, ScriptVariable variable) in found.value?.variables ??
                                                         new Dictionary<string, ScriptVariable>())
      {
         variables[name] = new JsonArray { variable.lowest, variable.highest };
      }

      return
      [
         new JsonArray(found.value?.scripts ?? []), new JsonArray(found.value?.flags ?? []), variables, found.error,
         new JsonArray(found.value?.waiting.Order(StringComparer.Ordinal) ?? Enumerable.Empty<string>()),
         world.check_events(world.game_scripts), world.check_locations(),
      ];
   }

   private static JsonArray events(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      string map = request.text("map")!;
      Document document = world.map(map);
      JsonArray outcome = EditRunner.run(document, request.array("edits")!, (name, given) =>
      {
         switch (name)
         {
            case "add":
               return (long)EventEdits.add(document.data, given.text(0), given.cell(1), given.fields(2));
            case "set":
               EventEdits.set(document.data, given.text(0), given.number(1), given.fields(2)!);
               return null;
            case "move":
               EventEdits.move(document.data, given.text(0), given.number(1), given.cell(2));
               return null;
            case "remove":
               EventEdits.remove(world, map, given.text(0), given.number(1));
               return null;
            case "area":
               EventEdits.set_area(document.data, map, given.name(0));
               return null;
            case "unpainted":
               EventEdits.set_takes_unpainted(document.data, given[0] is true);
               return null;
            default:
               throw new InvalidOperationException($"no edit {name}");
         }
      });
      outcome.AddRange(EditRunner.run(world.file, request.array("world_edits")!, (name, given) =>
      {
         if (name == "add_hook")
         {
            EventEdits.add_hook(world.file.data, given.text(0), given.number(1),
                                given[2] is long phase ? (int)phase : null);
         }
         else
         {
            EventEdits.remove_hook(world.file.data, given.text(0));
         }

         return null;
      }));
      outcome.Add(WorldDump.list(EventEdits.all(document.data), e => WorldDump.row(
                                    EventEdits.describe(e.kind, e.data),
                                    EventEdits.door_front(e.data) is Cell front ? front.json() : null)));
      outcome.Add(notices(EventEdits.notices(world, map)));
      world.save_all();
      return outcome;
   }

   private static JsonArray objects(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      string map = request.text("map")!;
      Document document = world.map(map);
      JsonArray outcome = EditRunner.run(document, request.array("edits")!,
                                         (name, given) => edit_object(document.data, name, given));
      outcome.Add(WorldDump.list(ObjectEdits.of(document.data), o => WorldDump.row(
                                    ObjectText.describe(o),
                                    WorldDump.list(ObjectEdits.pages(o), ObjectText.describe_page),
                                    WorldDump.list(ObjectEdits.sight_cells(o), c => c.json()))));
      outcome.Add(notices(ObjectEdits.notices(world, map)));
      world.save_all();
      return outcome;
   }

   private static object? edit_object(JsonObject map, string name, EditArguments given)
   {
      switch (name)
      {
         case "add":
            return (long)ObjectEdits.add(map, given.cell(0), given.name(1), given.fields(2));
         case "set":
            ObjectEdits.set(map, given.number(0), given.fields(1)!);
            return null;
         case "rename":
            ObjectEdits.rename(map, given.number(0), given.text(1));
            return null;
         case "move":
            ObjectEdits.move(map, given.number(0), given.cell(1));
            return null;
         case "remove":
            return new JsonArray(ObjectEdits.remove(map, given.number(0)));
         case "set_route":
            ObjectEdits.set_route(map, given.number(0), given.name(1), given[2] as bool?, given[3] as bool?,
                                  given.index(4));
            return null;
         case "set_option":
            ObjectEdits.set_option(map, given.number(0), given.text(1), given[2] as bool?, given.index(3));
            return null;
         case "add_page":
            return (long)ObjectEdits.add_page(map, given.number(0), given.fields(1)!, given.fields(2));
         case "set_page":
            ObjectEdits.set_page(map, given.number(0), given.number(1), given.fields(2), given.fields(3));
            return null;
         case "move_page":
            ObjectEdits.move_page(map, given.number(0), given.number(1), given.number(2));
            return null;
         case "remove_page":
            ObjectEdits.remove_page(map, given.number(0), given.number(1));
            return null;
         case "view":
            ObjectEdits.set_view(map, (given[0] as JsonArray)?.Select(side => (int)(long)side!).ToList());
            return null;
         case "stacked":
            ObjectEdits.set_stacked(map, given[0] is true);
            return null;
         default:
            throw new InvalidOperationException($"no edit {name}");
      }
   }

   /// <summary>Notices as the comparisons send them.</summary>
   internal static JsonArray notices(IEnumerable<MapNotice> found)
   {
      return WorldDump.list(found, n => WorldDump.row(n.level, n.message, n.cell?.json()));
   }
}
