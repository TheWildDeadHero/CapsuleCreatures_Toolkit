using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>What moves are checked against.</summary>
internal sealed class MoveScope
{
   /// <summary>The types.</summary>
   public required NameIndex types { get; init; }

   /// <summary>The categories' names.</summary>
   public required NameIndex category_names { get; init; }

   /// <summary>The categories.</summary>
   public required IReadOnlyList<CategoryInfo> categories { get; init; }

   /// <summary>The move flags.</summary>
   public required IReadOnlyList<string> flags { get; init; }

   /// <summary>The highest critical hit stage.</summary>
   public required long crit_max { get; init; }

   /// <summary>The pools.</summary>
   public required IReadOnlyList<ResourceInfo> resources { get; init; }

   /// <summary>The category of each type, or null when each move states its own.</summary>
   public required IReadOnlyList<int>? type_categories { get; init; }
}

/// <summary>Checks the moves.</summary>
internal static class MoveCompiler
{
   /// <summary>The widest bracket, up or down.</summary>
   public const int MAX_PRIORITY = 7;

   /// <summary>What a move can be aimed at, by number.</summary>
   public static readonly IReadOnlyList<string> TARGETS =
      ["selected", "selected_foe", "self", "ally", "all_foes", "all_others", "random_foe", "field"];

   private const string DAMAGE = "damage";
   private const string STATUS = "status";
   private const string USES = "pp";
   private const long SHARE_SHIFT = 8;

   private static readonly HashSet<string> keys = [.. ResourceCompiler.MOVE_FIELDS];
   private static readonly IReadOnlyList<string> bodies = ["then", "else", "body"];

   /// <summary>Checks the moves.</summary>
   /// <param name="entries">The moves.</param>
   /// <param name="scope">What they refer to.</param>
   /// <param name="pools">Checks their costs.</param>
   /// <param name="logic">The owners of logic by kind and name.</param>
   /// <param name="where">The battle's file.</param>
   /// <param name="texts">Encodes texts.</param>
   public static List<MoveInfo> compile(JsonArray entries, MoveScope scope, ResourceCompiler pools,
                                        IReadOnlyDictionary<(string kind, string name), JsonObject> logic,
                                        string where, BattleTexts texts)
   {
      return entries.objects().Select((entry, i) => new MoveChecker(
         entry, $"{where}: moves[{i}] ({shown(entry.get("name"))})", scope, pools, texts).compile(
            logic.GetValueOrDefault(("move", (string)entry["name"]!)))).ToList();
   }

   /// <summary>Every statement of an owner's handlers, with those inside others.</summary>
   public static IEnumerable<JsonObject> statements_of(JsonObject owner)
   {
      return list_of(owner, "handlers").objects().SelectMany(handler => walk(handler.array("body")));
   }

   private static IEnumerable<JsonObject> walk(JsonArray? body)
   {
      foreach (JsonObject statement in body?.objects() ?? [])
      {
         yield return statement;

         foreach (JsonObject inner in bodies.SelectMany(key => walk(statement.array(key))))
         {
            yield return inner;
         }
      }
   }

   /// <summary>The damage and status statements of a move's logic, in order.</summary>
   private static List<string> operations_of(JsonObject owner)
   {
      return statements_of(owner).Select(statement => statement.text("stmt")).Where(kind => kind is DAMAGE or "inflict")
         .Select(kind => kind == DAMAGE ? DAMAGE : STATUS).ToList();
   }

   private static DamageHints hints_of(JsonObject? owner)
   {
      long amount = 0;
      int levels = 0;
      int share = 0;

      foreach (JsonObject statement in owner is null ? [] : statements_of(owner))
      {
         if (statement.text("stmt") != "damage_hp" || statement.text("who") != "target" ||
             !is_true(statement.get("typed")))
         {
            continue;
         }

         switch (statement.get("amount"))
         {
            case long number:
               amount += number;
               break;

            case JsonObject { Count: 1 } level when level.text("ref") == "user.level":
               levels++;
               break;

            case var other when share == 0:
               share = share_of(other as JsonObject);
               break;
         }
      }

      return new DamageHints(amount, levels, share);
   }

   /// <summary>The share in "max(1, target.hp * SHARE >> 8)", or 0.</summary>
   private static int share_of(JsonObject? value)
   {
      return value?.text("call") == "max" && value.array("args") is [1L, JsonObject shift] &&
         shift.text("op") == ">>" && shift.array("args") is [JsonObject product, SHARE_SHIFT] &&
         product.text("op") == "*" && product.array("args") is [JsonObject { Count: 1 } pool, long share] &&
         pool.text("ref") == "target.hp" && share is >= 1 and <= Q8_ONE
         ? (int)share
         : 0;
   }

   /// <summary>Checks one move.</summary>
   private sealed class MoveChecker(JsonObject entry, string place, MoveScope scope, ResourceCompiler pools,
                                    BattleTexts texts)
   {
      private int category;

      public MoveInfo compile(JsonObject? logic)
      {
         check_fields();
         category = category_of();
         bool hits = scope.categories[category].is_damaging;
         int target = position(TARGETS, entry.get("target", TARGETS[0]));

         if (target < 0)
         {
            throw new ManifestError($"{place}: target must be one of {string.Join(", ", TARGETS)}");
         }

         int flags = flags_of();
         int power = integer(entry.get("power", 0L), 0, U16_MAX, $"{place}.power");

         if (!hits && power != 0)
         {
            throw new ManifestError($"{place}: moves of a non-damaging category have no power");
         }

         List<string> operations = checked_operations(logic, hits, power);
         DamageHints hints = hints_of(logic);
         List<int> name = texts.text(entry.get("name"), $"{place}.name");
         int type = scope.types.of(entry.get("type"), $"{place}.type");
         object? accuracy = entry.get("accuracy", (long)PERCENT);
         MoveInfo move = new()
         {
            name = name, source_name = (string)entry["name"]!, formula = operations.Contains(DAMAGE), type = type,
            category = category, power = power,
            accuracy = accuracy is null ? 0 : integer(accuracy, 1, PERCENT, $"{place}.accuracy"),
            bases = ResourceCompiler.bases(entry, scope.resources, place),
            cost = pools.cost(entry, scope.resources, place),
            priority = integer(entry.get("priority", 0L), -MAX_PRIORITY, MAX_PRIORITY, $"{place}.priority"),
            target = target, flags = flags,
            crit_stage = integer(entry.get("crit_stage", 0L), 0, scope.crit_max, $"{place}.crit_stage"),
            statuses = (int)Math.Min(U8_MAX, operations.Count(kind => kind == STATUS)), hints = hints,
         };
         return hints.amount <= I16_MAX && hints.levels <= U8_MAX
            ? move
            : throw new ManifestError($"{place}: too much fixed damage");
      }

      private void check_fields()
      {
         HashSet<string> bases = ResourceCompiler.base_fields(scope.resources);

         if (entry.ContainsKey(USES) && !bases.Contains(USES))
         {
            throw new ManifestError($"{place}.pp: a move's pp is the base of a move resource now: declare " +
                                    "{\"name\": \"pp\", \"scope\": \"move\", \"base\": \"pp\", ...} in the " +
                                    "structure's resources (tools/battle_resources.py migrates a battle)");
         }

         check_keys(entry, new HashSet<string>(keys.Concat(bases)), place);
      }

      private int category_of()
      {
         IReadOnlyList<string> names = scope.category_names.names;

         if (scope.type_categories is null)
         {
            return scope.category_names.of(entry.get("category", names[0]), $"{place}.category");
         }

         int by_type = scope.type_categories[scope.types.of(entry.get("type"), $"{place}.type")];
         int found = entry.ContainsKey("category")
            ? scope.category_names.of(entry["category"], $"{place}.category")
            : by_type;
         return !scope.categories[found].is_damaging || found == by_type
            ? found
            : throw new ManifestError($"{place}.category: the structure's category_by_type decides a damaging " +
                                      $"move's category ({names[by_type]} for {shown(entry.get("type"))}); state " +
                                      "none, or a non-damaging one");
      }

      private int flags_of()
      {
         int flags = 0;

         foreach (object? name in list_of(entry, "flags"))
         {
            int bit = position(scope.flags, name);
            flags |= bit >= 0
               ? 1 << bit
               : throw new ManifestError($"{place}: unknown flag {quote(name)} (the manifest's move_flags: " +
                                         $"{listed(scope.flags)})");
         }

         return flags;
      }

      private List<string> checked_operations(JsonObject? logic, bool hits, int power)
      {
         List<string> operations = logic is null ? [] : operations_of(logic);

         if (logic is null && hits && power == 0)
         {
            throw new ManifestError($"{place}: a move of a damaging category without .ceffect logic hits with its " +
                                    "power (give it power, or logic)");
         }

         // A move that says nothing about its hit has the standard one.
         if (hits && (logic is null || (power != 0 && !has_hit(logic))))
         {
            operations.Add(DAMAGE);
         }

         return !operations.Contains(DAMAGE) || (hits && power != 0)
            ? operations
            : throw new ManifestError($"{place}: a damage effect needs a move of a damaging category with power");
      }

      private static bool has_hit(JsonObject logic)
      {
         return list_of(logic, "handlers").objects().Any(handler => handler.text("phase") == "hit");
      }
   }
}
