using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Battles.Checks;
using static Jade.Core.Compilers.Battles.GenerationCompiler;

namespace Jade.Core.Compilers.Battles;

/// <summary>A part of a record: some bits of an element of a role.</summary>
/// <param name="role">The role.</param>
/// <param name="id">Its number.</param>
/// <param name="element">The element.</param>
/// <param name="shift">The bits below the part.</param>
/// <param name="mask">The part's highest value, or 0 for the whole element.</param>
/// <param name="is_one_of_many">Whether the role has more elements.</param>
internal sealed record RecordPart(string role, int id, int element, int shift, long mask, bool is_one_of_many = false);

/// <summary>What an input of a condition is.</summary>
internal enum InputKind
{
   /// <summary>A part of the record.</summary>
   Role,

   /// <summary>A stat's value.</summary>
   Stat,

   /// <summary>A species field.</summary>
   Field,

   /// <summary>The moment.</summary>
   Trigger,

   /// <summary>The item.</summary>
   Item,

   /// <summary>A value from the game.</summary>
   Context,

   /// <summary>Whether a move is known.</summary>
   Knows,

   /// <summary>The passive.</summary>
   Passive,

   /// <summary>A flag or variable of the game.</summary>
   Game,

   /// <summary>The species, its first stage or its type.</summary>
   Part,

   /// <summary>Whether the species has a type.</summary>
   HasType,
}

/// <summary>Something conditions can read.</summary>
/// <param name="range">Its values.</param>
/// <param name="kind">What it is.</param>
/// <param name="index">Which one of its kind.</param>
/// <param name="part">The part of the record it is, or null.</param>
internal sealed record WhenInput(Bounds range, InputKind kind, int index = 0, RecordPart? part = null)
{
   /// <summary>The parts of a species, by number.</summary>
   public static readonly IReadOnlyList<string> PARTS = ["species", "base", "type"];

   /// <summary>How C++ reads it.</summary>
   public string code => kind switch
   {
      InputKind.Role => $"static_cast<int32_t>({masked(role_code(part!), part!)})",
      InputKind.Stat => $"static_cast<int32_t>(in.stats[{index}])",
      InputKind.Field => $"rules::species_field_of(static_cast<int32_t>(in.species), {index})",
      InputKind.Trigger => "static_cast<int32_t>(in.ctx->trigger)",
      InputKind.Item => "static_cast<int32_t>(in.ctx->item)",
      InputKind.Knows => $"rules::member_knows(in, {index})",
      InputKind.Passive => "rules::member_passive(in)",
      InputKind.Game => $"rules::field_state({index})",
      InputKind.Part => $"rules::member_part(in, combine::Part::{RulesetWriter.camel(PARTS[index])})",
      InputKind.HasType => $"rules::member_has_type(in, {index})",
      _ => $"in.ctx->values[{index}]",
   };

   private static string role_code(RecordPart part)
   {
      return $"battle::record_value(*in.rec, monster::RoleId{{{part.id}}}, {part.element})";
   }

   /// <summary>The code that takes a part's bits out of a value.</summary>
   public static string masked(string get, RecordPart part)
   {
      return part.mask != 0 ? $"({get} >> {part.shift}) & 0x{part.mask:X}u" : get;
   }
}

/// <summary>What conditions about creatures can read: roles, stats, fields, the moment and the game.</summary>
internal sealed class WhenScope
{
   /// <summary>The input for the moment.</summary>
   public const string TRIGGER = "trigger";

   /// <summary>The input for the item.</summary>
   public const string ITEM = "item";

   /// <summary>What names of stats start with.</summary>
   public const string STAT_PREFIX = "stat.";

   private const string ITEM_PREFIX = "item.";

   /// <summary>The names of the inputs.</summary>
   /// <param name="battle">The battle so far.</param>
   /// <param name="contexts">The values from the game.</param>
   /// <param name="where">Where conditions stand, for messages.</param>
   public WhenScope(BattleInfo battle, IReadOnlyList<ContextValue> contexts, string where)
   {
      constants = constants_of(battle.ruleset, battle.rules);
      List<string> stats = battle.stats.Select(stat => stat.name).ToList();
      add_roles(battle.layout, stats);

      foreach ((int i, string stat) in stats.Index())
      {
         add(STAT_PREFIX + stat, new WhenInput(new Bounds(0, U16_MAX), InputKind.Stat, i));
      }

      foreach ((int i, SpeciesField field) in battle.species_fields.Index())
      {
         add(SPECIES_PREFIX + field.name, new WhenInput(new Bounds(0, field.max), InputKind.Field, i));
      }

      IReadOnlyList<string> items = battle.names["items"];
      add(TRIGGER, new WhenInput(new Bounds(0, GrowthCompiler.TRIGGERS.Count - 1), InputKind.Trigger));
      add(ITEM, new WhenInput(new Bounds(0, items.Count), InputKind.Item));

      foreach ((int i, ContextValue context) in contexts.Index())
      {
         add(context.name, new WhenInput(context.range, InputKind.Context, i));
      }

      add_words(items, contexts, where);
   }

   private WhenScope(WhenScope from)
   {
      constants = new Dictionary<string, long>(from.constants);
      inputs = new OrderedDictionary<string, WhenInput>(from.inputs);
   }

   /// <summary>The inputs by their names.</summary>
   public OrderedDictionary<string, WhenInput> inputs { get; } = [];

   /// <summary>The words with a value.</summary>
   public Dictionary<string, long> constants { get; }

   /// <summary>The inputs' values.</summary>
   public Dictionary<string, Bounds> ranges => inputs.ToDictionary(one => one.Key, one => one.Value.range);

   /// <summary>How C++ reads the inputs.</summary>
   public Dictionary<string, string> codes => inputs.ToDictionary(one => one.Key, one => one.Value.code);

   /// <summary>A copy that can be given more.</summary>
   public WhenScope copy() => new(this);

   /// <summary>Adds an input.</summary>
   public void add(string name, WhenInput input) => inputs[name] = input;

   private void add(string name, Bounds range, RecordPart part) =>
      add(name, new WhenInput(range, InputKind.Role, 0, part));

   private void add_roles(RecordLayout layout, List<string> stats)
   {
      HashSet<string> custom = layout.custom.Select(role => role.name).ToHashSet();

      foreach (string name in RecordLayout.ROLE_NAMES.Where(name => !custom.Contains(name))
                  .Concat(layout.every_custom.Select(role => role.name)).Where(name => name != "species_key"))
      {
         if ((layout.find(name) ?? layout.find_unstored(name)) is not RoleShape role)
         {
            continue;
         }

         Bounds whole = new(0, layout.highest_value(name));
         Bounds half = new(0, HALF_MASK);

         if (role.count == 1 && role.width > MAX_WHOLE_BITS)
         {
            add(name + "_hi", half, new RecordPart(name, role.id, 0, HALF_BITS, HALF_MASK));
            add(name + "_lo", half, new RecordPart(name, role.id, 0, 0, HALF_MASK));
         }
         else if (role.count == 1)
         {
            add(name, whole, new RecordPart(name, role.id, 0, 0, 0));
         }
         else if (RecordLayout.PER_STAT_ROLES.Contains(name) && role.count == stats.Count)
         {
            add_elements(name, role, whole, stats);
         }
         else if (custom.Contains(name) && role.width <= MAX_WHOLE_BITS)
         {
            add_elements(name, role, whole, Enumerable.Range(0, role.count).Select(i => $"{i}"));
         }
      }
   }

   private void add_elements(string name, RoleShape role, Bounds range, IEnumerable<string> elements)
   {
      foreach ((int i, string element) in elements.Index())
      {
         add($"{name}.{element}", range, new RecordPart(name, role.id, i, 0, 0, true));
      }
   }

   private void add_words(IReadOnlyList<string> items, IReadOnlyList<ContextValue> contexts, string where)
   {
      OrderedDictionary<string, int> words = [];

      foreach ((int i, string trigger) in GrowthCompiler.TRIGGERS.Index())
      {
         words[trigger] = i;
      }

      foreach ((int i, string item) in items.Index())
      {
         string word = ident(item).ToLowerInvariant();
         words[ITEM_PREFIX + word] = i + 1;
         words.TryAdd(word, i + 1);
      }

      foreach ((int i, string value) in contexts.SelectMany(context => context.values.Index()))
      {
         if (!words.TryAdd(value, i) && words[value] != i)
         {
            throw new ManifestError($"{where}: the word {quote(value)} names two values (a trigger, an item or " +
                                    $"another " +
                                    "context value); rename one");
         }
      }

      foreach ((string word, int value) in words)
      {
         if (inputs.ContainsKey(word))
         {
            if (word.StartsWith(ITEM_PREFIX, StringComparison.Ordinal) || GrowthCompiler.TRIGGERS.Contains(word))
            {
               throw new ManifestError($"{where}: the word {quote(word)} is also an input name; rename that role or " +
                                       "field");
            }
         }
         else if (!constants.TryAdd(word, value) && constants[word] != value)
         {
            throw new ManifestError($"{where}: the word {quote(word)} is also a ruleset constant");
         }
      }
   }
}
