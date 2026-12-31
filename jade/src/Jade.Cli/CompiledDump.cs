using Jade.Core.Compilers;
using Jade.Core.Json;

namespace Jade.Cli;

/// <summary>A compiled map as JSON, with the names the engine's map compiler uses, to compare the two.</summary>
internal static class CompiledDump
{
   /// <summary>The keys of a map a worlds tree may fill in.</summary>
   private static readonly string[] resolved_keys =
      ["can_run", "darkness", "tags", "escape_point", "encounters", "location", "kind", "events"];

   /// <summary>Dumps a map.</summary>
   /// <param name="map">The compiled map.</param>
   /// <param name="resolved">The manifest it was compiled from.</param>
   public static JsonObject of(CompiledMap map, JsonObject resolved)
   {
      return new JsonObject
      {
         ["key"] = (long)map.key,
         ["layers"] = list(map.layers, l => numbers([l.bg, l.priority])),
         ["dictionary"] = new JsonArray(map.dictionary),
         ["metatiles"] = list(map.metatiles, numbers),
         ["tiles"] = list(map.tiles, tile),
         ["palettes"] = list(map.palettes, palette => numbers(palette.Select(c => c.bgr555))),
         ["anims"] = list(map.animations, animation),
         ["chunks"] = list(map.chunks, chunk),
         ["grid"] = numbers([map.grid.x, map.grid.y, map.grid.w, map.grid.h]),
         ["border_area"] = numbers([map.border_area.x, map.border_area.y, map.border_area.w, map.border_area.h]),
         ["border"] = list(map.border, layer => numbers(layer.Select(v => (int)v))),
         ["backdrop"] = (long)map.backdrop.bgr555,
         ["flags"] = (long)map.flags,
         ["darkness"] = (long)map.darkness,
         ["tags"] = (long)map.tags,
         ["object_view"] = numbers(map.object_view),
         ["override_sets"] = list(map.override_sets, override_set),
         ["resolved"] = new JsonArray(resolved_keys.Select(key => Manifests.strip(resolved.get(key)))),
      };
   }

   private static JsonArray numbers(IEnumerable<int> values) => new(values.Select(v => (object?)(long)v));

   private static JsonArray list<T>(IEnumerable<T> values, Func<T, object?> convert) => new(values.Select(convert));

   private static string tile(Tile tile)
   {
      return string.Concat(Enumerable.Range(0, Tile.PIXELS)
                                     .Select(i => tile.pixel(i % Tile.SIZE, i / Tile.SIZE, 0).ToString("x")));
   }

   private static JsonArray animation(MapAnimation animation)
   {
      TileAnimation source = animation.source;
      return
      [
         animation.name, (long)source.count, (long)source.period, (long)source.flags,
         list(source.frames, frame => list(frame, tile)),
         list(source.targets.Zip(animation.first), t => new JsonArray(
                 [(long)t.Second, (long)t.First.offset, (long?)t.First.phase])),
      ];
   }

   private static JsonArray chunk(CompiledChunk chunk)
   {
      return
      [
         (long)chunk.at.x, (long)chunk.at.y, new JsonArray(chunk.cells.Select(c => (object?)(long)c)),
         list(chunk.layers, layer => numbers(layer.Select(v => (int)v))),
      ];
   }

   private static JsonArray override_set(OverrideSet set)
   {
      return
      [
         set.name, set.persist, set.persist_name, (long)set.value,
         list(set.cells, c => new JsonArray([(long)c.cell.x, (long)c.cell.y, (long)c.layer,
                                             c.entries is null ? null : numbers(c.entries), (long)c.metatile])),
      ];
   }
}
