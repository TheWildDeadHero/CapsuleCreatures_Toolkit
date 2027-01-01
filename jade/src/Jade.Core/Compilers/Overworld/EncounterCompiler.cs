using System.Collections.Frozen;
using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>A way encounters start.</summary>
/// <param name="name">Its name.</param>
/// <param name="trigger">0 on a step, 1 by a script.</param>
/// <param name="vehicles">A bit per vehicle class it works in.</param>
public sealed record EncounterMethod(string name, int trigger, int vehicles);

/// <summary>A creature of an encounter table.</summary>
/// <param name="species">Its number.</param>
/// <param name="lowest">Its lowest level.</param>
/// <param name="highest">Its highest level.</param>
/// <param name="weight">Its share of the table.</param>
/// <param name="requires">Conditions it needs, as bits.</param>
/// <param name="excludes">Conditions it is not there under.</param>
/// <param name="modifiers">Conditions that change its weight, with the factor times 256.</param>
public sealed record EncounterEntry(int species, int lowest, int highest, int weight, uint requires, uint excludes,
                                    IReadOnlyList<(int condition, int factor)> modifiers)
{
   /// <summary>Whether two entries are the same.</summary>
   public bool same(EncounterEntry other)
   {
      return this with { modifiers = other.modifiers } == other && modifiers.SequenceEqual(other.modifiers);
   }
}

/// <summary>An encounter table.</summary>
/// <param name="above">The odds' upper number.</param>
/// <param name="below">The odds' lower number.</param>
/// <param name="entries">Its creatures.</param>
public sealed record EncounterTable(int above, int below, IReadOnlyList<EncounterEntry> entries)
{
   /// <summary>Whether two tables are the same.</summary>
   public bool same(EncounterTable other)
   {
      return (above, below, entries.Count) == (other.above, other.below, other.entries.Count) &&
             entries.Zip(other.entries).All(pair => pair.First.same(pair.Second));
   }
}

/// <summary>The encounters of a world.</summary>
/// <param name="methods">Its methods.</param>
/// <param name="conditions">Its conditions.</param>
/// <param name="tables">Its tables, each once.</param>
/// <param name="refs">Per map its tables: slot, method and table.</param>
/// <param name="species">The species by number.</param>
/// <param name="shared">The shared tables' names.</param>
public sealed record CompiledEncounters(IReadOnlyList<EncounterMethod> methods, IReadOnlyList<string> conditions,
                                        IReadOnlyList<EncounterTable> tables,
                                        IReadOnlyDictionary<string, IReadOnlyList<(int slot, int method, int table)>>
                                           refs, IReadOnlyList<string> species, IReadOnlyList<string> shared);

/// <summary>Compiles a world's wild encounters: methods, conditions, shared tables and the maps' own.</summary>
public sealed class EncounterCompiler
{
   /// <summary>Schema of an encounter tables file.</summary>
   public const string SCHEMA = "capsule.encounters/1";

   /// <summary>Table slots of a map.</summary>
   public const int MAX_SLOTS = 16;

   /// <summary>Methods of a world.</summary>
   public const int MAX_METHODS = 16;

   /// <summary>Conditions of a world.</summary>
   public const int MAX_CONDITIONS = 32;

   /// <summary>Creatures of a table.</summary>
   public const int MAX_ENTRIES = 64;

   /// <summary>Weight modifiers of a creature.</summary>
   public const int MAX_MODIFIERS = 8;

   /// <summary>Highest weight.</summary>
   public const int MAX_WEIGHT = 65535;

   /// <summary>What starts a method.</summary>
   public static readonly IReadOnlyList<string> TRIGGERS = ["step", "script"];

   private const int MAX_RATE = 65535;
   private const int MAX_FACTOR = 0x7FFF;
   private const int FACTOR_ONE = 256;
   private const int FACTOR_SHIFT = 8;
   private const long WEIGHT_LIMIT = 1L << 32;
   private const int MAX_TABLES = 0xFFFE;
   private const int MAX_TOTAL_ENTRIES = 0xFFFF;

   private static readonly FrozenSet<string> method_keys = ["name", "trigger", "vehicles"];
   private static readonly FrozenSet<string> file_keys = ["schema", "id", "tables"];
   private static readonly FrozenSet<string> map_table_keys = ["slot", "method", "rate", "entries", "table"];
   private static readonly FrozenSet<string> shared_table_keys = ["name", "rate", "entries"];
   private static readonly FrozenSet<string> entry_keys =
      ["species", "levels", "weight", "requires", "excludes", "modifiers"];
   private static readonly FrozenSet<string> modifier_keys = ["when", "multiply"];

   private readonly JsonObject world;
   private readonly string folder;
   private readonly WorldFiles files;
   private readonly List<EncounterMethod> methods;
   private readonly List<string> conditions;
   private readonly OrderedDictionary<string, EncounterTable> shared = [];
   private readonly List<EncounterTable> tables = [];
   private BattleNames? battle;

   private EncounterCompiler(JsonObject world, string folder, IReadOnlyList<string> classes, WorldFiles files)
   {
      this.world = world;
      this.folder = folder;
      this.files = files;
      methods = compile_methods(world.get("encounter_methods"), classes);
      conditions = compile_conditions(world.get("encounter_conditions"));
   }

   /// <summary>Compiles the encounters.</summary>
   /// <param name="world">The world.</param>
   /// <param name="folder">Its folder.</param>
   /// <param name="classes">Its vehicle classes.</param>
   /// <param name="map_paths">The maps' files.</param>
   /// <param name="files">Where manifests are read.</param>
   /// <param name="only_maps">The maps to compile, or null for all.</param>
   public static CompiledEncounters compile(JsonObject world, string folder, IReadOnlyList<string> classes,
                                            IReadOnlyDictionary<string, string> map_paths, WorldFiles files,
                                            IReadOnlyCollection<string>? only_maps = null)
   {
      return new EncounterCompiler(world, folder, classes, files).run(map_paths, only_maps);
   }

   /// <summary>The names of the world's conditions as other parts of it look them up.</summary>
   public static List<string> condition_names(JsonObject world)
   {
      return world.array("encounter_conditions")?.Select(c => c as string ?? (c as JsonObject)?.text("name") ?? "")
                  .ToList() ?? [];
   }

   private CompiledEncounters run(IReadOnlyDictionary<string, string> map_paths,
                                  IReadOnlyCollection<string>? only_maps)
   {
      if (world.get("battle") is object named)
      {
         if (named is not string)
         {
            throw new ManifestError("world battle: expected a file name");
         }

         BattleNames names = need_battle("world");
         names.check_world("encounter_methods", world.get("encounter_methods") is null
                                                   ? null
                                                   : methods.Select(m => m.name).ToList());
         names.check_world("map_kinds", world.array("map_kinds")?.OfType<string>().ToList());
      }

      if (world.get("encounter_tables") is object relative)
      {
         read_shared(relative as string ??
                     throw new ManifestError("world encounter_tables: expected a file name"));
      }

      OrderedDictionary<string, IReadOnlyList<(int, int, int)>> refs = [];

      foreach ((string name, string path) in map_paths.Where(m => only_maps?.Contains(m.Key) != false))
      {
         refs[name] = read_map(name, path);
      }

      if (tables.Count > MAX_TABLES)
      {
         throw new ManifestError($"world: {tables.Count} distinct encounter tables; at most {MAX_TABLES}");
      }

      int entries = tables.Sum(t => t.entries.Count);
      return entries <= MAX_TOTAL_ENTRIES
         ? new CompiledEncounters(methods, conditions, tables, refs, battle?.species ?? [], shared.Keys.ToList())
         : throw new ManifestError($"world: {entries} encounter entries; at most 65535");
   }

   private BattleNames need_battle(string where)
   {
      return battle ??= world.text("battle") is string relative
         ? BattleNames.load(WorldFiles.resolve(folder, relative), files)
         : throw new ManifestError($"{where}: encounters name species, so the world needs \"battle\" (its " +
                                   "capsule.battle/1 manifest)");
   }

   // -- methods and conditions ------------------------------------------------------------------------------------

   private static List<EncounterMethod> compile_methods(object? raw, IReadOnlyList<string> classes)
   {
      raw ??= new JsonArray([new JsonObject { ["name"] = "step", ["trigger"] = "step" }]);

      if (raw is not JsonArray { Count: >= 1 and <= MAX_METHODS } listed)
      {
         throw new ManifestError($"world encounter_methods: 1-{MAX_METHODS} methods");
      }

      List<EncounterMethod> found = [];

      for (int i = 0; i < listed.Count; i++)
      {
         string where = $"world encounter_methods {i}";
         JsonObject method = Rules.keys(listed[i], method_keys, where);

         if (method.text("name") is not string name || name.Trim().Length == 0 || found.Any(m => m.name == name))
         {
            throw new ManifestError($"{where}: needs a unique name");
         }

         where = $"{where} ({name})";
         int trigger = TRIGGERS.position(method.get("trigger", TRIGGERS[0]));

         if (trigger < 0)
         {
            throw new ManifestError($"{where}: trigger must be one of {string.Join(", ", TRIGGERS)}");
         }

         if (method.get("vehicles", new JsonArray(classes)) is not JsonArray vehicles ||
             vehicles.Any(v => !classes.holds(v)))
         {
            throw new ManifestError($"{where}: vehicles lists vehicle classes ({string.Join(", ", classes)})");
         }

         if (trigger > 0 && method.ContainsKey("vehicles"))
         {
            throw new ManifestError($"{where}: vehicles apply to step methods only");
         }

         found.Add(new EncounterMethod(name, trigger, trigger > 0 ? 0 : vehicles.Sum(v => 1 << classes.position(v))));
      }

      return found;
   }

   private static List<string> compile_conditions(object? raw)
   {
      if ((raw ?? new JsonArray()) is not JsonArray { Count: <= MAX_CONDITIONS } listed)
      {
         throw new ManifestError($"world encounter_conditions: up to {MAX_CONDITIONS} names");
      }

      int nameless = listed.FindIndex(n => n is not string text || text.Trim().Length == 0);

      if (nameless >= 0)
      {
         throw new ManifestError($"world encounter_conditions {nameless}: needs a name");
      }

      return listed.Distinct().Count() == listed.Count ? listed.OfType<string>().ToList() : throw new ManifestError(
         "world encounter_conditions: names must be unique");
   }

   // -- tables ----------------------------------------------------------------------------------------------------

   private JsonArray read_file(string path, string where)
   {
      JsonObject file = Rules.keys(files.load(path, where), file_keys, where);

      if (file.text("schema") != SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be '{SCHEMA}'");
      }

      return Manifests.list(file, "tables", $"{where}: tables must be a list");
   }

   private void read_shared(string relative)
   {
      string where = $"shared encounter tables {relative}";
      JsonArray listed = read_file(WorldFiles.resolve(folder, relative), where);

      for (int i = 0; i < listed.Count; i++)
      {
         JsonObject table = Rules.keys(listed[i], shared_table_keys, $"{where} table {i}");

         if (table.text("name") is not string name || name.Trim().Length == 0 || shared.ContainsKey(name))
         {
            throw new ManifestError($"{where} table {i}: needs a unique name");
         }

         string at = $"{where} table {JsonText.repr(name)}";
         (int above, int below) = rate(table.get("rate"), at);
         shared[name] = new EncounterTable(above, below, read_entries(table.get("entries"), at));
      }
   }

   private List<(int slot, int method, int table)> read_map(string name, string path)
   {
      string where = $"map {JsonText.repr(name)}";

      if ((files.load(path, where) as JsonObject)?.get("encounters") is not object named)
      {
         return [];
      }

      if (named is not string relative)
      {
         throw new ManifestError($"{where} encounters: expected a file name");
      }

      where = $"{where} encounters {relative}";
      JsonArray listed = read_file(WorldFiles.resolve(Path.GetDirectoryName(path)!, relative), where);
      List<string> method_names = methods.Select(m => m.name).ToList();
      Dictionary<(int slot, int method), int> seen = [];
      List<(int slot, int method, int table)> refs = [];

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} table {i}";
         JsonObject table = Rules.keys(listed[i], map_table_keys, at);
         int slot = Manifests.integer(table.get("slot"), 0, MAX_SLOTS - 1, $"{at} slot");
         object? method_name = table.get("method", method_names[0]);
         int method = method_names.position(method_name);

         if (method < 0)
         {
            throw new ManifestError($"{at}: unknown method {JsonText.repr(method_name)} (the world's: " +
                                    $"{string.Join(", ", method_names)})");
         }

         if (!seen.TryAdd((slot, method), i))
         {
            throw new ManifestError($"{at}: slot {slot} already has a {JsonText.repr(method_name)} table (table " +
                                    $"{seen[(slot, method)]})");
         }

         EncounterTable compiled = read_table(table, $"{at} (slot {slot}, {method_name})");
         int index = tables.FindIndex(compiled.same);

         if (index < 0)
         {
            index = tables.Count;
            tables.Add(compiled);
         }

         refs.Add((slot, method, index));
      }

      return refs.Order().ToList();
   }

   private EncounterTable read_table(JsonObject table, string where)
   {
      if (table.get("table") is not object wanted)
      {
         (int above, int below) = rate(table.get("rate"), where);
         return new EncounterTable(above, below, read_entries(table.get("entries"), where));
      }

      if (table.get("entries") is not null)
      {
         throw new ManifestError($"{where}: give entries or a shared table, not both");
      }

      if (wanted is not string name || !shared.TryGetValue(name, out EncounterTable? found))
      {
         throw new ManifestError($"{where}: unknown shared table {JsonText.repr(wanted)}" +
                                 (Rules.is_set(world.get("encounter_tables"))
                                     ? ""
                                     : " (the world names no encounter_tables file)"));
      }

      if (table.get("rate") is object own)
      {
         (int above, int below) = rate(own, where);
         found = found with { above = above, below = below };
      }

      return found;
   }

   private List<EncounterEntry> read_entries(object? raw, string where)
   {
      BattleNames names = need_battle(where);

      if (raw is not JsonArray { Count: <= MAX_ENTRIES } listed)
      {
         throw new ManifestError($"{where}: entries lists up to {MAX_ENTRIES} entries (an empty table rolls nothing)");
      }

      List<EncounterEntry> entries = listed.Select((e, i) => read_entry(e, names, $"{where} entry {i}")).ToList();
      long worst = entries.Sum(highest_weight);
      return worst < WEIGHT_LIMIT ? entries : throw new ManifestError(
         $"{where}: weights times multipliers can reach {worst}; at most {WEIGHT_LIMIT - 1} (P-18)");
   }

   private EncounterEntry read_entry(object? raw, BattleNames names, string where)
   {
      JsonObject entry = Rules.keys(raw, entry_keys, where);
      int species = names.species_index(entry.get("species"), where);
      object? levels = entry.get("levels");

      if ((levels is long level ? new JsonArray([level, level]) : levels) is not JsonArray { Count: 2 } range)
      {
         throw new ManifestError($"{where}: levels is a level or [lowest, highest]");
      }

      int lowest = Manifests.integer(range[0], 1, names.level_max, $"{where} levels");
      int highest = Manifests.integer(range[1], lowest, names.level_max, $"{where} levels");
      int weight = Manifests.integer(entry.get("weight"), 1, MAX_WEIGHT, $"{where} weight");
      uint requires = condition_bits(entry.get("requires"), $"{where} requires");
      uint excludes = condition_bits(entry.get("excludes"), $"{where} excludes");

      if ((requires & excludes) != 0)
      {
         throw new ManifestError($"{where}: a condition is both required and excluded");
      }

      if (entry.get("modifiers", new JsonArray()) is not JsonArray { Count: <= MAX_MODIFIERS } listed)
      {
         throw new ManifestError($"{where}: modifiers lists up to {MAX_MODIFIERS} modifiers");
      }

      List<(int, int)> modifiers = listed.Select((m, i) =>
      {
         string at = $"{where} modifier {i}";
         JsonObject modifier = Rules.keys(m, modifier_keys, at);
         int condition = conditions.position(modifier.get("when"));
         return condition < 0
            ? throw new ManifestError($"{at}: unknown condition {JsonText.repr(modifier.get("when"))}")
            : (condition, factor(modifier.get("multiply"), $"{at} multiply"));
      }).ToList();
      return new EncounterEntry(species, lowest, highest, weight, requires, excludes, modifiers);
   }

   private uint condition_bits(object? raw, string where)
   {
      if (raw is not (null or JsonArray))
      {
         throw new ManifestError($"{where}: expected a list of condition names");
      }

      uint bits = 0;

      foreach (object? name in raw as JsonArray ?? [])
      {
         int index = conditions.position(name);
         bits |= index >= 0 ? 1u << index : throw new ManifestError(
            $"{where}: unknown condition {JsonText.repr(name)}" +
            (conditions.Count > 0 ? $" (the world's: {string.Join(", ", conditions)})"
                                  : " (the world lists no encounter_conditions)"));
      }

      return bits;
   }

   private static long highest_weight(EncounterEntry entry)
   {
      return entry.modifiers.Where(m => m.factor > FACTOR_ONE)
                  .Aggregate((BigInteger)entry.weight, (weight, m) => weight * m.factor >> FACTOR_SHIFT) is var most &&
             most < long.MaxValue / MAX_ENTRIES
         ? (long)most
         : long.MaxValue / MAX_ENTRIES;
   }

   // -- numbers ---------------------------------------------------------------------------------------------------

   /// <summary>A number such as 3, 0.5, "1/2" or "50%", not below 0.</summary>
   /// <exception cref="ManifestError">The value is no such number.</exception>
   public static Fraction fraction(object? value, string where)
   {
      Fraction found = value switch
      {
         bool => throw new ManifestError($"{where}: expected a number"),
         long whole => new Fraction(whole, 1),
         BigInteger whole => new Fraction(whole, 1),
         double number => Fraction.of(number).limited(MAX_RATE),
         string text => Fraction.parse(text) ?? throw new ManifestError(
            $"{where}: expected a number like 3, 0.5, \"1/2\" or \"50%\", got {JsonText.repr(value)}"),
         _ => throw new ManifestError($"{where}: expected a number, got {JsonText.repr(value)}"),
      };
      return found.numerator.Sign >= 0 ? found : throw new ManifestError($"{where}: must not be negative");
   }

   /// <summary>The odds a trigger starts an encounter, as two numbers.</summary>
   /// <exception cref="ManifestError">The value is no such odds.</exception>
   public static (int above, int below) rate(object? value, string where)
   {
      if (value is null)
      {
         throw new ManifestError($"{where}: needs a rate (the odds a trigger starts an encounter, e.g. \"1/10\")");
      }

      (BigInteger above, BigInteger below) odds;

      if (value is JsonArray pair)
      {
         odds = pair.Count == 2
            ? (Manifests.integer(pair[0], 0, MAX_RATE, $"{where} rate"),
               Manifests.integer(pair[1], 1, MAX_RATE, $"{where} rate"))
            : throw new ManifestError($"{where}: rate [n, m] has two numbers");
      }
      else
      {
         Fraction given = fraction(value, $"{where} rate").limited(MAX_RATE);
         odds = (given.numerator, given.denominator);
      }

      return odds.above <= odds.below ? ((int)odds.above, (int)odds.below) : throw new ManifestError(
         $"{where}: rate {JsonText.repr(value)} is above 1");
   }

   /// <summary>A weight's factor, times 256.</summary>
   /// <exception cref="ManifestError">The value is no such factor.</exception>
   public static int factor(object? value, string where)
   {
      Fraction given = fraction(value, where);
      BigInteger scaled = Fraction.floor(given.numerator * FACTOR_ONE * 2 + given.denominator, given.denominator * 2);
      return scaled <= MAX_FACTOR ? (int)scaled : throw new ManifestError(
         $"{where}: multiplier {JsonText.repr(value)} is above 128.00");
   }
}
