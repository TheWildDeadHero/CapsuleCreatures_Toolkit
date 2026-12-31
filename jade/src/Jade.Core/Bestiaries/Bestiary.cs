using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Projects;
using Jade.Core.Worlds;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Bestiaries;

/// <summary>A game's bestiary, open for editing with its world.</summary>
/// <param name="project">The project manifest that names it.</param>
/// <param name="document">Its document.</param>
/// <param name="world">The game's world, or null.</param>
public sealed partial class Bestiary(Document project, Document document, World? world)
{
   private (string key, Compiled<CompiledBestiary> result)? compiled;

   /// <summary>The project manifest.</summary>
   public Document project { get; } = project;

   /// <summary>The bestiary's document.</summary>
   public Document document { get; } = document;

   /// <summary>The game's world, or null.</summary>
   public World? world { get; } = world;

   /// <summary>What the file holds.</summary>
   public JsonObject data => document.data;

   /// <summary>Its file name.</summary>
   public string file_name => Path.GetFileName(document.path);

   /// <summary>Opens a game's bestiary.</summary>
   /// <param name="path">The project manifest, or a file of its game.</param>
   /// <param name="world">The game's open world, or null to open it.</param>
   /// <exception cref="DocumentError">The game has none, or it can't be read.</exception>
   public static Bestiary open(string path, World? world = null)
   {
      (Document project, world) = open_game(path, world);
      string project_name = Path.GetFileName(project.path);
      string file = BestiaryFile.path_of(project) ?? throw new DocumentError(
         $"{project_name} names no bestiary (`capsule-studio bestiary PROJECT new` makes one)");
      return File.Exists(file) || world?.is_taken(file) == true
         ? new Bestiary(project, open_document(world, file, SCHEMA), world)
         : throw new DocumentError($"{project_name}: the bestiary {Path.GetFileName(file)} does not exist");
   }

   /// <summary>The bestiary of the game a world is in, or null when it has none.</summary>
   /// <exception cref="DocumentError">It can't be read.</exception>
   public static Bestiary? for_world(World world)
   {
      return NearbyFiles.project_of(world.file.path)?.manifest is string found &&
             BestiaryFile.path_of(open_document(world, found, ProjectManifest.SCHEMA)) is not null
         ? open(found, world)
         : null;
   }

   /// <summary>Opens a game's project manifest and world.</summary>
   internal static (Document project, World? world) open_game(string path, World? world)
   {
      string found = GameProject.find(path) ??
                     throw new DocumentError($"{path}: no reference/project.json in it or above it");

      if (world is null)
      {
         if (ProjectManifest.files_of(ProjectManifest.open(found)).GetValueOrDefault("maps") is not string maps)
         {
            return (ProjectManifest.open(found), null);
         }

         world = World.open(maps);
      }

      return (open_document(world, found, ProjectManifest.SCHEMA), world);
   }

   private static Document open_document(World? world, string path, string schema)
   {
      try
      {
         return world?.linked(path, schema, () => []) ?? Document.open(path, schema);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new DocumentError($"cannot read {path}: {e.Message}");
      }
   }

   // -- what it holds ----------------------------------------------------------------------------------------------

   /// <summary>The battle data its species come from: the project's, else the world's; null without any.</summary>
   public string? battle_path => ProjectManifest.files_of(project).GetValueOrDefault("battle") ??
      (world?.file.data.text("battle") is string file ? PathText.real(world.full_path(file)) : null);

   /// <summary>The world's maps.</summary>
   public IReadOnlyList<string> map_names => world?.map_names ?? [];

   /// <summary>The entries.</summary>
   public List<JsonObject> entries => objects("entries");

   /// <summary>The entries' keys.</summary>
   public List<string> entry_keys => names(entries, "key");

   /// <summary>The dexes.</summary>
   public List<JsonObject> dexes => objects("dexes");

   /// <summary>The parameters.</summary>
   public List<JsonObject> parameters => objects("parameters");

   /// <summary>The areas.</summary>
   public List<JsonObject> areas => objects("areas");

   /// <summary>The areas' names.</summary>
   public List<string> area_names => names(areas);

   /// <summary>The functions.</summary>
   public List<JsonObject> functions => objects("functions");

   /// <summary>The save parameters that hold a number.</summary>
   public List<string> counters =>
      names(parameters.Where(p => p.text("storage") == SAVE && p.text("kind") == NUMBER));

   /// <summary>What a reveal rule can show: parameters and functions.</summary>
   public List<string> subjects => [.. names(parameters), .. names(functions.Where(f => f.text("kind") != REVEAL))];

   /// <summary>An entry by its key.</summary>
   public JsonObject entry(string key) => one(entries, "key", key, "entry", "entries");

   /// <summary>A dex by its name.</summary>
   public JsonObject dex(string name) => one(dexes, "name", name, "dex", "dexes");

   /// <summary>The keys of a dex's entries, in its order.</summary>
   public List<string> dex_entries(string name)
   {
      return dex(name).get("entries", ALL) is JsonArray keys ? keys.OfType<string>().ToList() : entry_keys;
   }

   /// <summary>Whether a dex numbers every entry.</summary>
   public bool has_all_entries(string dex_name) => ALL.Equals(dex(dex_name).get("entries", ALL));

   /// <summary>A parameter by its name.</summary>
   public JsonObject parameter(string name) => one(parameters, "name", name, "parameter", "parameters");

   /// <summary>An area by its name.</summary>
   public JsonObject area(string name) => one(areas, "name", name, "area", "areas");

   /// <summary>The function of a kind, or null.</summary>
   public JsonObject? function(string kind) => functions.Find(f => f.text("kind") == kind);

   /// <summary>The habitat's tiers.</summary>
   public List<JsonObject> tiers => function(HABITAT)?.array("tiers")?.objects().ToList() ?? [];

   /// <summary>The reveal's rules.</summary>
   public List<JsonObject> reveal_rules => function(REVEAL)?.array("rules")?.objects().ToList() ?? [];

   /// <summary>The research's tasks.</summary>
   public List<JsonObject> research_tasks => function(RESEARCH)?.array("tasks")?.objects().ToList() ?? [];

   /// <summary>The points of the research's levels.</summary>
   public JsonArray research_levels => function(RESEARCH)?.array("levels") ?? [];

   /// <summary>A research task by its name.</summary>
   public JsonObject task(string name) => one(research_tasks, "name", name, "research task", "tasks");

   /// <summary>An entry's own value of a parameter or function, or null.</summary>
   public object? value(string key, string parameter) => data.child("values")?.child(key)?.get(parameter);

   /// <summary>Maps with encounter tables that are in no area.</summary>
   public List<string> unplaced_maps()
   {
      HashSet<string> placed = areas.SelectMany(maps_of).ToHashSet();
      return map_names.Where(map => world!.map_head(map).encounters is not null && !placed.Contains(map)).ToList();
   }

   /// <summary>The areas each map is in.</summary>
   public ILookup<string, string> areas_of_maps()
   {
      return areas.SelectMany(area => maps_of(area).Select(map => (map, name: area.text("name") ?? "")))
                  .ToLookup(pair => pair.map, pair => pair.name);
   }

   /// <summary>The maps of an area.</summary>
   public static IEnumerable<string> maps_of(JsonObject area) => area.array("maps")?.OfType<string>() ?? [];

   /// <summary>The species of the battle data.</summary>
   /// <exception cref="DocumentError">It can't be read.</exception>
   public IReadOnlyList<string> species_names() => battle_names()?.species ?? [];

   /// <summary>The moves of the battle data; none when it can't be read.</summary>
   public IReadOnlyList<string> move_names()
   {
      try
      {
         return battle_names()?.moves ?? [];
      }
      catch (DocumentError)
      {
         return [];
      }
   }

   private BattleNames? battle_names()
   {
      return battle_path is string path
         ? Edits.refuse(() => BattleNames.load(path, new WorldFiles(open_data())))
         : null;
   }

   /// <summary>The names some parts have.</summary>
   internal static List<string> names(IEnumerable<JsonObject> parts, string key = "name")
   {
      return parts.Select(part => part.text(key)).OfType<string>().ToList();
   }

   private List<JsonObject> objects(string key) => data.array(key)?.objects().ToList() ?? [];

   private static JsonObject one(List<JsonObject> parts, string key, string name, string what, string all)
   {
      return parts.Find(part => part.text(key) == name) ?? throw new DocumentError(
         $"no {what} {JsonText.repr(name)} ({all}: {names(parts, key).listed("none")})");
   }

   // -- compiling --------------------------------------------------------------------------------------------------

   /// <summary>The compiled bestiary, or why it doesn't compile. Kept until something it reads changes.</summary>
   public Compiled<CompiledBestiary> compile()
   {
      string key = string.Join('|', world?.state(), document.revision, project.revision,
                               battle_time());

      if (compiled is not { } hit || hit.key != key)
      {
         compiled = hit = (key, compile_now());
      }

      return hit.result;
   }

   /// <summary>
   /// Changes the bestiary as one undo step. A bestiary that compiled before and doesn't after refuses the change.
   /// </summary>
   /// <param name="label">What the step is called.</param>
   /// <param name="change">The change, of the data given.</param>
   public void change(string label, Action<JsonObject> change)
   {
      bool was_good = compile().error is null;
      document.edit(label, () =>
      {
         change(data);

         if (was_good && compile_now().error is string error)
         {
            throw new DocumentError(error);
         }
      });
   }

   /// <summary>What is wrong, and what may be, for the list below the tabs.</summary>
   public List<MapNotice> notices()
   {
      Compiled<CompiledBestiary> result = compile();
      return result.error is string error
         ? [new MapNotice(true, error)]
         : result.value!.warnings.Select(text => new MapNotice(false, text.Replace(": warning: ", ": "))).ToList();
   }

   private Compiled<CompiledBestiary> compile_now()
   {
      try
      {
         return new Compiled<CompiledBestiary>(BestiaryCompiler.compile(document.path, new BestiaryOptions
         {
            world = world?.file.path, battle = battle_path, codepage = GameTexts.page(project),
            dex_entries = project.data.child("dex")?.get("entries"), open = open_data(),
         }), null);
      }
      catch (Exception e) when (e is ManifestError or DocumentError)
      {
         return new Compiled<CompiledBestiary>(null, e.Message);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         return new Compiled<CompiledBestiary>(null, $"{file_name}: {e.Message}");
      }
   }

   private Dictionary<string, JsonObject> open_data()
   {
      Dictionary<string, JsonObject> open = world?.open_data() ?? [];
      open[document.path] = data;
      return open;
   }

   private long battle_time()
   {
      try
      {
         return battle_path is string path ? File.GetLastWriteTimeUtc(path).Ticks : 0;
      }
      catch (DocumentError)
      {
         return 0;
      }
   }
}
