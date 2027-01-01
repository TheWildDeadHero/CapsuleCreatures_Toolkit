using Jade.Core.Assets;
using Jade.Core.Assets.Doors;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;
using static Jade.Cli.Probes.EditRun;

namespace Jade.Cli.Probes;

/// <summary>Probes of the door editor: edits of door assets, their pictures and sounds.</summary>
internal static class DoorProbes
{
   private const int A = 0;
   private const int B = 1;
   private const int C = 2;
   private const int D = 3;
   private const int E = 4;
   private const int F = 5;

   private static readonly Dictionary<string, EditOperation> doors = new()
   {
      ["create"] = (d, a) => nothing(() => DoorEdits.create(d, text(a, A), number(a, B), number(a, C), text(a, D),
                                                            integer(a[E]))),
      ["cells"] = (d, a) => nothing(() => DoorEdits.set_cells(d, text(a, A), number(a, B), number(a, C))),
      ["layers"] = (d, a) => nothing(() => DoorEdits.set_layers(d, text(a, A), number(a, B))),
      ["show"] = (d, a) => nothing(() => DoorEdits.set_show(d, text(a, A), text(a, B))),
      ["exit"] = (d, a) => nothing(() => DoorEdits.set_exit(d, text(a, A), text(a, B))),
      ["load_at"] = (d, a) => nothing(() => DoorEdits.set_load_at(d, text(a, A), integer(a[B]))),
      ["frame_tiles"] = (d, a) => nothing(() => DoorEdits.set_frame_tiles(d, text(a, A), number(a, B))),
      ["sounds"] = (d, a) => nothing(() => DoorEdits.set_sounds(d, text(a, A), a[B] as string, a[C] as string)),
      ["entry"] = (d, a) => nothing(() => DoorEdits.set_entry(d, text(a, A), (number(a, B), number(a, C), number(a, D)),
                                                              DoorEntry.parse(text(a, E)), number(a, F))),
      ["steps"] = (d, a) => nothing(() => DoorEdits.set_steps(d, text(a, A), text(a, B), (a[C] as JsonArray)?
                                             .OfType<JsonArray>().Select(s => (s[0], (long)s[1]!)).ToList())),
      ["sheet"] = (d, a) => DoorEdits.set_sheet(d, text(a, A), Path.Combine(d.folder, text(a, B))),
      ["look"] = (d, a) => look(d, text(a, A)),
   };

   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table) => table.add("doors.edits", request => run(request, doors));

   private static int number(JsonArray arguments, int at) => (int)(long)arguments[at]!;

   /// <summary>What the panel shows of a door.</summary>
   private static JsonObject look(Document manifest, string key)
   {
      JsonObject door = manifest.asset(key);
      (int w, int h) = DoorEdits.cells_of(door);
      int layers = DoorEdits.layers_of(door);
      int frames = DoorEdits.has_tiles(door) ? 1 : door.array("frames")!.Count;
      JsonObject seen = new()
      {
         ["entries"] = new JsonArray(from frame in Enumerable.Range(0, frames)
                                     from cell in Enumerable.Range(0, w * h)
                                     from layer in Enumerable.Range(0, layers)
                                     from slot in Enumerable.Range(0, DoorEdits.slots.Count)
                                     select DoorEntry.text_of(DoorEdits.entry_of(door, cell, layer, slot, frame))),
         ["open"] = new JsonArray(DoorEdits.timeline(door, DoorEdits.OPEN)),
         ["close"] = new JsonArray(DoorEdits.timeline(door, DoorEdits.CLOSE)),
         ["reverse"] = DoorEdits.is_reverse(door), ["sounds"] = new JsonArray(DoorSounds.of(manifest).problems(door)),
      };

      if (manifest.compile_asset(door).compiled?.doors.SingleOrDefault() is not CompiledDoor compiled)
      {
         return seen;
      }

      List<int?> shown = [null, .. Enumerable.Range(0, compiled.frames).Select(frame => (int?)frame)];
      seen["alone"] = new JsonArray(shown.Select(frame => digest(DoorPicture.alone(compiled, frame))));
      World world = World.open(DoorSounds.worlds_near(manifest.path)[0]);

      if (WorldDoors.find(world, key) is (string map, DoorCell place))
      {
         seen["place"] = new JsonArray([map, (long)place.cell.x, (long)place.cell.y, place.how]);
         seen["on_map"] = new JsonArray(shown.Select(
            frame => DoorPicture.on_map(world, map, place.cell, compiled, frame) is PixelImage image ? digest(image)
               : null));
      }

      return seen;
   }
}
