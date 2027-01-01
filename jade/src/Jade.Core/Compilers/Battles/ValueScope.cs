using System.Text.RegularExpressions;
using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>What a value is for; it says what else it can read.</summary>
internal enum ValueKind
{
   /// <summary>Only the inputs.</summary>
   Base,

   /// <summary>Whether a candidate is picked.</summary>
   Pick,

   /// <summary>The result's level.</summary>
   Level,

   /// <summary>A fee or a weight.</summary>
   Fee,

   /// <summary>The amount of a list's entry.</summary>
   Entry,

   /// <summary>A stay in a nursery.</summary>
   Stay,

   /// <summary>A call.</summary>
   Call,
}

/// <summary>Something a value can read.</summary>
/// <param name="range">Its values.</param>
/// <param name="code">How C++ reads it.</param>
/// <param name="reads_field">Whether it is a species field.</param>
internal sealed record ValueInput(Bounds range, string code, bool reads_field = false);

/// <summary>What the values of combinations, nurseries and calls can read: the inputs' records and more.</summary>
internal sealed partial class ValueScope
{
   /// <summary>The number of creatures.</summary>
   public const string COUNT = "count";

   /// <summary>A species a table offers.</summary>
   public const string CANDIDATE = "cand";

   /// <summary>The resulting species.</summary>
   public const string RESULT = "result";

   /// <summary>An entry of a list.</summary>
   public const string ENTRY = "entry";

   /// <summary>What words for species start with.</summary>
   public const string SPECIES_WORD = "sp.";

   /// <summary>What words for types start with.</summary>
   public const string TYPE_WORD = "type.";

   private const string HAS_TYPE = "has_type.";
   private const string LEVEL_SUM = "level_sum";
   private const string SAME_SPECIES = "same_species";

   /// <summary>Values over all inputs.</summary>
   public static readonly IReadOnlyList<string> AGGREGATES =
      [LEVEL_SUM, "level_avg", "level_min", "level_max", SAME_SPECIES];

   /// <summary>What an entry of a list has.</summary>
   public static readonly IReadOnlyList<string> ENTRY_PARTS = ["value", "best", "sum", COUNT, "own"];

   private static readonly Bounds flag_range = new(0, 1);

   private readonly string where;
   private readonly IReadOnlyList<string> roles;
   private readonly HashSet<string> item_roles;
   private readonly WhenScope record;
   private readonly Dictionary<string, int> type_words;
   private readonly int most_creatures;
   private readonly OrderedDictionary<string, ValueInput> inputs = [];
   private readonly Dictionary<string, ValueInput> candidate;
   private readonly Dictionary<string, ValueInput> result;
   private readonly KeyValuePair<string, ValueInput> result_level;
   private Dictionary<string, ValueInput> entry = [];

   /// <summary>What the values of some inputs can read.</summary>
   /// <param name="battle">The battle so far.</param>
   /// <param name="roles">What the inputs are called.</param>
   /// <param name="places">Each one's number among the creatures; null for an item.</param>
   /// <param name="least">The fewest inputs.</param>
   /// <param name="record">What conditions on the creatures can read.</param>
   /// <param name="where">Where the values stand, for messages.</param>
   public ValueScope(BattleInfo battle, IReadOnlyList<string> roles, IReadOnlyList<int?> places, int least,
                     WhenScope record, string where)
   {
      GrowthInfo growth = battle.growth_rules;
      IReadOnlyList<string> types = battle.names["types"];
      IReadOnlyList<string> species = battle.species_names;
      this.roles = roles;
      this.record = record;
      this.where = where;
      item_roles = roles.Where((_, i) => places[i] is null).ToHashSet();
      type_words = types.Index().ToDictionary(one => type_word(one.Item), one => one.Index);
      constants = new Dictionary<string, long>(growth.scope.constants);
      most_creatures = places.Count(place => place is not null);

      foreach ((int i, string role) in roles.Index())
      {
         add_role(battle, role, i);
      }

      add(COUNT, new Bounds(places.Take(least).Count(place => place is not null), most_creatures),
          "static_cast<int32_t>(in.count)");
      add_aggregates(battle.rules.level_max);

      foreach ((int i, ContextValue context) in growth.transformation.contexts.Index())
      {
         add(context.name, context.range, $"in.contexts[{i}]");
      }

      add_words(species, types, battle.species_fields);
      candidate = species_inputs(battle, CANDIDATE, "candidate_part");
      result = species_inputs(battle, RESULT, "result_part");
      result_level = KeyValuePair.Create($"{RESULT}.level", new ValueInput(new Bounds(1, battle.rules.level_max),
                                                                          "static_cast<int32_t>(in.result_level)"));
   }

   /// <summary>The words with a value.</summary>
   public Dictionary<string, long> constants { get; }

   /// <summary>The word for having a type.</summary>
   public static string type_word(string name) => HAS_TYPE + ident(name).ToLowerInvariant();

   /// <summary>Adds an input; it must be new.</summary>
   public void add(string name, Bounds range, string code, bool reads_field = false)
   {
      if (!inputs.TryAdd(name, new ValueInput(range, code, reads_field)))
      {
         throw new ManifestError($"{where}: {quote(name)} names two inputs (a record role and a species field, or a " +
                                 "part); rename one");
      }
   }

   /// <summary>Sets an input, new or not.</summary>
   public void replace(string name, Bounds range, string code) => inputs[name] = new ValueInput(range, code);

   private void add_role(BattleInfo battle, string role, int slot)
   {
      if (item_roles.Contains(role))
      {
         add($"{role}.{CombineCompiler.ITEM}", new Bounds(0, battle.names["items"].Count),
             $"combine::input_item(in, {slot})");
         return;
      }

      foreach ((string name, WhenInput input) in battle.growth_rules.scope.inputs)
      {
         if (input.part is { is_one_of_many: false })
         {
            add($"{role}.{name}", input.range, code_of(input, slot));
         }
      }

      List<Bounds> ranges = part_ranges(battle, 0);

      foreach ((int i, string part) in WhenInput.PARTS.Index())
      {
         add($"{role}.{part}", ranges[i], $"combine::input_part(in, {slot}, " +
                                          $"combine::Part::{RulesetWriter.camel(part)})");
      }

      foreach ((int i, SpeciesField field) in battle.species_fields.Index())
      {
         add($"{role}.{field.name}", new Bounds(0, field.max), $"combine::input_field(in, {slot}, {i})", true);
      }
   }

   private static List<Bounds> part_ranges(BattleInfo battle, int first)
   {
      Bounds species = new(first, battle.species_names.Count);
      return [species, species, new Bounds(0, Math.Max(battle.names["types"].Count - 1, 0))];
   }

   private static string code_of(WhenInput input, int slot)
   {
      return input.kind switch
      {
         InputKind.Role => $"static_cast<int32_t>({WhenInput.masked($"combine::input_role(in, {slot}, " +
            $"monster::RoleId{{0x{input.part!.id:X2}}}, {input.part.element})", input.part)})",
         InputKind.Stat => $"combine::input_stat(in, {slot}, {input.index})",
         InputKind.Knows => $"combine::input_knows(in, {slot}, {input.index})",
         InputKind.HasType => $"combine::input_has_type(in, {slot}, {input.index})",
         _ => $"combine::input_passive(in, {slot})",
      };
   }

   private void add_aggregates(int level_max)
   {
      foreach (string name in AGGREGATES)
      {
         Bounds range = name switch
         {
            LEVEL_SUM => new Bounds(0, level_max * most_creatures), SAME_SPECIES => flag_range,
            _ => new Bounds(0, level_max),
         };
         add(name, range, $"combine::aggregate(in, combine::Aggregate::{RulesetWriter.camel(name)})");
      }
   }

   private void add_words(IReadOnlyList<string> species, IReadOnlyList<string> types,
                          IReadOnlyList<SpeciesField> fields)
   {
      foreach ((int i, string name) in species.Index())
      {
         add_word(SPECIES_WORD + ident(name).ToLowerInvariant(), i + 1);
      }

      foreach ((int i, string name) in types.Index())
      {
         add_word(TYPE_WORD + ident(name).ToLowerInvariant(), i);
      }

      foreach ((string field, int i, string value) in fields.SelectMany(
                  field => field.values.Index().Select(one => (field.name, one.Index, one.Item))))
      {
         add_word($"{field}.{value}", i);
      }

      foreach ((string word, long value) in record.constants.Where(one => !inputs.ContainsKey(one.Key)))
      {
         constants.TryAdd(word, value);
      }
   }

   private void add_word(string word, int value)
   {
      if (!inputs.ContainsKey(word) && !constants.TryAdd(word, value) && constants[word] != value)
      {
         throw new ManifestError($"{where}: the word {quote(word)} names two values; rename one");
      }
   }

   private static Dictionary<string, ValueInput> species_inputs(BattleInfo battle, string prefix, string function)
   {
      List<Bounds> ranges = part_ranges(battle, 1);
      Dictionary<string, ValueInput> found = [];

      foreach ((int i, string part) in WhenInput.PARTS.Index())
      {
         found[$"{prefix}.{part}"] =
            new ValueInput(ranges[i], $"combine::{function}(in, combine::Part::{RulesetWriter.camel(part)}, 0)");
      }

      foreach ((int i, SpeciesField field) in battle.species_fields.Index())
      {
         found[$"{prefix}.{field.name}"] = new ValueInput(new Bounds(0, field.max),
                                                          $"combine::{function}(in, combine::Part::Field, {i})", true);
      }

      return found;
   }

   /// <summary>Lets values read the entry of a list.</summary>
   /// <param name="values">The entry's values.</param>
   /// <param name="top">The highest amount.</param>
   public void set_entry(Bounds values, long top)
   {
      if (roles.Contains(ENTRY))
      {
         throw new ManifestError($"{where}: a method with {CombineCompiler.LISTS} has no slot role {quote(ENTRY)} (a " +
                                 $"list's amount reads {ENTRY}.*)");
      }

      Bounds amount = new(0, top);
      Bounds[] ranges = [values, amount, new(0, top * most_creatures), new(0, most_creatures), amount];
      entry = ENTRY_PARTS.Zip(ranges).ToDictionary(one => $"{ENTRY}.{one.First}",
                                                   one => new ValueInput(one.Second, $"in.{ENTRY}.{one.First}"));
   }

   /// <summary>What a value can read, with the names its text uses.</summary>
   /// <param name="kind">What the value is for.</param>
   /// <param name="text">The value.</param>
   public OrderedDictionary<string, ValueInput> view(ValueKind kind, string text)
   {
      OrderedDictionary<string, ValueInput> found = new(inputs);
      IEnumerable<KeyValuePair<string, ValueInput>> more = kind switch
      {
         ValueKind.Pick => candidate, ValueKind.Level => result, ValueKind.Fee => result.Append(result_level),
         ValueKind.Entry => result.Append(result_level).Concat(entry), _ => [],
      };

      foreach ((string name, ValueInput input) in more)
      {
         found[name] = input;
      }

      foreach (string name in dotted_name().Matches(text).Select(match => match.Value))
      {
         if (!found.ContainsKey(name) && !constants.ContainsKey(name) && read_name(name, kind) is ValueInput input)
         {
            found[name] = input;
         }
      }

      return found;
   }

   private ValueInput? read_name(string name, ValueKind kind)
   {
      string head = name[..name.IndexOf('.')];
      string tail = name[(head.Length + 1)..];

      if (item_roles.Contains(head))
      {
         return null;
      }

      if (roles.Contains(head))
      {
         return record.inputs.TryGetValue(tail, out WhenInput? own) &&
            (own.kind is InputKind.Role or InputKind.Stat or InputKind.Knows or InputKind.Passive or InputKind.HasType)
               ? new ValueInput(own.range, code_of(own, roles.ToList().IndexOf(head)))
               : null;
      }

      if (record.inputs.TryGetValue(name, out WhenInput? game) && game.kind == InputKind.Game)
      {
         return new ValueInput(game.range, game.code);
      }

      return !type_words.TryGetValue(tail, out int type) ? null
         : head == CANDIDATE && kind == ValueKind.Pick
            ? new ValueInput(flag_range, $"combine::candidate_has_type(in, {type})")
            : head == RESULT && (kind is ValueKind.Level or ValueKind.Fee or ValueKind.Entry)
               ? new ValueInput(flag_range, $"combine::result_has_type(in, {type})")
               : null;
   }

   [GeneratedRegex(@"[A-Za-z_]\w*(?:\.\w+)+")]
   private static partial Regex dotted_name();
}
