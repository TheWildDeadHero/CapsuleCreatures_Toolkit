using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>What a bestiary is compiled with.</summary>
public sealed record BestiaryOptions
{
   /// <summary>The game's world, or null.</summary>
   public string? world { get; init; }

   /// <summary>The battle data the game names, or null for the world's.</summary>
   public string? battle { get; init; }

   /// <summary>The game's code page.</summary>
   public CodePage codepage { get; init; } = CodePage.DEFAULT;

   /// <summary>The entries the project says the dex has, or null.</summary>
   public object? dex_entries { get; init; }

   /// <summary>Manifests by full path that replace their file: the open documents.</summary>
   public IReadOnlyDictionary<string, JsonObject>? open { get; init; }
}

/// <summary>A bestiary with everything computed: what the engine loads, before it is written as C++.</summary>
public sealed record CompiledBestiary
{
   /// <summary>The entries.</summary>
   public required IReadOnlyList<BestiaryEntry> entries { get; init; }

   /// <summary>The dexes.</summary>
   public required IReadOnlyList<BestiaryDex> dexes { get; init; }

   /// <summary>The parameters.</summary>
   public required IReadOnlyList<BestiaryParameter> parameters { get; init; }

   /// <summary>The areas.</summary>
   public required IReadOnlyList<BestiaryArea> areas { get; init; }

   /// <summary>The functions.</summary>
   public required IReadOnlyList<BestiaryFunction> functions { get; init; }

   /// <summary>Per entry its species' number.</summary>
   public required IReadOnlyList<int> species { get; init; }

   /// <summary>Per parameter each entry's value: a number, a list's numbers, or a text's codes.</summary>
   public required IReadOnlyList<IReadOnlyList<object>> values { get; init; }

   /// <summary>The habitats, or null without the function.</summary>
   public BestiaryHabitat? habitat { get; init; }

   /// <summary>The reveal, or null.</summary>
   public BestiaryReveal? reveal { get; init; }

   /// <summary>The held items, or null.</summary>
   public BestiaryHeldItems? held_items { get; init; }

   /// <summary>The research, or null.</summary>
   public BestiaryResearch? research { get; init; }

   /// <summary>Where the areas and dexes lie in the worlds tree, or null without one.</summary>
   public BestiaryPlaces? places { get; init; }

   /// <summary>The species of the battle data, by number.</summary>
   public required IReadOnlyList<string> species_names { get; init; }

   /// <summary>What isn't wrong, but may not be meant.</summary>
   public required IReadOnlyList<string> warnings { get; init; }

   /// <summary>The bytes its values take in a save.</summary>
   public long save_bytes => parameters.Where(p => p.is_saved).Sum(p => (long)p.bytes) * entries.Count;

   /// <summary>An entry's position.</summary>
   /// <exception cref="DocumentError">There is no such entry.</exception>
   public int position(string key)
   {
      int found = entries.ToList().FindIndex(entry => entry.key == key);
      return found >= 0 ? found : throw new DocumentError($"no entry {JsonText.repr(key)}");
   }
}

/// <summary>Compiles a bestiary, and so checks it as the game's build does.</summary>
public sealed class BestiaryCompiler
{
   private readonly BestiaryOptions options;
   private readonly string where;
   private readonly JsonObject data;
   private readonly BestiaryWorld? world;
   private readonly List<BestiaryEntry> entries;
   private readonly List<BestiaryArea> areas;
   private readonly List<BestiaryDex> dexes;
   private readonly List<BestiaryFunction> functions;
   private readonly List<BestiaryParameter> parameters;
   private readonly BattleNames? battle;
   private readonly BestiaryValues reader;

   private BestiaryCompiler(string path, BestiaryOptions options)
   {
      this.options = options;
      where = Path.GetFileName(path);
      data = load(path, options.open);
      entries = BestiaryParts.entries(data.get("entries"), where);

      if (options.dex_entries is object stated && !stated.Equals((long)entries.Count))
      {
         throw new ManifestError(
            $"{where}: the project's dex has {Rules.text_of(stated)} entries but the bestiary has {entries.Count}; " +
            "leave \"dex\" out of project.json (the bestiary gives it) or make them agree");
      }

      world = options.world is string file ? new BestiaryWorld(PathText.real(file), options.open) : null;
      areas = BestiaryParts.areas(data.get("areas"), where, world?.map_names);
      dexes = BestiaryParts.dexes(data.get("dexes"), entries, where);
      functions = BestiaryParts.functions(data.get("functions"), where);
      parameters = BestiaryParameter.read(data.get("parameters"), where);
      List<string> both = functions.Select(f => f.name).Intersect(parameters.Select(p => p.name))
                                   .Order(PythonText.order).ToList();

      if (both.Count > 0)
      {
         throw new ManifestError($"{where}: {string.Join(", ", both)} is both a parameter and a function");
      }

      battle = (options.battle ?? world?.battle) is string battle_file
         ? told_as($"{where}: ", () => BattleNames.load(PathText.real(battle_file), new WorldFiles(options.open)))
         : null;
      reader = new BestiaryValues(battle, areas, options.codepage);
   }

   /// <summary>Compiles a bestiary.</summary>
   /// <param name="path">Its file.</param>
   /// <param name="options">What to compile it with.</param>
   /// <exception cref="ManifestError">Something breaks a rule.</exception>
   public static CompiledBestiary compile(string path, BestiaryOptions? options = null)
   {
      return new BestiaryCompiler(PathText.real(path), options ?? new BestiaryOptions()).run();
   }

   /// <summary>Reads a bestiary file: the schema and its keys are right.</summary>
   /// <param name="path">The file.</param>
   /// <param name="open">Open documents that replace files, or null.</param>
   internal static JsonObject load(string path, IReadOnlyDictionary<string, JsonObject>? open = null)
   {
      string where = Path.GetFileName(path);
      object? read = new WorldFiles(open).load(path, where);

      if (read is JsonObject given)
      {
         given.Remove("ext");

         foreach (JsonObject area in given.array("areas")?.objects() ?? [])
         {
            area.Remove("ext");
         }
      }

      JsonObject data = check_keys(read, "file", where);
      return data.text("schema") == SCHEMA ? data : throw new ManifestError($"{where}: schema must be '{SCHEMA}'");
   }

   private BestiaryFunction? function(string kind) => functions.Find(function => function.kind == kind);

   private CompiledBestiary run()
   {
      List<int> species = entries.Select(entry => entry.species is null
         ? NO_VALUE
         : reader.species_index(entry.species, $"{where}: entry {JsonText.repr(entry.key)} species")).ToList();
      JsonObject given = data.get("values", new JsonObject()) as JsonObject ??
                         throw new ManifestError($"{where}: values maps entry keys to their values");
      Dictionary<string, int> numbers = entries.Index().ToDictionary(e => e.Item.key, e => e.Index);

      if (given.Keys.FirstOrDefault(key => !numbers.ContainsKey(key)) is string unknown)
      {
         throw new ManifestError($"{where}: values: unknown entry {JsonText.repr(unknown)}");
      }

      List<object[]> values = parameters.Select(parameter => Enumerable.Repeat(
         reader.default_of(parameter, $"{where}: parameter {JsonText.repr(parameter.name)}"), entries.Count).ToArray())
         .ToList();
      HabitatOverride?[] changes = new HabitatOverride?[entries.Count];

      foreach ((string key, object? value) in given)
      {
         read_entry(key, value, numbers[key], values, changes);
      }

      BestiaryHabitat? habitat = read_habitat(changes);
      BestiaryReveal? reveal = function(REVEAL) is BestiaryFunction shows
         ? BestiaryReveal.read(shows, functions, parameters, where)
         : null;
      BestiaryHeldItems? held = read_held_items();
      BestiaryResearch? research = function(RESEARCH) is BestiaryFunction counts
         ? BestiaryResearch.read(counts, parameters, entries, battle?.moves, where)
         : null;
      BestiaryPlaces? places = world?.places(areas, dexes, habitat, where);
      return new CompiledBestiary
      {
         entries = entries, dexes = dexes, parameters = parameters, areas = areas, functions = functions,
         species = species, values = values, habitat = habitat, reveal = reveal, held_items = held,
         research = research, places = places, species_names = battle?.species ?? [],
         warnings = habitat?.unplaced.Select(
            map => $"{where}: warning: map {JsonText.repr(map)} has encounter tables but is in no area (its species " +
                   "are left out of the habitat)").ToList() ?? [],
      };
   }

   /// <summary>Reads what the file gives for an entry.</summary>
   private void read_entry(string key, object? given, int entry, List<object[]> values, HabitatOverride?[] changes)
   {
      string at = $"{where}: entry {JsonText.repr(key)}";

      foreach ((string name, object? value) in given as JsonObject ?? throw new ManifestError(
                  $"{at}: values is an object of parameter values"))
      {
         int index = parameters.FindIndex(parameter => parameter.name == name);

         if (name == function(HABITAT)?.name)
         {
            changes[entry] = reader.read_override(value, $"{at} {name}");
         }
         else if (name == function(HELD_ITEMS)?.name)
         {
            throw new ManifestError($"{at}: {JsonText.repr(name)} is the held_items function: its items come from " +
                                    $"the " +
                                    "battle manifest's species (unowned_items), an entry gives no value for it");
         }
         else if (index < 0)
         {
            throw unknown_value(name, at);
         }
         else if (parameters[index].is_saved)
         {
            throw new ManifestError($"{at}: {JsonText.repr(name)} is a save parameter: its values come from play " +
                                    $"(its " +
                                    "start is its \"default\")");
         }
         else
         {
            values[index][entry] = reader.read(parameters[index], value, $"{at} {name}");
         }
      }
   }

   private ManifestError unknown_value(string name, string at)
   {
      if (functions.Any(function => function.name == name))
      {
         return new ManifestError($"{at}: {JsonText.repr(name)} is a function that takes no per-entry value");
      }

      List<string> known = parameters.Select(parameter => parameter.name)
         .Concat(functions.Select(function => function.name).Order(PythonText.order)).ToList();
      return new ManifestError($"{at}: unknown parameter {JsonText.repr(name)} " +
                               $"({known.listed("the manifest declares none")})");
   }

   private BestiaryHabitat? read_habitat(HabitatOverride?[] changes)
   {
      if (function(HABITAT) is not BestiaryFunction habitat)
      {
         return null;
      }

      return world is null
         ? throw new ManifestError($"{where}: the {JsonText.repr(habitat.name)} function reads the world's encounter " +
                                   "tables, but the project names no world (\"maps\")")
         : BestiaryHabitat.compute(world.encounters(), areas, entries, changes, habitat.tiers, where);
   }

   private BestiaryHeldItems? read_held_items()
   {
      if (function(HELD_ITEMS) is not BestiaryFunction held)
      {
         return null;
      }

      return battle is null
         ? throw new ManifestError($"{where}: the {JsonText.repr(held.name)} function reads the battle manifest's " +
                                   "species, but the project names no battle manifest (\"battle\")")
         : told_as($"{where}: {JsonText.repr(held.name)}: ", () => BestiaryHeldItems.read(battle, entries, where));
   }
}
