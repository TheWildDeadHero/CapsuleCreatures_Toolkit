using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>
/// The rules a world states: behaviors, levels, movement modes, draw order, interactions, doors by metatile, and the
/// override sets of its maps (the Python editor's core modules of these names).
/// </summary>
internal static class RuleProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("rules.edits", request =>
      {
         Document world = new(request.child("data")!, "/nowhere/world.json", MapFormat.WORLD_SCHEMA);
         JsonArray outcome =
            EditRunner.run(world, request.array("edits")!, (name, given) => apply(world.data, name, given));
         outcome.Add(world.data);
         return outcome;
      });
      table.add("rules.rows", request =>
      {
         JsonObject world = request.child("data")!;
         return WorldDump.row(rows(world), ElevationLevels.problem(world));
      });
      table.add("rules.order", request => WorldDump.list(DrawOrder.order(
         DrawOrder.rule(request.child("data")!),
         request.array("sprites")!.OfType<JsonArray>().Select((s, i) => new OrderedSprite(
            $"{i}", (int)(long)s[0]!, (int)(long)s[1]!,
               DrawOrder.level_priority(request.child("data")!, (int)(long)s[1]!)))),
         s => WorldDump.row(s.name, s.key, s.sub)));
      table.add("rules.overrides", overrides);
      table.add("rules.doors", request =>
      {
         World world = World.open(request.text("path")!);
         return WorldDump.row(
            WorldDump.keyed(world.map_names.ToDictionary(n => n, n => WorldDoors.cells(world, n)),
                            cells => WorldDump.list(cells, c => WorldDump.row(c.cell.x, c.cell.y, c.door, c.how))),
            new JsonArray(WorldDoors.doors(world)),
            WorldDump.list(WorldDoors.doors(world), d => WorldDoors.find(world, d) is { } found
                              ? WorldDump.row(found.map, found.place.cell.x, found.place.cell.y, found.place.how)
                              : null),
            new JsonArray(Interactions.problems(world)));
      });
   }

   private static object? apply(JsonObject world, string name, EditArguments given)
   {
      switch (name)
      {
         case "add_behavior":
            Behaviors.add(world, given.text(0));
            return null;
         case "set_kind":
            Behaviors.set_kind(world, given.text(0), given.text(1), given.name(2));
            return null;
         case "set_walls":
            Behaviors.set_walls(world, given.text(0), given.texts(1)!);
            return null;
         case "set_solid":
            Behaviors.set_solid(world, given.text(0), given[1] is true);
            return null;
         case "set_passable":
            Behaviors.set_passable(world, given.text(0), given.texts(1));
            return null;
         case "set_level":
            ElevationLevels.set(world, given.number(0), given.text(1), given[2]);
            return null;
         case "rename_level":
            return (long)ElevationLevels.rename(world, given.number(0), given.text(1));
         case "reset_levels":
            return ElevationLevels.reset(world);
         case "add_mode":
            MovementModes.add(world, given.text(0));
            return null;
         case "rename_mode":
            return new JsonArray(MovementModes.rename(world, given.text(0), given.text(1)));
         case "remove_mode":
            return new JsonArray(MovementModes.remove(world, given.text(0)));
         case "move_mode":
            return MovementModes.move(world, given.text(0), given.number(1));
         case "set_mode":
            MovementModes.set(world, given.text(0), given.text(1), given[2]);
            return null;
         case "set_order":
            DrawOrder.set(world, given.text(0), given[1]);
            return null;
         case "set_base":
            DrawOrder.set_base(world, given.number(0), given.number(1));
            return null;
         case "reset_order":
            DrawOrder.reset(world);
            return null;
         case "add_rule":
            return (long)Interactions.add(world, (JsonObject)given[0]!, given[1] is long at ? (int)at : null);
         case "set_rule":
            Interactions.set(world, given.number(0), (JsonObject)given[1]!);
            return null;
         case "remove_rule":
            Interactions.remove(world, given.number(0));
            return null;
         case "move_rule":
            return (long)Interactions.move(world, given.number(0), given.number(1));
         case "add_binding":
            return (long)WorldDoors.add(world, given.text(0), given.text(1), given.text(2));
         case "set_binding":
            WorldDoors.set(world, given.number(0), given.text(1), given.text(2), given.text(3));
            return null;
         case "remove_binding":
            WorldDoors.remove(world, given.number(0));
            return null;
         default:
            throw new InvalidOperationException($"no edit {name}");
      }
   }

   private static JsonArray rows(JsonObject world)
   {
      return WorldDump.row(
         WorldDump.list(Behaviors.rows(world), b => WorldDump.row(
                           b.index, b.name, b.solid, texts(b.passable), b.kind, b.direction, texts(b.walls))),
         WorldDump.list(ElevationLevels.rows(world), l => WorldDump.row(
                           l.index, l.name, l.meets, l.on_arrive, l.priority, WorldDump.numbers(l.met))),
         WorldDump.list(MovementModes.rows(world), m => WorldDump.row(
                           m.index, m.name, m.walk, m.run, m.can_run, m.first_animation, texts(m.passable),
                           texts(m.enters), m.dismount, m.turn_frames, m.bumps, m.keeps_moving)),
         DrawOrder.is_set(world), DrawOrder.rule(world),
            new JsonArray(Interactions.rules(world).Select(Interactions.describe)));
   }

   private static JsonArray? texts(IReadOnlyList<string>? list) => list is null ? null : new JsonArray(list);

   /// <summary>Edits the override sets of a world's maps and saves it.</summary>
   private static JsonArray overrides(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      string map = request.text("map")!;
      Document document = world.map(map);
      JsonArray outcome = EditRunner.run(document, request.array("edits")!, (name, given) =>
      {
         switch (name)
         {
            case "add_set":
               OverrideSets.add(world, map, given.text(0), Cells.of(given[1])!.Value, given.number(2), given.name(3));
               return null;
            case "remove_set":
               OverrideSets.remove(world, map, given.text(0));
               return null;
            case "rename_set":
               return new JsonArray(OverrideSets.rename(world, map, given.text(0), given.text(1)));
            case "set_persist":
               OverrideSets.set_persistence(document.data, given.text(0),
                                            new Persistence(given.text(1), given.name(2), given[3]));
               return null;
            case "paint":
               OverrideSets.paint(document.data, given.text(0), cells(given[1]), given.number(2), given.name(3),
                                  (given[4] as JsonArray)?.Select(e => (int)(long)e!).ToList());
               return null;
            case "erase":
               return (long)OverrideSets.erase(document.data, given.text(0), cells(given[1]), given.number(2));
            default:
               throw new InvalidOperationException($"no edit {name}");
         }
      });
      outcome.Add(new JsonArray(OverrideSets.notices(world, map)
         .Where(n => n.is_error || request.get("names") is true).Select(n => $"{n.is_error} {n.message}")));

      foreach (string name in OverrideSets.names(document.data))
      {
         outcome.Add(WorldDump.row(OverrideSets.render(world, map, name, true) is PixelImage on
                                      ? TilesetProbes.picture(on)
                                      : null, OverrideSets.render(world, map, name, false) is PixelImage off
                                      ? TilesetProbes.picture(off)
                                      : null));
      }

      world.save_all();
      return outcome;
   }

   private static List<Cell> cells(object? value) => ((JsonArray)value!).Select(c => Cells.of(c)!.Value).ToList();
}
