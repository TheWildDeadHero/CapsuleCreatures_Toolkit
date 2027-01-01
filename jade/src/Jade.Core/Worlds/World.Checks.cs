using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Worlds;

/// <content>Checks of the whole world with its unsaved changes, as the game's build makes them.</content>
public sealed partial class World
{
   private (string key, string? error)? event_check;
   private readonly Dictionary<string, (string key, string? error)> encounter_checks = [];

   /// <summary>
   /// Everything a compile of the whole world reads, with copies of the unsaved changes, so it can run on another
   /// thread.
   /// </summary>
   /// <param name="options">How to compile; its open documents are filled in.</param>
   public Func<Compiled<CompiledWorld>> compile_later(WorldOptions? options = null)
   {
      string path = file.path;
      Dictionary<string, IReadOnlyDictionary<string, PixelImage>> images = open_documents
         .Where(d => d.pending.Count > 0)
         .ToDictionary(d => d.path, d => (IReadOnlyDictionary<string, PixelImage>)d.pending.ToDictionary());
      WorldOptions given = (options ?? new WorldOptions()) with
      {
         open = open_documents.Where(d => d.dirty).ToDictionary(d => d.path, d => JsonValues.copy_object(d.data)),
         tileset = (name, file_path, data) => TilesetCompiler.compile(name, file_path, data,
                                                                      images.GetValueOrDefault(file_path)),
      };
      return () => attempt(() => WorldCompiler.compile(path, given));
   }

   /// <summary>Compiles the whole world now; null, or what is wrong with it.</summary>
   public string? validate(string? scripts = null)
   {
      return compile_later(new WorldOptions { scripts = scripts })().error;
   }

   /// <summary>Checks every map's events and objects; null, or what is wrong.</summary>
   /// <param name="scripts">The scripts manifest the game names, or null.</param>
   public string? check_events(string? scripts = null)
   {
      string key = $"{state()}|{scripts}|{string.Join(',', script_times(scripts))}";

      if (event_check is { } done && done.key == key)
      {
         return done.error;
      }

      string? error = attempt(() =>
      {
         WorldFiles files = new(open_data());
         JsonObject world = (JsonObject)Manifests.strip(file.data)!;
         OrderedDictionary<string, JsonObject> maps = [];

         foreach (string name in map_names)
         {
            maps[name] = read_map(files, name);
         }

         string? path = WorldCompiler.scripts_manifest(world, file.folder, scripts);
         ScriptNames names = path is null ? ScriptNames.none : read_names(path).required;
         Dictionary<string, MapGround> grounds = maps.ToDictionary(m => m.Key, m => MapGround.of(m.Value));
         EventCompiler.compile(maps, names, grounds);
         EventCompiler.step_hooks(world.get("step_hooks"));
         EventCompiler.check_ids(map_names, ObjectCompiler.compile(
            maps, names, grounds, WorldSettings.object_kinds(world),
            WorldSettings.vehicle_names(world).OfType<string>().ToList()));
         return "";
      }).error;
      event_check = (key, error);
      return error;
   }

   /// <summary>Checks the encounters; null, or what is wrong.</summary>
   /// <param name="only_map">The map whose tables are checked, or null for every map's.</param>
   public string? check_encounters(string? only_map = null)
   {
      string key = state();
      string checked_maps = only_map ?? "";

      if (encounter_checks.TryGetValue(checked_maps, out (string key, string? error) done) && done.key == key)
      {
         return done.error;
      }

      string? error = attempt(() =>
      {
         JsonObject world = (JsonObject)Manifests.strip(file.data)!;
         return EncounterCompiler.compile(world, file.folder,
                                          WorldSettings.vehicle_names(world).OfType<string>().ToList(),
                                          map_names.ToDictionary(name => name, name => path_of("maps", name)),
                                          new WorldFiles(open_data()), only_map is null ? null : [only_map]);
      }).error;
      encounter_checks[checked_maps] = (key, error);
      return error;
   }

   /// <summary>Checks the locations; null, or what is wrong.</summary>
   public string? check_locations()
   {
      return attempt(() => LocationCompiler.compile(
         file.data, file.folder, map_names.ToDictionary(name => name, place_of), Text.CodePage.DEFAULT, null)).error;
   }

   /// <summary>What the check of the locations needs of a map: the location it names.</summary>
   private JsonObject place_of(string name)
   {
      return map_head(name).location is string location ? new JsonObject { ["location"] = location } : [];
   }

   /// <summary>The data of every open document by its file.</summary>
   internal Dictionary<string, JsonObject> open_data()
   {
      IEnumerable<Document> shared = workspace?.documents ?? [];
      return shared.Concat(open_documents).DistinctBy(d => d.path).ToDictionary(d => d.path, d => d.data);
   }

   /// <summary>Changes with every edit of an open document and with every change of a file the world names.</summary>
   internal string state()
   {
      IEnumerable<string> open = (workspace?.documents ?? []).Concat(open_documents).DistinctBy(d => d.path)
                                                             .Select(d => $"{d.path}:{d.revision}");
      IEnumerable<string> closed = map_names.Select(name => path_of("maps", name))
         .Concat(map_names.Select(name => map_head(name).encounters is string file
                                     ? Path.Combine(Path.GetDirectoryName(path_of("maps", name))!, file)
                                     : null))
         .Append(file.data.text("battle") is string battle ? resolve(battle) : null)
         .Append(file.data.text("encounter_tables") is string tables ? resolve(tables) : null)
         .OfType<string>().Select(path => $"{File.GetLastWriteTimeUtc(path).Ticks}");
      return string.Join('|', open.Concat(closed));
   }

   /// <summary>The times of the script files, so a change outside the editor is seen.</summary>
   private List<long> script_times(string? scripts)
   {
      string? path = scripts ?? (file.data.text("scripts") is { Length: > 0 } relative ? resolve(relative) : null);
      string? folder = Path.GetDirectoryName(path);
      return folder is not null && Directory.Exists(folder)
         ? Directory.EnumerateFiles(folder, "*", SearchOption.AllDirectories).Order(StringComparer.Ordinal)
                    .Select(name => File.GetLastWriteTimeUtc(name).Ticks).ToList()
         : [];
   }

   private JsonObject read_map(WorldFiles files, string name)
   {
      string where = $"map {JsonText.repr(name)}";
      return files.load(path_of("maps", name), where) as JsonObject ??
             throw new ManifestError($"{where}: expected an object");
   }
}
