using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Worlds;

/// <summary>Brings maps and tilesets of another world into this one, with all they need.</summary>
public static class WorldImport
{
   private const string BEHAVIORS = "behaviors";
   private const string MODES = "vehicle_classes";
   private const string IMAGE_FOLDER = "sheets";
   private const int FALLBACK_START = 3;

   /// <summary>Imports maps and tilesets with all they need, as one undo step.</summary>
   /// <param name="world">The world they go into.</param>
   /// <param name="source">The world they are from.</param>
   /// <param name="maps">The maps.</param>
   /// <param name="tilesets">Tilesets besides those of the maps.</param>
   /// <returns>What came, then what to know about it, in lines.</returns>
   /// <exception cref="DocumentError">It can't be done; nothing changed.</exception>
   public static List<string> run(World world, World source, IReadOnlyList<string> maps,
                                  IReadOnlyList<string> tilesets)
   {
      return run(world, source, ImportPlan.of(world, source, maps, tilesets));
   }

   /// <summary>Imports what a plan says, as one undo step; new files are written with the next save.</summary>
   /// <param name="world">The world it goes into.</param>
   /// <param name="source">The world it is from.</param>
   /// <param name="plan">The plan, made for these worlds.</param>
   /// <returns>What came, then what to know about it, in lines.</returns>
   /// <exception cref="DocumentError">It can't be done; nothing changed.</exception>
   public static List<string> run(World world, World source, ImportPlan plan)
   {
      // Read before the world lists maps whose files aren't there yet.
      Compiled<ScriptNames> names = world.names();
      Dictionary<string, string> tileset_names = plan.tilesets.ToDictionary(t => t.name, t => t.new_name);
      List<(string name, JsonObject data, List<(JsonObject sheet, string stem, PixelImage image)> images)> tilesets =
         plan.tilesets.Where(t => !t.is_reused).Select(t => copy_tileset(source, t)).ToList();
      OrderedDictionary<string, JsonObject> maps = [];

      foreach (ImportedPart map in plan.maps)
      {
         maps[map.new_name] = copy_map(source, map, tileset_names);
      }

      List<string> notes = [];
      EditGroup.run("Import", () =>
      {
         world.file.edit("Import", () => add_to_world(world, source, plan, maps));

         foreach ((string name, JsonObject data, var images) in tilesets)
         {
            Document document = world.adopt("tilesets", name, data);

            foreach ((JsonObject sheet, string stem, PixelImage image) in images)
            {
               string path = DocumentImages.unique_path(document, IMAGE_FOLDER, stem);
               document.pending[path] = image;
               sheet["image"] = path;
            }
         }

         notes.AddRange(Encounters.import(world, source, plan.maps, maps));
         notes.AddRange(import_placed(world, plan, maps, names));
         notes.AddRange(Locations.import(world, source, maps));
      });

      foreach ((string name, JsonObject data) in maps)
      {
         world.adopt("maps", name, data);
      }

      List<string> lines =
      [
         .. plan.tilesets.Where(t => !t.is_reused).Select(t => $"tileset {t.name}{t.renamed}"),
         .. plan.maps.Select(m => $"map {m.name}{m.renamed}"), .. ImportPlan.listed("behaviors ", plan.behaviors),
         .. ImportPlan.listed("vehicle classes ", plan.modes),
         .. plan.names.SelectMany(n => ImportPlan.listed($"{ImportPlan.words(n.Key)} ", n.Value)),
      ];
      return [$"imported: {(lines.Count > 0 ? string.Join("; ", lines) : "nothing new")}", .. plan.notes, .. notes];
   }

   private static (string, JsonObject, List<(JsonObject, string, PixelImage)>) copy_tileset(World source,
                                                                                            ImportedPart part)
   {
      Document tileset = source.tileset(part.name);
      JsonObject data = JsonValues.copy_object(tileset.data);
      data["id"] = part.new_name;
      List<(JsonObject, string, PixelImage)> images = [];

      foreach (JsonObject sheet in data.array("sheets")?.objects().Where(s => s.text("image") is not null) ?? [])
      {
         string path = sheet.text("image")!;
         images.Add((sheet, Path.GetFileNameWithoutExtension(path), DocumentImages.read(tileset, path) ??
                     throw new DocumentError($"tileset {part.name}: cannot read the sheet image {path}")));
         sheet.Remove("image");
      }

      return (part.new_name, data, images);
   }

   private static JsonObject copy_map(World source, ImportedPart part, Dictionary<string, string> tileset_names)
   {
      JsonObject data = JsonValues.copy_object(source.map(part.name).data);
      string renamed(string name) => tileset_names.GetValueOrDefault(name, name);
      data["id"] = part.new_name;

      if (!MapDictionary.uses_all(data))
      {
         data["metatiles"] = new JsonArray((data.array("metatiles")?.OfType<string>() ?? []).Select(name =>
         {
            string tileset = MapDictionary.tileset_of(name);
            return renamed(tileset) + name[tileset.Length..];
         }));
      }

      if (data.array("tilesets") is JsonArray tilesets)
      {
         data["tilesets"] = new JsonArray(tilesets.Select(name => name is string text ? renamed(text) : name));
      }

      // A map without a dictionary uses its own world's first behavior.
      if (data.array(BEHAVIORS) is not { Count: > 0 })
      {
         data[BEHAVIORS] = new JsonArray([source.behavior_names.FirstOrDefault() ?? "normal"]);
      }

      return data;
   }

   /// <summary>Lists the new files in the world file, and adds the behaviors, modes, names and groups they
   /// need.</summary>
   private static void add_to_world(World world, World source, ImportPlan plan, OrderedDictionary<string,
                                    JsonObject> maps)
   {
      JsonObject data = world.file.data;

      if (plan.modes.Count > 0)
      {
         JsonArray theirs = source.file.data.array(MODES) ?? [];
         List<string> names = MovementModes.names(source.file.data);
         JsonArray listed = new(data.array(MODES) ?? new JsonArray(MovementModes.names(data)));
         listed.AddRange(plan.modes.Select(mode => names.IndexOf(mode) is >= 0 and int i && i < theirs.Count
                                              ? JsonValues.copy(theirs[i])
                                              : mode));
         data[MODES] = listed;
      }

      if (plan.behaviors.Count > 0)
      {
         Dictionary<string, JsonObject> definitions = ImportPlan.definitions(source);

         if (data.array(BEHAVIORS) is null)
         {
            data[BEHAVIORS] = new JsonArray([new JsonObject { ["name"] = "normal" }]);
         }

         data.array(BEHAVIORS)!.AddRange(plan.behaviors.Select(name =>
                                                               definitions.TryGetValue(name, out JsonObject? found)
                                                                  ? JsonValues.copy_object(found)
                                                                  : new JsonObject { ["name"] = name }));
      }

      foreach ((string key, List<string> names) in plan.names.Where(n => n.Value.Count > 0))
      {
         data[key] = new JsonArray((data.array(key) ?? []).Concat(names));
      }

      foreach (ImportedPart tileset in plan.tilesets.Where(t => !t.is_reused))
      {
         data.child_or_new("tilesets")[tileset.new_name] = $"tilesets/{tileset.new_name}.json";
      }

      foreach (ImportedPart map in plan.maps)
      {
         data.child_or_new("maps")[map.new_name] = $"maps/{map.new_name}.json";
      }

      add_groups(data, source, plan);

      if (data.child("start") is null && maps.Count > 0)
      {
         (string first, JsonObject map) = maps.First();
         Cell cell = free_cell(map);
         data["start"] = new JsonObject
         {
            ["map"] = first, ["x"] = (long)cell.x, ["y"] = (long)cell.y, ["facing"] = "down",
         };
      }
   }

   private static void add_groups(JsonObject data, World source, ImportPlan plan)
   {
      foreach (ImportedPart map in plan.maps)
      {
         if (MapGroups.group_of(source.file.data, map.name) is not { } path)
         {
            continue;
         }

         for (int depth = 1; depth <= path.Count; depth++)
         {
            if (!MapGroups.exists(data, path.Take(depth).ToList()))
            {
               MapGroups.add(data, path.Take(depth - 1).ToList(), path[depth - 1]);
            }
         }

         MapGroups.move_map(data, map.new_name, path);
      }
   }

   private static Cell free_cell(JsonObject map)
   {
      foreach (JsonObject chunk in MapCells.chunks(map))
      {
         Cell corner = MapCells.position(chunk);

         foreach ((int y, object? row) in (chunk.array("cells") ?? []).Index())
         {
            foreach ((int x, object? value) in (row as JsonArray ?? []).Index())
            {
               if (value is long cell && AttributeCell.get(cell, AttributeField.Collision) == 0)
               {
                  return new Cell(corner.x * CHUNK + x, corner.y * CHUNK + y);
               }
            }
         }
      }

      return new Cell(FALLBACK_START, FALLBACK_START);
   }

   /// <summary>Fits what stands on the maps: what names scripts, flags or maps this world lacks is left out.</summary>
   private static List<string> import_placed(World world, ImportPlan plan, OrderedDictionary<string, JsonObject> maps,
                                             Compiled<ScriptNames> names)
   {
      List<string> lines = EventEdits.import(maps, plan.maps, names);
      int objects = maps.Values.Sum(map => ObjectEdits.import(map, names.value));

      if (objects > 0)
      {
         lines.Add($"objects: {objects} left out " +
                   $"({names.error ?? "they name scripts, flags or variables this world lacks"})");
      }

      // The new maps have no files yet, so the world's names are those of the maps it had.
      HashSet<string> taken = world.map_names.Except(maps.Keys).SelectMany(name => world.map_head(name).override_sets)
                                   .ToHashSet();
      int sets = 0;

      foreach (JsonObject map in maps.Values)
      {
         (int left_out, List<string> renamed) = OverrideSets.import(map, names.value, taken);
         sets += left_out;
         lines.AddRange(renamed);
      }

      if (sets > 0)
      {
         lines.Add($"override sets: {sets} left out (" +
                   (names.error ?? "they persist through flags or variables this world's scripts manifest lacks") +
                      ")");
      }

      return lines;
   }
}
