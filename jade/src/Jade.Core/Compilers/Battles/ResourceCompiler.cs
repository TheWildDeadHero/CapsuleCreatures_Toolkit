using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Checks the pools moves are paid from.</summary>
/// <param name="ruleset">The ruleset.</param>
/// <param name="ruleset_name">Its file.</param>
internal sealed class ResourceCompiler(Ruleset ruleset, string ruleset_name)
{
   /// <summary>What a move takes from its own pool where nothing is said.</summary>
   public const int DEFAULT_COST = 1;

   /// <summary>The engine's roles a pool can be kept in, with its scope.</summary>
   public static readonly OrderedDictionary<string, string> ENGINE_STORAGE_ROLES = new()
   {
      ["current_hp"] = "battler", ["pp"] = "move", ["pp_ups"] = "move",
   };

   /// <summary>The arguments of a pool's formulas, by use.</summary>
   public static readonly IReadOnlyDictionary<string, IReadOnlyList<string>> FORMULA_ARGUMENTS =
      new Dictionary<string, IReadOnlyList<string>>
      {
         ["max"] = ["base", "raises"], ["regen"] = ["value", "max"], ["cost"] = ["value", "max"],
      };

   /// <summary>The move fields that are no pool's base.</summary>
   public static readonly IReadOnlySet<string> MOVE_FIELDS = new HashSet<string>
   {
      "name", "type", "category", "power", "accuracy", "priority", "target", "flags", "crit_stage", "cost",
   };

   private const int BATTLER_BITS = 16;
   private const int MOVE_BITS = 8;
   private const string REGEN_PHASE = "regen";

   private static readonly HashSet<string> keys =
      ["name", "label", "scope", "stat", "base", "max", "raises", "persist", "empty", "regen"];

   private static readonly IReadOnlyList<string> move_only = ["base", "max", "raises"];

   /// <summary>The move fields that are a pool's base.</summary>
   public static HashSet<string> base_fields(IEnumerable<ResourceInfo> resources)
   {
      return resources.Select(pool => pool.base_field).OfType<string>().ToHashSet();
   }

   /// <summary>Checks the pools.</summary>
   public List<ResourceInfo> compile(object? value, IReadOnlyList<StatInfo> stats, RecordLayout layout, TurnInfo turn,
                                     PlatformLimits limits, string where, BattleTexts texts)
   {
      string place = $"{where}: resources";

      if (value is not JsonArray { Count: > 0 } entries)
      {
         throw new ManifestError($"{place}: a list of resources; a battle needs at least the battler resource with " +
                                 "\"empty\": \"faint\" on the pool stat (hit points)");
      }

      string pool = stats.First(stat => stat.pool).name;
      List<ResourceInfo> found = [];
      Dictionary<int, string> roles = [];

      for (int i = 0; i < entries.Count; i++)
      {
         string at = $"{place}[{i}] ({shown(entries[i] is JsonObject entry ? entry.get("name") : entries[i])})";
         ResourceInfo one = resource(check_keys(entries[i], keys, at), found, stats, pool, layout, at, texts);
         claim(roles, one.persist, one.name, "persist", at);
         claim(roles, one.raises, one.name, "raises", at);
         one = regenerating(one, (JsonObject)entries[i]!, at);
         int slot = one.faints ? NONE8 : found.Count(other => other.of_moves == one.of_moves && !other.faints);
         found.Add(one with { slot = slot });
      }

      check_set(found, pool, turn, limits, place);
      return found;
   }

   /// <summary>Checks what a move costs; a move that says nothing takes 1 from each of its own pools.</summary>
   public List<MoveCost> cost(JsonObject move, IReadOnlyList<ResourceInfo> resources, string where)
   {
      if (!move.ContainsKey("cost"))
      {
         return resources.Index().Where(pool => pool.Item.of_moves)
            .Select(pool => new MoveCost(pool.Index, DEFAULT_COST, null)).ToList();
      }

      if (move["cost"] is not JsonObject given)
      {
         throw new ManifestError($"{where}.cost: an object {{resource: amount or formula}}");
      }

      if (given.Keys.FirstOrDefault(name => resources.All(pool => pool.name != name)) is string unknown)
      {
         throw new ManifestError($"{where}.cost: unknown resource {quote(unknown)} (resources: " +
                                 $"{string.Join(", ", resources.Select(pool => pool.name))})");
      }

      return resources.Index().Where(pool => given.ContainsKey(pool.Item.name)).Select(pool =>
      {
         (int amount, string? formula) = this.amount(given[pool.Item.name], "cost", 0, pool.Item.storage_max,
                                                     $"{where}.cost.{pool.Item.name}");
         return new MoveCost(pool.Index, amount, formula);
      }).Where(cost => cost.amount != 0 || cost.formula is not null).ToList();
   }

   /// <summary>The bases a move gives its own pools.</summary>
   public static List<int> bases(JsonObject move, IEnumerable<ResourceInfo> resources, string where)
   {
      return resources.Where(pool => pool.of_moves).Select(pool => move.ContainsKey(pool.base_field!)
         ? integer(move[pool.base_field!], 0, U8_MAX, $"{where}.{pool.base_field}")
         : throw new ManifestError($"{where}: needs {quote(pool.base_field)} (the base of the move resource " +
                                   $"{quote(pool.name)}; no default)")).ToList();
   }

   private ResourceInfo resource(JsonObject given, List<ResourceInfo> others, IReadOnlyList<StatInfo> stats,
                                 string pool, RecordLayout layout, string at, BattleTexts texts)
   {
      object? name = given.get("name");

      if (!is_identifier(name))
      {
         throw new ManifestError($"{at}.name: a lower-case identifier, got {quote(name)}");
      }

      if (others.Any(other => other.name == (string)name!))
      {
         throw new ManifestError($"{at}: resource {quote(name)} is declared twice");
      }

      bool of_moves = choice(given.get("scope"), ResourceInfo.SCOPES, $"{at}.scope") == 1;
      bool faints = choice(given.get("empty", ResourceInfo.EMPTY_RULES[0]), ResourceInfo.EMPTY_RULES,
                           $"{at}.empty") == 1;
      ResourceInfo one = new()
      {
         name = (string)name!, label = texts.text(given.get("label", name), $"{at}.label"), of_moves = of_moves,
         faints = faints,
      };
      one = of_moves ? of_a_move(one, given, others, layout, at) : of_a_battler(one, given, stats, pool, at);
      return given.get("persist") is not object persist
         ? one
         : one with { persist = role(persist, layout, of_moves, "persist", at), persist_name = (string)persist };
   }

   private static ResourceInfo of_a_battler(ResourceInfo one, JsonObject given, IReadOnlyList<StatInfo> stats,
                                            string pool, string at)
   {
      if (move_only.FirstOrDefault(given.ContainsKey) is string key)
      {
         throw new ManifestError($"{at}.{key}: only a move resource has a {key}");
      }

      int stat = StatCompiler.index_of(stats, given.get("stat"));

      if (stat < 0)
      {
         throw new ManifestError($"{at}.stat: the stat that is its maximum, one of " +
                                 string.Join(", ", stats.Select(one => one.name)));
      }

      return one.faints && stats[stat].name != pool
         ? throw new ManifestError($"{at}: the faint resource is the pool stat's ({quote(pool)}): hit points")
         : one with { stat = stat };
   }

   private ResourceInfo of_a_move(ResourceInfo one, JsonObject given, List<ResourceInfo> others, RecordLayout layout,
                                  string at)
   {
      if (given.ContainsKey("stat"))
      {
         throw new ManifestError($"{at}.stat: a move resource's maximum is its \"max\" formula of the move's base");
      }

      if (one.faints)
      {
         throw new ManifestError($"{at}.empty: only a battler resource faints its battler");
      }

      object? field = given.get("base");

      if (!is_identifier(field) || MOVE_FIELDS.Contains((string)field!) || field is "editor")
      {
         throw new ManifestError($"{at}.base: the move field holding its base (a lower-case identifier that is not " +
                                 $"one of {string.Join(", ", MOVE_FIELDS.Order(PythonText.order))}), got " +
                                 quote(field));
      }

      if (others.Any(other => other.base_field == (string)field!))
      {
         throw new ManifestError($"{at}.base: another resource reads the move field {quote(field)}");
      }

      string? max = given.ContainsKey("max") ? named_formula(given["max"], "max", $"{at}.max") : null;
      one = one with { base_field = (string)field!, max = max };

      if (!given.ContainsKey("raises"))
      {
         return one;
      }

      return max is null
         ? throw new ManifestError($"{at}.raises: raises only change a \"max\" formula of (base, raises)")
         : one with
         {
            raises = role(given["raises"], layout, true, "raises", at), raises_name = (string)given["raises"]!,
         };
   }

   private ResourceInfo regenerating(ResourceInfo one, JsonObject given, string at)
   {
      if (!given.ContainsKey("regen"))
      {
         return one;
      }

      (int regen, string? formula) = amount(given["regen"], "regen", -I16_MAX - 1, I16_MAX, $"{at}.regen");
      return one with { regen = regen, regen_formula = formula };
   }

   private static void claim(Dictionary<int, string> roles, int role, string name, string key, string at)
   {
      if (role != NONE8 && !roles.TryAdd(role, $"{name}'s {key}"))
      {
         throw new ManifestError($"{at}.{key}: the role is also {roles[role]}");
      }
   }

   private static void check_set(List<ResourceInfo> found, string pool, TurnInfo turn, PlatformLimits limits,
                                 string place)
   {
      if (found.Count(one => one.faints) is not 1 and int fainting)
      {
         throw new ManifestError($"{place}: exactly one battler resource has \"empty\": \"faint\" (the pool stat's " +
                                 $"{quote(pool)}: hit points); found {fainting}");
      }

      int of_moves = found.Count(one => one.of_moves);
      int of_battlers = found.Count - of_moves;

      if (of_battlers > limits.max_battler_resources)
      {
         throw new ManifestError($"{place}: {of_battlers} battler resources; this platform's engine holds " +
                                 $"{limits.max_battler_resources} (hit points included)");
      }

      if (of_moves > limits.max_move_resources)
      {
         throw new ManifestError($"{place}: {of_moves} move resources; this platform's engine holds " +
                                 $"{limits.max_move_resources}");
      }

      List<string> back = found.Where(one => one.regen != 0 || one.regen_formula is not null).Select(one => one.name)
         .ToList();

      if (back.Count > 0 && !turn.ends_with(REGEN_PHASE))
      {
         throw new ManifestError($"{place}: {string.Join(", ", back)} regenerate(s) at the end of the turn: the " +
                                 "turn's end_of_turn needs a {\"run\": \"regen\"} phase");
      }
   }

   private (int amount, string? formula) amount(object? value, string use, long lowest, long highest, string where)
   {
      return value is string ? (0, named_formula(value, use, where)) : (integer(value, lowest, highest, where), null);
   }

   private string named_formula(object? name, string use, string where)
   {
      OrderedDictionary<string, Formula> named = ruleset.named_formulas;
      IReadOnlyList<string> arguments = FORMULA_ARGUMENTS[use];

      if (name is not string text || !named.TryGetValue(text, out Formula? formula))
      {
         throw new ManifestError($"{where}: names a formula of {ruleset_name} with \"args\" " +
                                 $"({string.Join(", ", arguments)}); its named formulas: {listed(named.Keys)}");
      }

      return formula.inputs.Count == arguments.Count
         ? text
         : throw new ManifestError($"{where}: {ruleset_name}'s {text} takes {formula.inputs.Count} args; a {use} " +
                                   $"formula takes ({string.Join(", ", arguments)})");
   }

   private static int role(object? name, RecordLayout layout, bool of_moves, string what, string where)
   {
      string scope = ResourceInfo.SCOPES[of_moves ? 1 : 0];

      if (name is not string text)
      {
         throw new ManifestError($"{where}.{what}: names a record role");
      }

      if (layout.find(text) is not RoleShape shape)
      {
         throw new ManifestError($"{where}.{what}: the layout holds no role {quote(text)}");
      }

      if (shape.id < RecordLayout.FIRST_CUSTOM && ENGINE_STORAGE_ROLES.GetValueOrDefault(text) != scope)
      {
         IEnumerable<string> fits = ENGINE_STORAGE_ROLES.Where(role => role.Value == scope).Select(role => role.Key);
         throw new ManifestError($"{where}.{what}: {quote(text)} is an engine role the engine fills itself; a " +
                                 $"{scope} resource names {string.Join(", ", fits)} or a custom role");
      }

      int wanted = of_moves ? layout.move_slots : 1;
      int bits = of_moves ? MOVE_BITS : BATTLER_BITS;

      if (shape.count != wanted)
      {
         throw new ManifestError($"{where}.{what}: {quote(text)} holds {shape.count} element(s); a {scope} resource " +
                                 $"needs {wanted} ({(of_moves ? "one per move slot" : "one")})");
      }

      return shape.width <= bits
         ? shape.id
         : throw new ManifestError($"{where}.{what}: {quote(text)} is {shape.width} bits wide; a {scope} pool is " +
                                   $"stored in {bits}");
   }
}
