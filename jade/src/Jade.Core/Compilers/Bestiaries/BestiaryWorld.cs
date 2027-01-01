using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>Where an area lies in the worlds tree; a level is null when the area spans several of its kind.</summary>
/// <param name="subregion">The subregion's number.</param>
/// <param name="region">The region's number.</param>
/// <param name="world">The world's number.</param>
/// <param name="label">What the nearest level that holds it is called.</param>
public sealed record AreaPlace(int? subregion, int? region, int world, string label)
{
   /// <summary>Whether the area lies in a level.</summary>
   public bool is_in(TreeLevel level)
   {
      return level.index == level.kind switch
      {
         "subregion" => subregion,
         "region" => region,
         _ => world,
      };
   }
}

/// <summary>Where the areas and dexes of a bestiary lie in the worlds tree.</summary>
/// <param name="areas">Per area its place, or null without maps.</param>
/// <param name="dexes">Per dex the kind and number of its level, or null.</param>
/// <param name="levels">The tree's levels, the worlds first, then the regions, then the subregions.</param>
public sealed record BestiaryPlaces(IReadOnlyList<AreaPlace?> areas,
                                    IReadOnlyList<(string kind, int index)?> dexes,
                                    IReadOnlyList<TreeLevel> levels);

/// <summary>What a bestiary takes from the game's world.</summary>
internal sealed class BestiaryWorld
{
   private readonly string path;
   private readonly JsonObject world;
   private readonly IReadOnlyDictionary<string, JsonObject>? open;
   private readonly OrderedDictionary<string, string> maps = [];

   /// <summary>Reads the world's file.</summary>
   /// <param name="path">The file.</param>
   /// <param name="open">The open documents, or null.</param>
   public BestiaryWorld(string path, IReadOnlyDictionary<string, JsonObject>? open)
   {
      this.path = path;
      this.open = open;
      world = told_as(told, () =>
      {
         object? read = new WorldFiles(open).load(path, "world");
         (read as JsonObject)?.Remove("ext");
         return Rules.keys(read, WorldCompiler.world_keys, "world");
      });

      foreach ((string name, object? file) in world.child("maps") ?? [])
      {
         maps[name] = WorldFiles.resolve(folder, file as string ?? "");
      }
   }

   /// <summary>The world's maps.</summary>
   public IReadOnlyList<string> map_names => maps.Keys.ToList();

   /// <summary>The battle data the world names, or null.</summary>
   public string? battle => world.get("battle") is string file ? WorldFiles.resolve(folder, file) : null;

   private string folder => Path.GetDirectoryName(path)!;

   private string told => $"world {Path.GetFileName(path)}: ";

   /// <summary>The world's encounters, with what the worlds tree gives the maps.</summary>
   public CompiledEncounters encounters()
   {
      return told_as(told, () =>
      {
         WorldFiles as_read = new(open);
         WorldFiles files = new(open);

         if (WorldTree.load(world, map_names) is WorldTree tree)
         {
            foreach ((string name, string file) in maps)
            {
               if (as_read.load(file, $"map {JsonText.repr(name)}") is JsonObject map)
               {
                  files.replace(file, tree.resolved_map(name, map, file, path));
               }
            }
         }

         return EncounterCompiler.compile(world, folder, WorldSettings.vehicle_names(world).OfType<string>().ToList(),
                                          maps, files);
      });
   }

   /// <summary>
   /// Finds the areas and dexes in the worlds tree, and lists the entries of dexes that take those living in their
   /// scope; null when the world has no tree.
   /// </summary>
   /// <param name="areas">The areas.</param>
   /// <param name="dexes">The dexes; the ones listed here are replaced.</param>
   /// <param name="habitat">The habitats, or null.</param>
   /// <param name="where">The file.</param>
   public BestiaryPlaces? places(IReadOnlyList<BestiaryArea> areas, List<BestiaryDex> dexes, BestiaryHabitat? habitat,
                                 string where)
   {
      if (told_as(told, () => WorldTree.load(world, map_names)) is not WorldTree tree)
      {
         return dexes.Find(dex => dex.scope is not null) is BestiaryDex scoped
            ? throw new ManifestError(
               $"{where}: dex {JsonText.repr(scoped.name)} has a scope, but the world has no worlds tree")
            : null;
      }

      List<AreaPlace?> placed = areas.Select(
         area => place_of(tree.place(area.maps, $"{where}: area {JsonText.repr(area.name)}"))).ToList();
      List<(string kind, int index)?> levels = [];

      foreach ((int i, BestiaryDex dex) in dexes.ToList().Index())
      {
         if (dex.scope is not (string kind, string name))
         {
            levels.Add(null);
            continue;
         }

         string at = $"{where}: dex {JsonText.repr(dex.name)}";
         TreeLevel level = tree.level(kind, name) ?? throw new ManifestError(
            $"{at} scope: no {kind} {JsonText.repr(name)} in the world's worlds tree");
         levels.Add((kind, level.index));

         if (dex.is_from_habitat)
         {
            dexes[i] = dex with { entries = living_in(level, placed, habitat, at) };
         }
      }

      return new BestiaryPlaces(placed, levels, [.. tree.worlds, .. tree.regions, .. tree.subregions]);
   }

   private static List<int> living_in(TreeLevel level, List<AreaPlace?> places, BestiaryHabitat? habitat,
                                      string where)
   {
      if (habitat is null)
      {
         throw new ManifestError($"{where}: entries \"{HABITAT}\" needs the habitat function");
      }

      List<int> found = habitat.entries.Index()
         .Where(entry => entry.Item.places.Any(place => places[place.area] is AreaPlace there &&
                                                        level.index == level.kind switch
                                                        {
                                                           "subregion" => there.subregion,
                                                           "region" => there.region,
                                                           _ => there.world,
                                                        }))
         .Select(entry => entry.Index + 1).ToList();
      return found.Count > 0 ? found : throw new ManifestError(
         $"{where}: no entry's habitat lists an area under {level.label}");
   }

   private static AreaPlace? place_of(TreeLevel? level)
   {
      if (level is null)
      {
         return null;
      }

      Dictionary<string, int> numbers = level.chain().ToDictionary(l => l.kind, l => l.index);
      return new AreaPlace(numbers.TryGetValue("subregion", out int subregion) ? subregion : null,
                           numbers.TryGetValue("region", out int region) ? region : null, numbers["world"],
                           level.label);
   }
}
