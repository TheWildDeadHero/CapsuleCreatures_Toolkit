using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>How a role of a new record gets its value.</summary>
/// <param name="role">The role.</param>
/// <param name="id">Its number.</param>
/// <param name="count">Its elements.</param>
/// <param name="kind">Its way, a name of <see cref="GenerationCompiler.KINDS"/>.</param>
internal sealed record GenerationEntry(string role, int id, int count, string kind)
{
   /// <summary>Its value, or the lowest one.</summary>
   public long value { get; init; }

   /// <summary>The number of values, or the mask of two draws.</summary>
   public long span { get; init; }

   /// <summary>The number of the formula.</summary>
   public int derived { get; init; }

   /// <summary>The formula, or null.</summary>
   public Formula? formula { get; init; }

   /// <summary>The number of its way.</summary>
   public int kind_id => position(GenerationCompiler.KINDS, kind);
}

/// <summary>A whole role, or half of one with 32 bits, as formulas read it.</summary>
/// <param name="id">The role's number.</param>
/// <param name="role">The role.</param>
/// <param name="shift">The bits below it.</param>
/// <param name="mask">Its highest value.</param>
/// <param name="is_half">Whether it is a half.</param>
internal sealed record RecordInput(int id, string role, int shift, long mask, bool is_half);

/// <summary>Compiles how new records are filled.</summary>
internal static class GenerationCompiler
{
   /// <summary>The way of a formula.</summary>
   public const string DERIVED = "derived";

   /// <summary>What names of species fields start with in formulas.</summary>
   public const string SPECIES_PREFIX = "species.";

   /// <summary>The widest role formulas read as a whole.</summary>
   public const int MAX_WHOLE_BITS = 31;

   /// <summary>The bits of a half.</summary>
   public const int HALF_BITS = 16;

   /// <summary>The highest value of a half.</summary>
   public const long HALF_MASK = (1 << HALF_BITS) - 1;

   /// <summary>The element a formula computes.</summary>
   public const string ELEMENT = "element";

   private const string RANDOM = "random";
   private const string WIDE = "wide";
   private const string WIDE_LOW_FIRST = "wide_low_first";
   private const string CONSTANT = "constant";
   private const string RANDOM_RANGE = "random_range";
   private const string RANGE = "range";
   private const string ORDER = "order";
   private const string LAST = "last";
   private const string TRAIT = "trait";
   private const string TRAIT_COUNT = "TRAIT_COUNT";
   /// <summary>The most entries of a generation list.</summary>
   public const int MAX_ENTRIES = 32;

   private const long ONE_DRAW = 1L << 16;
   private const long TWO_DRAWS = 1L << 32;

   /// <summary>The ways, by number.</summary>
   public static readonly IReadOnlyList<string> KINDS =
      [RANDOM, WIDE, CONSTANT, "passive_slot", DERIVED, WIDE_LOW_FIRST];

   /// <summary>The roles the engine fills itself.</summary>
   public static readonly IReadOnlyList<string> BY_ENGINE = ["species_key", "level", "experience", "moves"];

   /// <summary>The orders of two draws, with their ways.</summary>
   public static readonly OrderedDictionary<string, string> WIDE_ORDERS = new()
   {
      ["high_first"] = WIDE, ["low_first"] = WIDE_LOW_FIRST,
   };

   /// <summary>The roles with a last value.</summary>
   public static readonly IReadOnlyList<string> LAST_ROLES = [TRAIT, "passive_selector"];


   /// <summary>How a role that no record stores is computed.</summary>
   public static readonly IReadOnlyList<string> UNSTORED_WAYS = [DERIVED, CONSTANT];
   private static readonly IReadOnlyList<string> ways = [RANDOM_RANGE, CONSTANT, DERIVED];
   private static readonly HashSet<string> entry_keys = [DERIVED, ORDER, "role", RANGE, CONSTANT, RANDOM_RANGE];

   /// <summary>What formulas can read of a record.</summary>
   public static OrderedDictionary<string, RecordInput> inputs_of(RecordLayout layout)
   {
      OrderedDictionary<string, RecordInput> found = [];

      foreach (string name in RecordLayout.ROLE_NAMES.Except(layout.custom.Select(role => role.name))
                  .Concat(layout.custom.Select(role => role.name)))
      {
         if (layout.find(name) is not RoleShape { count: 1 } role)
         {
            continue;
         }

         if (role.width > MAX_WHOLE_BITS)
         {
            found[name + "_hi"] = new RecordInput(role.id, name, HALF_BITS, HALF_MASK, true);
            found[name + "_lo"] = new RecordInput(role.id, name, 0, HALF_MASK, true);
         }
         else
         {
            found[name] = new RecordInput(role.id, name, 0, (1L << role.width) - 1, false);
         }
      }

      return found;
   }

   /// <summary>The ruleset's constants with those of the battle.</summary>
   public static Dictionary<string, long> constants_of(Ruleset ruleset, RulesInfo rules)
   {
      return new Dictionary<string, long>(ruleset.constants)
      {
         ["STAT_CAP"] = rules.stat_cap, ["LEVEL_MAX"] = rules.level_max,
      };
   }

   /// <summary>Checks the entries.</summary>
   /// <param name="value">The list, or null.</param>
   /// <param name="layout">The record.</param>
   /// <param name="ruleset">The ruleset, for its constants.</param>
   /// <param name="rules">The rules, for the battle's constants.</param>
   /// <param name="traits">The number of traits.</param>
   /// <param name="where">The structure's name.</param>
   /// <param name="filled">More roles the engine fills.</param>
   /// <param name="fields">The species' fields.</param>
   public static List<GenerationEntry> compile(object? value, RecordLayout layout, Ruleset ruleset, RulesInfo rules,
                                               int traits, string where, IEnumerable<string> filled,
                                               IReadOnlyList<SpeciesField> fields)
   {
      string place = $"{where}: generation";
      JsonArray entries = (value ?? new JsonArray()) as JsonArray is { Count: <= MAX_ENTRIES } given
         ? given
         : throw new ManifestError($"{place}: a list of at most {MAX_ENTRIES} entries");
      Dictionary<string, long> constants = constants_of(ruleset, rules);

      if (!constants.TryAdd(TRAIT_COUNT, traits))
      {
         throw new ManifestError($"{place}: the ruleset's constant {TRAIT_COUNT} clashes with the generation's own");
      }

      Compiler compiler = new(layout, constants, traits, [.. BY_ENGINE, .. filled], fields);
      List<GenerationEntry> found = entries.Select((entry, i) => compiler.compile(entry, $"{place}[{i}]"))
         .OfType<GenerationEntry>().ToList();
      check_unstored(found, layout, place);
      return found;
   }

   private static void check_unstored(List<GenerationEntry> entries, RecordLayout layout, string where)
   {
      foreach (string name in layout.unstored.Select(role => role.name))
      {
         List<string> kinds = entries.Where(entry => entry.role == name).Select(entry => entry.kind).ToList();

         if (kinds.Count != 1 || !UNSTORED_WAYS.Contains(kinds[0]))
         {
            throw new ManifestError($"{where}: the unstored role {quote(name)} is computed on read: give it exactly " +
                                    $"one {string.Join(" or ", UNSTORED_WAYS)} entry (it has {listed(kinds)})");
         }
      }
   }

   private sealed class Compiler(RecordLayout layout, Dictionary<string, long> constants, int traits,
                                 IReadOnlyList<string> filled, IReadOnlyList<SpeciesField> fields)
   {
      private int formulas;

      /// <summary>Checks an entry; null when there is nothing to draw.</summary>
      public GenerationEntry? compile(object? value, string where)
      {
         JsonObject given = check_keys(value, entry_keys, where);
         List<string> chosen = ways.Where(given.ContainsKey).ToList();

         if (chosen.Count != 1)
         {
            throw new ManifestError($"{where}: give exactly one of random_range, constant or derived");
         }

         if (given.ContainsKey(RANGE) && chosen[0] != DERIVED)
         {
            throw new ManifestError($"{where}.range: only a derived entry declares its range");
         }

         if (given.ContainsKey(ORDER) && chosen[0] != RANDOM_RANGE)
         {
            throw new ManifestError($"{where}.order: only a wide random_range has a draw order");
         }

         GenerationEntry entry = role_of(given.get("role"), where);
         long top = layout.highest_value(entry.role);
         return chosen[0] switch
         {
            CONSTANT => entry with
            {
               kind = CONSTANT, value = whole(given[CONSTANT], 0, top, $"{where}.constant"),
            },
            RANDOM_RANGE => random(entry, given, top, where),
            _ => derive(entry, given, top, where),
         };
      }

      private GenerationEntry role_of(object? value, string where)
      {
         if (value is not string name)
         {
            throw new ManifestError($"{where}.role: names a record role");
         }

         if (filled.Contains(name))
         {
            throw new ManifestError($"{where}.role: {quote(name)} is set by the engine when it makes a record " +
                                    $"({string.Join(", ", filled)})");
         }

         if ((layout.find(name) ?? layout.find_unstored(name)) is RoleShape role)
         {
            return new GenerationEntry(name, role.id, role.count, "");
         }

         int id = RecordLayout.number_of(name);
         return id >= 0 && !RecordLayout.RETIRED_ROLES.Contains(name)
            ? new GenerationEntry(name, id, layout.counts[id], "")
            : throw new ManifestError($"{where}.role: {quote(name)} is neither an engine role nor a custom role of " +
                                      $"the " +
                                      "layout");
      }

      private GenerationEntry? random(GenerationEntry entry, JsonObject given, long top, string where)
      {
         if (given[RANDOM_RANGE] is not JsonArray { Count: 2 } ends)
         {
            throw new ManifestError($"{where}.random_range: [lo, hi]");
         }

         long? low = bound(ends[0], entry.role, top, $"{where}.random_range[0]");
         long? high = bound(ends[1], entry.role, top, $"{where}.random_range[1]");

         if (high is null)
         {
            return low == 0
               ? entry with { kind = "passive_slot" }
               : throw new ManifestError($"{where}.random_range: the passive slots start at 0");
         }

         if (entry.role == TRAIT && ends[1] is LAST && traits == 0)
         {
            return null;
         }

         if (low is null || low > high)
         {
            throw new ManifestError($"{where}.random_range: [lo, hi] with lo <= hi");
         }

         GenerationEntry found = drawn(entry, given, low.Value, high.Value - low.Value + 1, where);
         return given.ContainsKey(ORDER) && found.kind == RANDOM
            ? throw new ManifestError($"{where}.order: only a wide random_range (two draws) has a draw order")
            : found;
      }

      private static GenerationEntry drawn(GenerationEntry entry, JsonObject given, long low, long span, string where)
      {
         if (span <= ONE_DRAW)
         {
            return entry with { kind = RANDOM, value = low, span = span };
         }

         if ((span & (span - 1)) != 0 || span > TWO_DRAWS)
         {
            throw new ManifestError($"{where}.random_range: more than {ONE_DRAW} values must be a power of two of " +
                                    $"them " +
                                    $"(two draws), got {span}");
         }

         object? order = given.get(ORDER, WIDE_ORDERS.GetAt(0).Key);
         return order is string name && WIDE_ORDERS.TryGetValue(name, out string? kind)
            ? entry with { kind = kind, value = low, span = span - 1 }
            : throw new ManifestError($"{where}.order: one of {string.Join(", ", WIDE_ORDERS.Keys)}, got " +
                                      quote(order));
      }

      /// <summary>An end of a range; null is the last passive slot.</summary>
      private long? bound(object? value, string role, long top, string where)
      {
         if (value is "max")
         {
            return top;
         }

         if (value is not LAST)
         {
            return whole(value, 0, top, where);
         }

         if (!LAST_ROLES.Contains(role))
         {
            throw new ManifestError($"{where}: {quote(LAST)} is the last value of {string.Join(" or ", LAST_ROLES)}");
         }

         return role == TRAIT ? traits - 1 : null;
      }

      private GenerationEntry derive(GenerationEntry entry, JsonObject given, long top, string where)
      {
         Bounds range = given.ContainsKey(RANGE)
            ? RulesetCompiler.check_range(given[RANGE], constants, $"{where}.range")
            : new Bounds(0, top);

         if (range.low < 0 || range.high > top)
         {
            throw new ManifestError($"{where}.range: must lie within [0, {top}] (the role's values)");
         }

         Dictionary<string, Bounds> ranges =
            inputs_of(layout).ToDictionary(one => one.Key, one => new Bounds(0, one.Value.mask));

         foreach (SpeciesField field in fields)
         {
            ranges[SPECIES_PREFIX + field.name] = new Bounds(0, field.max);
         }

         ranges[ELEMENT] = new Bounds(0, Math.Max(entry.count - 1, 0));
         FormulaNode tree = FormulaParser.parse(given[DERIVED], ranges.Keys, constants, $"{where}.derived");
         return entry with
         {
            kind = DERIVED, derived = formulas++,
            formula = new Formula
            {
               name = entry.role, inputs = tree.used_inputs().Order(PythonText.order).ToList(), tree = tree,
               expr = (string)given[DERIVED]!, range = range,
               bounds = FormulaBounds.of(tree, ranges, constants, $"{where}.derived"), ranges = ranges,
               constants = constants,
            },
         };
      }
   }
}
