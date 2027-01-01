using System.Security.Cryptography;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A map or tileset of the other world.</summary>
/// <param name="name">Its name there.</param>
/// <param name="new_name">Its name here.</param>
/// <param name="is_reused">Whether this world has the same one already.</param>
public sealed record ImportedPart(string name, string new_name, bool is_reused = false)
{
   /// <summary>" as NAME" when its name differs here.</summary>
   internal string renamed => new_name == name ? "" : $" as {new_name}";
}

/// <summary>What importing maps and tilesets from another world brings, before it is done.</summary>
public sealed class ImportPlan
{
   private const string BEHAVIORS = "behaviors";
   private const string OBJECT_KINDS = "object_kinds";
   private const string MAP_TAGS = "map_tags";
   private const int MAX_BEHAVIORS = 256;
   private const int FIRST_COPY = 2;

   private readonly World world;
   private readonly World source;
   private readonly List<string> remarks = [];
   private readonly List<ImportedPart> new_maps = [];
   private readonly List<ImportedPart> new_tilesets = [];
   private readonly List<string> new_behaviors = [];
   private readonly List<string> new_modes = [];

   private ImportPlan(World world, World source)
   {
      this.world = world;
      this.source = source;
   }

   /// <summary>The maps.</summary>
   public IReadOnlyList<ImportedPart> maps => new_maps;

   /// <summary>The tilesets, those the maps draw from included.</summary>
   public IReadOnlyList<ImportedPart> tilesets => new_tilesets;

   /// <summary>Behaviors this world gets.</summary>
   public IReadOnlyList<string> behaviors => new_behaviors;

   /// <summary>Movement modes this world gets.</summary>
   public IReadOnlyList<string> modes => new_modes;

   /// <summary>Object kinds and map tags this world gets, by the world file's key.</summary>
   public IReadOnlyDictionary<string, List<string>> names { get; } = new OrderedDictionary<string, List<string>>
   {
      [MAP_TAGS] = [], [OBJECT_KINDS] = [],
   };

   /// <summary>What to know about it: other names, and rules of the other world that stay behind.</summary>
   public IReadOnlyList<string> notes => remarks;

   /// <summary>Plans an import.</summary>
   /// <param name="world">The world it goes into.</param>
   /// <param name="source">The world it is from.</param>
   /// <param name="maps">The maps wanted.</param>
   /// <param name="tilesets">The tilesets wanted besides those of the maps.</param>
   /// <exception cref="DocumentError">It can't be done.</exception>
   public static ImportPlan of(World world, World source, IReadOnlyList<string> maps, IReadOnlyList<string> tilesets)
   {
      if (PathText.real(source.file.path) == PathText.real(world.file.path))
      {
         throw new DocumentError("that is the world already open");
      }

      if (maps.Except(source.map_names).Concat(tilesets.Except(source.tileset_names)).FirstOrDefault() is string unknown)
      {
         throw new DocumentError($"the source world has no map or tileset {JsonText.repr(unknown)}");
      }

      ImportPlan plan = new(world, source);
      plan.plan_tilesets(maps, tilesets);
      plan.plan_maps(maps);
      plan.plan_behaviors(maps);
      plan.plan_names(maps);
      return plan;
   }

   /// <summary>What it brings, in lines.</summary>
   public IEnumerable<string> lines()
   {
      return [
         .. tilesets.Select(t =>
                            $"tileset {t.name}: {(t.is_reused ? "already here, reused" : $"imported{t.renamed}")}"),
         .. maps.Select(m => $"map {m.name}: imported{m.renamed}"),
         .. listed("behaviors added: ", behaviors), .. listed("vehicle classes added: ", modes),
         .. names.SelectMany(n => listed($"{words(n.Key)} added: ", n.Value)),
         .. notes.Where(note => !note.Contains("reused") && !note.Contains("imported as")),
      ];
   }

   /// <summary>A line that lists names, or none without any.</summary>
   internal static IEnumerable<string> listed(string title, IReadOnlyList<string> names)
   {
      return names.Count > 0 ? [title + string.Join(", ", names)] : [];
   }

   /// <summary>A key of the world file as words.</summary>
   internal static string words(string key) => key.Replace('_', ' ');

   /// <summary>The definitions of a world's behaviors by name.</summary>
   internal static Dictionary<string, JsonObject> definitions(World world)
   {
      Dictionary<string, JsonObject> found = [];

      foreach (JsonObject behavior in world.file.data.array(BEHAVIORS)?.objects() ?? [])
      {
         found[behavior.text("name") ?? ""] = behavior;
      }

      return found;
   }

   private void plan_tilesets(IReadOnlyList<string> map_names, IReadOnlyList<string> wanted)
   {
      List<string> needed = wanted.Distinct().ToList();

      foreach (JsonObject map in map_names.Select(name => source.map(name).data))
      {
         IEnumerable<string> painted = map.array("metatiles")?.OfType<string>().Select(MapDictionary.tileset_of) ?? [];
         needed.AddRange(source.tilesets_of(map).Concat(painted.Where(source.tileset_names.Contains))
                               .Distinct().Where(name => !needed.Contains(name)).ToList());
      }

      HashSet<string> taken = world.tileset_names.ToHashSet();

      foreach (string name in needed)
      {
         bool is_known = world.tileset_names.Contains(name);

         if (is_known && are_alike(world.tileset(name), source.tileset(name)))
         {
            new_tilesets.Add(new ImportedPart(name, name, true));
            remarks.Add($"tileset {name}: the world already has the same one; reused");
            continue;
         }

         string new_name = free_name("tilesets", name, taken);
         new_tilesets.Add(new ImportedPart(name, new_name));

         if (is_known)
         {
            remarks.Add($"tileset {name}: the world has a different {JsonText.repr(name)}; imported as " +
                        JsonText.repr(new_name));
         }
      }
   }

   private void plan_maps(IReadOnlyList<string> map_names)
   {
      HashSet<string> taken = world.map_names.ToHashSet();

      foreach (string name in map_names)
      {
         string new_name = free_name("maps", name, taken);
         new_maps.Add(new ImportedPart(name, new_name));

         if (new_name != name)
         {
            remarks.Add($"map {name}: the world already has a map {JsonText.repr(name)}; imported as " +
                        JsonText.repr(new_name));
         }
      }
   }

   private void plan_behaviors(IReadOnlyList<string> map_names)
   {
      Dictionary<string, JsonObject> theirs = definitions(source);
      Dictionary<string, JsonObject> ours = definitions(world);
      List<string> have = MovementModes.names(world.file.data);

      foreach (string name in map_names.SelectMany(m =>
                                                   MapDictionary.behaviors(source.map(m).data, source.behavior_names))
                                       .Distinct())
      {
         JsonObject definition = theirs.GetValueOrDefault(name) ?? new JsonObject { ["name"] = name };

         if (ours.TryGetValue(name, out JsonObject? own))
         {
            if (!JsonValues.same(definition, own))
            {
               remarks.Add($"behavior {name}: kept this world's definition (the source's differs)");
            }

            continue;
         }

         new_behaviors.Add(name);
         new_modes.AddRange((definition.array("passable")?.OfType<string>() ?? [])
                            .Where(mode => !have.Contains(mode) && !new_modes.Contains(mode)).Distinct().ToList());
      }

      if (have.Count + new_modes.Count > WorldSettings.MAX_VEHICLE_CLASSES)
      {
         throw new DocumentError($"the world would need {have.Count + new_modes.Count} vehicle classes; at most " +
                                 $"{WorldSettings.MAX_VEHICLE_CLASSES}");
      }

      if (world.behavior_names.Count + new_behaviors.Count > MAX_BEHAVIORS)
      {
         throw new DocumentError($"the world would have more than {MAX_BEHAVIORS} behaviors");
      }
   }

   private void plan_names(IReadOnlyList<string> map_names)
   {
      Dictionary<string, List<string>> have = new()
      {
         [MAP_TAGS] = readable(() => WorldSettings.map_tags(world.file.data)) ?? [],
         [OBJECT_KINDS] = readable(() => WorldSettings.object_kinds(world.file.data)) ?? [],
      };

      foreach (JsonObject map in map_names.Select(name => source.map(name).data))
      {
         // Tags are a list, or {"replace": a list} instead of those of the map's kind.
         IEnumerable<(string key, string? name)> named =
            [.. (map.array("tags") ?? map.child("tags")?.array("replace") ?? []).Select(tag =>
                                                                                        (MAP_TAGS, tag as string)),
             .. (map.array("objects")?.objects() ?? []).Select(placed => (OBJECT_KINDS, placed.text("kind")))];

         foreach ((string key, string? name) in named)
         {
            if (name is not null && !have[key].Contains(name) && !names[key].Contains(name))
            {
               names[key].Add(name);
            }
         }
      }

      if (map_names.Count > 0 && levels(source) != levels(world))
      {
         remarks.Add("elevation levels differ between the worlds (meets, on arrive or priority); this world's are " +
                     "kept");
      }
   }

   /// <summary>What the levels do, for comparing; null when they don't compile.</summary>
   private static string? levels(World one)
   {
      return readable(() => WorldSettings.elevations(one.file.data)) is { } all
         ? string.Join('|', all.Select(level => $"{level.meets},{level.keeps},{level.priority}"))
         : null;
   }

   private static T? readable<T>(Func<T> read) where T : class
   {
      try
      {
         return read();
      }
      catch (ManifestError)
      {
         return null;
      }
   }

   private string free_name(string kind, string name, HashSet<string> taken)
   {
      string free = name;

      for (int number = FIRST_COPY; taken.Contains(free) ||
           File.Exists(world.full_path($"{kind}/{free}.json")); number++)
      {
         free = $"{name}_{number}";
      }

      taken.Add(free);
      return free;
   }

   /// <summary>Whether two tilesets are the same but for their names, their pictures included.</summary>
   private static bool are_alike(Document one, Document other) => JsonValues.same(essence(one), essence(other));

   private static JsonObject essence(Document tileset)
   {
      JsonObject data = JsonValues.copy_object(tileset.data);
      data.Remove("id");
      data.Remove("editor");

      foreach (JsonObject sheet in data.array("sheets")?.objects().Where(s => s.text("image") is not null) ?? [])
      {
         PixelImage? image = DocumentImages.read(tileset, sheet.text("image")!);
         sheet["image"] = image is null ? null
            : $"{image.w}x{image.h} {Convert.ToHexString(SHA256.HashData(image.rgba))}";
      }

      return data;
   }
}
