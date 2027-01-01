using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Compiles the combination methods of a battle.</summary>
internal sealed class CombineCompiler
{
   /// <summary>The key of the methods.</summary>
   public const string KEY = "combine_methods";

   /// <summary>A method that runs at once.</summary>
   public const string IMMEDIATE = "immediate";

   /// <summary>A method a nursery runs.</summary>
   public const string NURSERY = "nursery";

   /// <summary>A result that arrives as an egg.</summary>
   public const string EGG = "egg";

   /// <summary>The key of the item of an input.</summary>
   public const string ITEM = "item";

   /// <summary>The key of an item's quantity.</summary>
   public const string QUANTITY = "quantity";

   /// <summary>The key of what becomes of inputs.</summary>
   public const string AFTERWARDS_KEY = "afterwards";

   /// <summary>The key of what becomes of held items.</summary>
   public const string HELD_KEY = "held_items";

   /// <summary>The key for taking creatures out of boxes.</summary>
   public const string FROM_BOXES = "from_boxes";

   /// <summary>The key of who chooses the result.</summary>
   public const string RESULT_CHOOSER = "result_chooser";

   /// <summary>The key of the lists.</summary>
   public const string LISTS = "lists";

   /// <summary>The word for a species' type.</summary>
   public const string TYPE = "type";

   /// <summary>The steps of an egg cycle where nothing is said.</summary>
   public const int DEFAULT_CYCLE_STEPS = 256;

   /// <summary>The most rules of a method.</summary>
   public const int MAX_RULES = 32;

   /// <summary>The most moves a species can get by combining.</summary>
   public const int MAX_MOVES = 32;

   /// <summary>The most items an input takes.</summary>
   public const int MAX_SLOT_ITEMS = 32;

   public const string ANY = "any";
   private const string WHEN = "when";
   private const string CHANCE = "chance";
   private const string WEIGHT = "weight";
   private const string RECIPE = "recipe";
   private const string TABLE = "table";
   private const string PICK = "pick";
   private const string EXPRESSION = "expression";
   private const string RESULT = "result";
   private const string VALUE = "value";
   private const string FIRST = "first";
   public const string EVERY = "every";
   private const string LOST = "lost";
   private const string HELD_ROLE = "held_item";
   public const string INDEX = "index";
   public const string DEFAULT_LEVEL = "1";
   public const int DEFAULT_OUT_OF = 100;

   /// <summary>The kinds of methods.</summary>
   public static readonly IReadOnlyList<string> KINDS = [NURSERY, IMMEDIATE];

   /// <summary>How a result arrives.</summary>
   public static readonly IReadOnlyList<string> DELIVERIES = [IMMEDIATE, EGG];

   /// <summary>What becomes of an input.</summary>
   public static readonly IReadOnlyList<string> AFTERWARDS = ["kept", "consumed"];

   /// <summary>What becomes of a creature.</summary>
   public static readonly IReadOnlyList<string> SLOT_AFTERWARDS = [.. AFTERWARDS, "changed"];

   /// <summary>What becomes of held items.</summary>
   public static readonly IReadOnlyList<string> HELD_ITEMS = [LOST, "bag", RESULT];

   /// <summary>Who chooses moves and entries.</summary>
   public static readonly IReadOnlyList<string> CHOOSERS = ["ordered", "random", "player"];

   /// <summary>The kinds of rules.</summary>
   public static readonly IReadOnlyList<string> RULE_KINDS = [RECIPE, TABLE, EXPRESSION];

   /// <summary>Which species of a group is taken.</summary>
   public static readonly IReadOnlyList<string> PICK_CHOICES = [FIRST, "last", "random", EVERY];

   /// <summary>Which species is taken when none fits.</summary>
   public static readonly IReadOnlyList<string> PICK_ELSE = ["none", FIRST, "last"];

   /// <summary>Who chooses the result.</summary>
   public static readonly IReadOnlyList<string> RESULT_CHOOSERS = [FIRST, "player", "random", "best"];

   /// <summary>What a recipe looks at.</summary>
   public static readonly IReadOnlyList<string> MATCHER_KINDS = ["species", "field", TYPE, ANY, WHEN, ITEM];

   /// <summary>The moments a method has messages for.</summary>
   public static readonly IReadOnlyList<string> MOMENTS =
      ["unfit", "incompatible", "refused", "no_room", "combined", "not_enough"];

   private static readonly HashSet<string> value_keys = [VALUE];
   private static readonly HashSet<string> chance_keys = [VALUE, "out_of"];
   private static readonly HashSet<string> pick_keys = ["where", "order", "choose", "else"];
   private static readonly HashSet<string> moment_keys = MOMENTS.ToHashSet();

   private static readonly HashSet<string> rule_keys =
      [RECIPE, RESULT, TABLE, PICK, EXPRESSION, WHEN, CHANCE, WEIGHT];

   private readonly BattleInfo battle;
   private readonly CombineInfo combine;
   private readonly WhenScope record;
   private readonly GroupValues groups;
   private readonly BattleTexts texts;

   private CombineCompiler(BattleInfo battle, CombineInfo combine, WhenScope record, BattleTexts texts)
   {
      this.battle = battle;
      this.combine = combine;
      this.record = record;
      this.texts = texts;
      groups = new GroupValues(battle.species_fields, battle.names["types"]);
   }

   /// <summary>Compiles the methods.</summary>
   /// <param name="battle">The battle so far.</param>
   /// <param name="records">The methods with their inputs checked.</param>
   /// <param name="species">The species as they are written.</param>
   /// <param name="texts">Encodes the labels.</param>
   public static CombineInfo compile(BattleInfo battle, IReadOnlyList<MethodRecord> records, JsonArray species,
                                     BattleTexts texts)
   {
      List<List<int>> moves = moves_of(battle, species);

      if (records.Count == 0)
      {
         return new CombineInfo { moves = moves };
      }

      WhenScope scope = record_scope(battle);
      CombineInfo combine = new() { moves = moves, scope = scope };
      CombineCompiler compiler = new(battle, combine, scope, texts);
      List<CombineMethod> methods = records.Select(
         (one, i) => compiler.compile(one, $"{battle.structure_name}: {KEY}[{i}] ({one.name})")).ToList();
      CombineInfo found = new() { moves = moves, scope = scope, methods = methods,
                                 first_stages = first_stages(battle) };
      found.expressions.AddRange(combine.expressions);
      return found;
   }

   private static List<List<int>> moves_of(BattleInfo battle, JsonArray species)
   {
      IReadOnlyList<string> names = battle.names["moves"];
      Dictionary<string, int> places = species.objects().Index().ToDictionary(one => one.Item.text("name")!,
                                                                             one => one.Index);
      List<List<int>> found = [];

      foreach (int i in battle.species.Select(one => places[one.name]))
      {
         JsonObject entry = (JsonObject)species[i]!;
         string place = $"{battle.name}: species[{i}] ({shown(entry.get("name"))}).combine_moves";

         if (entry.get("combine_moves", new JsonArray()) is not JsonArray { Count: <= MAX_MOVES } moves ||
             moves.Select(shown).Distinct().Count() != moves.Count)
         {
            throw new ManifestError($"{place}: a list of move names (each once), at most {MAX_MOVES}");
         }

         found.Add(moves.Select(move => position(names, move) is >= 0 and int number
                                   ? number
                                   : throw new ManifestError($"{place}: {quote(move)} is not a move")).ToList());
      }

      return found;
   }

   /// <summary>The number of each species' first stage.</summary>
   public static List<int> first_stages(BattleInfo battle)
   {
      int count = battle.species.Count;
      int[] parents = Enumerable.Repeat(NONE16, count).ToArray();

      foreach ((int i, SpeciesGrowth growth) in battle.growth_rules.species.Index())
      {
         foreach (int into in growth.transforms.Select(change => change.into))
         {
            parents[into] = parents[into] == NONE16 && into != i ? i : parents[into];
         }
      }

      return Enumerable.Range(0, count).Select(i =>
      {
         for (int steps = 0; parents[i] != NONE16 && steps < count; steps++)
         {
            i = parents[i];
         }

         return i;
      }).ToList();
   }

   /// <summary>What conditions on an input can read: a member's inputs and the species.</summary>
   public static WhenScope record_scope(BattleInfo battle)
   {
      WhenScope scope = battle.growth_rules.scope.copy();
      IReadOnlyList<string> moves = battle.names["moves"];
      IReadOnlyList<string> passives = battle.names["passives"];
      IReadOnlyList<string> species = battle.species_names;
      IReadOnlyList<string> types = battle.names["types"];
      Bounds flag = new(0, 1);
      Bounds stages = new(1, species.Count);

      void add(string name, WhenInput input)
      {
         if (!scope.constants.ContainsKey(name))
         {
            scope.inputs.TryAdd(name, input);
         }
      }

      void words(IReadOnlyList<string> names, Func<string, string> word, int first)
      {
         foreach ((int i, string name) in names.Index())
         {
            if (!scope.inputs.ContainsKey(word(name)))
            {
               scope.constants.TryAdd(word(name), i + first);
            }
         }
      }

      foreach ((int i, string move) in moves.Index())
      {
         add(FieldCompiler.move_word(move), new WhenInput(flag, InputKind.Knows, i));
      }

      add(FieldCompiler.PASSIVE, new WhenInput(new Bounds(0, passives.Count), InputKind.Passive));

      foreach ((int i, GameReference reference) in battle.references.Index())
      {
         add(reference.word, new WhenInput(reference.range, InputKind.Game, i));
      }

      Bounds[] ranges = [stages, stages, new(0, Math.Max(types.Count - 1, 0))];

      foreach ((int i, string part) in WhenInput.PARTS.Index())
      {
         add(part, new WhenInput(ranges[i], InputKind.Part, i));
      }

      foreach ((int i, string type) in types.Index())
      {
         add(ValueScope.type_word(type), new WhenInput(flag, InputKind.HasType, i));
      }

      words(passives, FieldCompiler.passive_word, 1);
      words(species, name => ValueScope.SPECIES_WORD + ident(name).ToLowerInvariant(), 1);
      words(types, name => ValueScope.TYPE_WORD + ident(name).ToLowerInvariant(), 0);

      foreach (SpeciesField field in battle.species_fields)
      {
         words(field.values, name => $"{field.name}.{name}", 0);
      }

      return scope;
   }

   private int add_condition(string text, string owner, string place)
   {
      GrowthInfo growth = battle.growth_rules;
      int number = growth.add(WhenRules.compile(text, new JsonArray([FieldCompiler.LEAD_TRIGGER]), record, place,
                                                owner));
      return growth.rules.Count <= GrowthCompiler.MAX_RULES
         ? number
         : throw new ManifestError($"{place}: more than {GrowthCompiler.MAX_RULES} conditions in all");
   }

   private CombineMethod compile(MethodRecord method, string place)
   {
      JsonObject given = method.source;
      ValueCompiler values = new(combine.expressions,
                                 new ValueScope(battle, method.roles, method.places, method.min, record, place));
      string after = one_of(given.get(AFTERWARDS_KEY, AFTERWARDS[0]), AFTERWARDS, $"{place}.afterwards");
      List<CombineSlot> slots = compile_slots(method, after, values, place);
      string held = held_items(given.get(HELD_KEY, LOST), method.kind, $"{place}.{HELD_KEY}");
      int odds = compile_value(given.get("odds"), values, ValueKind.Base, $"{method.name} odds", $"{place}.odds");
      int fee = compile_value(given.get("fee"), values, ValueKind.Fee, $"{method.name} fee", $"{place}.fee");
      int level = values.compile(given.get("level", DEFAULT_LEVEL), ValueKind.Level, $"{method.name} level",
                                 $"{place}.level");
      List<CombineTable> tables = CombineTables.compile(given.get("tables"), method, groups, $"{place}.tables");

      if (given.get("results", new JsonArray()) is not JsonArray { Count: >= 1 and <= MAX_RULES } results)
      {
         throw new ManifestError($"{place}.results: 1 to {MAX_RULES} result rules");
      }

      string chooser = one_of(given.get(RESULT_CHOOSER, FIRST), RESULT_CHOOSERS, $"{place}.{RESULT_CHOOSER}");
      List<CombineRule> rules = results.Select((rule, i) => compile_rule(
         rule, method, tables, values, chooser != FIRST, $"{method.name} rule {i}", $"{place}.results[{i}]")).ToList();
      string delivery = one_of(given.get("delivery", IMMEDIATE), DELIVERIES, $"{place}.delivery");
      bool eggs = flag(given, "allow_eggs", false, place);

      if (given.ContainsKey("cycle_steps") && delivery != EGG)
      {
         throw new ManifestError($"{place}.cycle_steps: only a method delivering eggs counts egg cycles");
      }

      int cycle = integer(given.get("cycle_steps", (long)DEFAULT_CYCLE_STEPS), 1, U16_MAX, $"{place}.cycle_steps");
      CombineMoves moves = CombineLists.compile_moves(given.get("moves"), battle.layout.move_slots, method,
                                                      $"{place}.moves");
      List<CombineList> lists = new CombineLists(battle, method, values, texts).compile(given.get(LISTS),
                                                                                       $"{place}.{LISTS}");
      bool boxes = flag(given, FROM_BOXES, false, place);

      if (boxes && method.kind == NURSERY)
      {
         throw new ManifestError($"{place}.{FROM_BOXES}: a nursery method takes the records left in its nursery");
      }

      return new CombineMethod
      {
         label = texts.text(method.label, $"{place}.label"), record = method, slots = slots, held_items = held,
         odds = odds, fee = fee, level = level, tables = tables, rules = rules, afterwards = after,
         result_chooser = chooser, delivery = delivery, moves = moves, lists = lists,
         flags = (moves.fill ? 1 : 0) | (eggs ? 2 : 0) | (moves.push ? 4 : 0) | (boxes ? 8 : 0),
         cycle_steps = delivery == EGG ? cycle : 0,
         messages = message_numbers(given.get("messages"), $"{place}.messages"),
      };
   }

   private static int compile_value(object? value, ValueCompiler values, ValueKind kind, string owner, string place)
   {
      return value is null ? NONE16
         : values.compile(check_keys(value, value_keys, place).get(VALUE), kind, owner, $"{place}.value");
   }

   private List<CombineSlot> compile_slots(MethodRecord method, string after, ValueCompiler values, string place)
   {
      List<CombineSlot> takes = method.slots.Select(
         (slot, i) => slot_of(slot, after, $"{place}.inputs.slots[{i}]")).ToList();

      foreach ((int i, JsonObject slot) in method.slots.Index())
      {
         if (slot.text("requires") is string requires)
         {
            int condition = add_condition(requires, $"{KEY}:{method.name}.{method.roles[i]}",
                                          $"{place}.inputs.slots[{i}].requires");
            takes[i] = takes[i] with { condition = condition };
         }
      }

      return takes.Select((slot, i) =>
      {
         object? quantity = method.slots[i].get(QUANTITY);
         bool is_one = quantity is null or 1L or 1.0;
         return is_one ? slot : slot with
         {
            quantity = values.compile_number(quantity, NONE16, ValueKind.Base,
                                             $"{method.name} {method.roles[i]} quantity",
                                             $"{place}.inputs.slots[{i}].{QUANTITY}"),
         };
      }).ToList();
   }

   private CombineSlot slot_of(JsonObject slot, string after, string place)
   {
      string afterwards = (string)slot.get(AFTERWARDS_KEY, after)!;

      if (!slot.TryGetValue(ITEM, out object? given))
      {
         return new CombineSlot { takes_item = false, afterwards = afterwards };
      }

      if (given is ANY && !battle.names["items"].Contains(ANY))
      {
         return new CombineSlot { takes_item = true, takes_any = true, afterwards = afterwards };
      }

      JsonArray names = given as JsonArray ?? [given];

      if (names.Count is < 1 or > MAX_SLOT_ITEMS || names.Select(shown).Distinct().Count() != names.Count)
      {
         throw new ManifestError($"{place}.{ITEM}: an item, a list of 1 to {MAX_SLOT_ITEMS} different items or " +
                                 quote(ANY));
      }

      return new CombineSlot
      {
         takes_item = true, afterwards = afterwards,
         items = names.Select(name => item_number(name, $"{place}.{ITEM}")).ToList(),
      };
   }

   private int item_number(object? name, string place)
   {
      int index = position(battle.names["items"], name);
      return index >= 0 ? index + 1 : throw new ManifestError($"{place}: {quote(name)} is not an item");
   }

   private string held_items(object? value, string kind, string place)
   {
      string rule = one_of(value, HELD_ITEMS, place);

      if (rule != LOST && kind != IMMEDIATE)
      {
         throw new ManifestError($"{place}: a nursery has no bag at hand; only {quote(LOST)}");
      }

      return rule == LOST || battle.layout.roles.Contains(HELD_ROLE)
         ? rule
         : throw new ManifestError($"{place}: the monster layout has no {HELD_ROLE} role");
   }

   private List<int> message_numbers(object? value, string place)
   {
      JsonObject given = check_keys(value ?? new JsonObject(), moment_keys, place);
      return MOMENTS.Select(moment =>
      {
         object? key = given.get(moment);
         int number = position(battle.names.messages, key);
         return key is null ? NONE8
            : number >= 0 ? number
               : throw new ManifestError($"{place}.{moment}: {quote(key)} is not one of the battle's messages");
      }).ToList();
   }

   private CombineRule compile_rule(object? value, MethodRecord method, List<CombineTable> tables, ValueCompiler values,
                                    bool offers, string owner, string place)
   {
      JsonObject given = check_keys(value, rule_keys, place);
      List<string> kinds = RULE_KINDS.Where(given.ContainsKey).ToList();

      if (kinds.Count != 1)
      {
         throw new ManifestError($"{place}: one of recipe (with result), table (with pick) or expression");
      }

      CombineRule rule = compile_odds(new CombineRule { kind = kinds[0] }, given, values, offers, owner, place);
      rule = rule.kind switch
      {
         RECIPE => compile_recipe(rule, given, method, $"{KEY}:{owner}", place),
         TABLE => compile_table_rule(rule, given, tables, values, offers, owner, place),
         _ => rule with
         {
            expression = values.compile(given[EXPRESSION], ValueKind.Base, $"{owner} expression",
                                        $"{place}.expression"),
         },
      };

      if (rule.kind != RECIPE && given.ContainsKey(RESULT))
      {
         throw new ManifestError($"{place}.result: only a recipe names its result");
      }

      return rule.kind == TABLE || !given.ContainsKey(PICK)
         ? rule
         : throw new ManifestError($"{place}.pick: only a table rule picks");
   }

   private static CombineRule compile_odds(CombineRule rule, JsonObject given, ValueCompiler values, bool offers,
                                           string owner, string place)
   {
      int when = given.ContainsKey(WHEN)
         ? values.compile(given[WHEN], ValueKind.Base, $"{owner} when", $"{place}.when")
         : NONE16;
      (int chance, int out_of) = (NONE16, 1);

      if (given.get(CHANCE) is object odds)
      {
         JsonObject own = check_keys(odds, chance_keys, $"{place}.{CHANCE}");
         out_of = integer(own.get("out_of", (long)DEFAULT_OUT_OF), 1, NONE16, $"{place}.{CHANCE}.out_of");
         chance = values.compile(own.get(VALUE), ValueKind.Base, $"{owner} chance", $"{place}.{CHANCE}.value");
      }

      if (given.ContainsKey(WEIGHT) && !offers)
      {
         throw new ManifestError($"{place}.{WEIGHT}: only a method whose {RESULT_CHOOSER} is not {quote(FIRST)} " +
                                 $"weighs " +
                                 "its results");
      }

      int weight = given.get(WEIGHT) is object own_weight
         ? values.compile_number(own_weight, NONE16, ValueKind.Fee, $"{owner} weight", $"{place}.{WEIGHT}")
         : NONE16;
      return rule with { when = when, chance = chance, out_of = out_of, weight = weight };
   }

   private CombineRule compile_recipe(CombineRule rule, JsonObject given, MethodRecord method, string owner,
                                      string place)
   {
      if (given[RECIPE] is not JsonArray recipe || recipe.Count < method.min || recipe.Count > method.max)
      {
         throw new ManifestError($"{place}.recipe: {method.min} to {method.max} matchers (one per input)");
      }

      List<CombineMatcher> matchers = recipe.Select(
         (one, i) => compile_matcher(one, owner, $"{place}.recipe[{i}]")).ToList();
      int result = species_number(given.get(RESULT));
      return result >= 0
         ? rule with { matchers = matchers, result = result, result_name = given.text(RESULT) }
         : throw new ManifestError($"{place}.result: a species");
   }

   private int species_number(object? name) => position(battle.species_names, name);

   private CombineMatcher compile_matcher(object? value, string owner, string place)
   {
      int species = species_number(value);

      if (value is ANY && species < 0)
      {
         return new CombineMatcher(ANY, NONE8, 0);
      }

      if (value is string)
      {
         return species >= 0
            ? new CombineMatcher(MATCHER_KINDS[0], NONE8, species)
            : throw new ManifestError($"{place}: {quote(value)} is not a species");
      }

      if (value is not JsonObject { Count: 1 } pair)
      {
         throw new ManifestError($"{place}: a species name, {quote(ANY)}, {{FIELD: VALUE}}, {{\"type\": TYPE}}, " +
                                 $"{{\"{ITEM}\": ITEM}} or {{\"{WHEN}\": EXPR}}");
      }

      (string key, object? wanted) = pair.First();

      if (key == WHEN && !groups.has_field(key))
      {
         return wanted is string text && text.Trim().Length > 0
            ? new CombineMatcher(WHEN, NONE8, add_condition(text, owner, $"{place}.{WHEN}"))
            : throw new ManifestError($"{place}.{WHEN}: an expression over the input's record");
      }

      if (key == ITEM && !groups.has_field(key))
      {
         return new CombineMatcher(ITEM, NONE8, item_number(wanted, $"{place}.{ITEM}"));
      }

      if (key != TYPE && !groups.has_field(key))
      {
         throw new ManifestError($"{place}: {quote(key)} is not a species field " +
                                 $"({listed(groups.names, "none declared")})");
      }

      return new CombineMatcher(key == TYPE ? TYPE : "field", groups.number_of(key), groups.value(wanted, key, place));
   }

   private CombineRule compile_table_rule(CombineRule rule, JsonObject given, List<CombineTable> tables,
                                          ValueCompiler values, bool offers, string owner, string place)
   {
      int table = given[TABLE] is string name ? tables.FindIndex(one => one.name == name) : -1;

      if (table < 0)
      {
         throw new ManifestError($"{place}.table: one of the method's tables " +
                                 $"({listed(tables.Select(one => one.name))})");
      }

      CombinePick pick = compile_pick(given.get(PICK), values, $"{owner} pick", $"{place}.pick");
      return pick.choose != EVERY || offers
         ? rule with { table = table, pick = pick }
         : throw new ManifestError($"{place}.pick.choose: {quote(EVERY)} needs a method whose {RESULT_CHOOSER} is " +
                                   $"not " +
                                   quote(FIRST));
   }

   private CombinePick compile_pick(object? value, ValueCompiler values, string owner, string place)
   {
      JsonObject given = value is string text
         ? new JsonObject { ["where"] = text }
         : check_keys(value ?? new JsonObject(), pick_keys, place);
      int condition = given.get("where") is object where
         ? values.compile(where, ValueKind.Pick, owner, $"{place}.where")
         : NONE16;
      object? order = given.get("order", INDEX);

      if (order is not INDEX && !groups.has_field(order))
      {
         throw new ManifestError($"{place}.order: {quote(INDEX)} or a species field ({listed(groups.names)})");
      }

      string choose = one_of(given.get("choose", FIRST), PICK_CHOICES, $"{place}.choose");
      string other = one_of(given.get("else", PICK_ELSE[0]), PICK_ELSE, $"{place}.else");
      return new CombinePick(condition, order is INDEX ? NONE8 : groups.number_of((string)order!), choose, other);
   }
}
