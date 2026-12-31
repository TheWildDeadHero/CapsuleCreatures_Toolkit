using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Compiles how creatures change and train.</summary>
/// <param name="battle">The battle so far.</param>
/// <param name="manifest">Its manifest.</param>
/// <param name="types">Its types.</param>
/// <param name="passives">Its passives.</param>
internal sealed class GrowthCompiler(BattleInfo battle, JsonObject manifest, NameIndex types, NameIndex passives)
{
   /// <summary>The most conditions of a battle.</summary>
   public const int MAX_RULES = NONE16 - 1;

   /// <summary>The name of a species' own form.</summary>
   public const string BASE_FORM = "base";

   /// <summary>The role of trained values.</summary>
   public const string TRAINING_ROLE = "stat_training";

   private const string TRANSFORMATION = "transformation";
   private const string FORMS = "forms";
   private const string WHEN = "when";
   private const string ON = "on";
   private const string TIME_OF_DAY = "time_of_day";
   private const int MAX_CONTEXTS = 8;
   /// <summary>Most rules into other species.</summary>
   public const int MAX_TRANSFORMS = 8;

   /// <summary>Most forms besides a species' own.</summary>
   public const int MAX_FORMS = 15;

   private const int MAX_FORM_NAMES = 0xFE;
   private const int MAX_TRAINING = 0xFF;
   private const int CONTEXT_LIMIT = (1 << 30) - 1;

   /// <summary>The moments a creature can change at, by number.</summary>
   public static readonly IReadOnlyList<string> TRIGGERS = ["level_up", "item_use", "trade", "after_battle", "script"];

   /// <summary>What the formula of a gain is given.</summary>
   public static readonly IReadOnlyList<string> GAIN_ARGUMENTS = ["yield", "value", "total", "level"];

   private static readonly HashSet<string> transformation_keys =
      ["context_values", "cancel", "blocked", "learn", "form_role", "allow_eggs"];

   private static readonly HashSet<string> context_keys = ["name", "values", "range", "default"];
   private static readonly HashSet<string> training_keys = ["gain", "stat_cap", "total_cap", "yields", "point"];
   private static readonly HashSet<string> transform_keys = ["into", WHEN, ON, "takes_item", "also"];
   private static readonly HashSet<string> form_keys = ["name", "types", "base", "passives", "front", "back", WHEN, ON];
   private static readonly Bounds byte_range = new(0, U8_MAX);

   private readonly List<GrowthRule> rules = [];
   private readonly string where = battle.name;
   private readonly string structure_where = battle.structure_name;
   private TransformationInfo transformation = null!;
   private WhenScope scope = null!;

   /// <summary>Checks the values from the game.</summary>
   public static List<ContextValue> compile_contexts(object? value, string where)
   {
      if (value is not (null or JsonArray { Count: <= MAX_CONTEXTS }))
      {
         throw new ManifestError($"{where}: a list of at most {MAX_CONTEXTS} context values");
      }

      List<ContextValue> found = [];

      foreach ((int i, object? entry) in (value as JsonArray ?? []).Index())
      {
         ContextValue one = compile_context(entry, $"{where}[{i}]", found);
         found.Add(one);
      }

      return found;
   }

   private static ContextValue compile_context(object? entry, string where, List<ContextValue> before)
   {
      JsonObject given = check_keys(entry, context_keys, where);

      if (!is_identifier(given.get("name")))
      {
         throw new ManifestError($"{where}.name: a lower-case identifier");
      }

      string name = given.text("name")!;

      if (before.Any(one => one.name == name) || name is WhenScope.TRIGGER or WhenScope.ITEM)
      {
         throw new ManifestError($"{where}.name: {quote(name)} is taken");
      }

      if (given.ContainsKey("values") && given.ContainsKey("range"))
      {
         throw new ManifestError($"{where}: give values (names) or range, not both");
      }

      List<string> values = given.ContainsKey("values") ? value_names(given["values"], where) : [];
      Bounds range = values.Count > 0 ? new Bounds(0, values.Count - 1)
         : given.ContainsKey("range") ? context_range(given["range"], where) : byte_range;
      bool is_clock = name == TIME_OF_DAY;

      if (is_clock && !byte_range.holds(range))
      {
         throw new ManifestError($"{where}: the clock's time of day is 0 to {byte_range.high}");
      }

      object? usual = given.get("default", range.low);

      if (usual is string word)
      {
         usual = values.Contains(word)
            ? (long)values.IndexOf(word)
            : throw new ManifestError($"{where}.default: one of {listed(values, "its values (none named)")}");
      }

      return new ContextValue(name, values, range, integer(usual, range.low, range.high, $"{where}.default"),
                              is_clock ? 1 : 0);
   }

   private static List<string> value_names(object? value, string where)
   {
      if (value is not JsonArray { Count: > 0 } names || !names.All(is_identifier))
      {
         throw new ManifestError($"{where}.values: a list of lower-case identifiers (value 0 first)");
      }

      return names.Distinct().Count() == names.Count
         ? names.Cast<string>().ToList()
         : throw new ManifestError($"{where}.values: a name is given twice");
   }

   private static Bounds context_range(object? value, string where)
   {
      if (value is not JsonArray { Count: 2 } ends || !ends.All(end =>
                                                                end is long or bool or System.Numerics.BigInteger))
      {
         throw new ManifestError($"{where}.range: [lo, hi]");
      }

      int low = integer(ends[0], -CONTEXT_LIMIT, CONTEXT_LIMIT, $"{where}.range");
      int high = integer(ends[1], -CONTEXT_LIMIT, CONTEXT_LIMIT, $"{where}.range");
      return low <= high ? new Bounds(low, high) : throw new ManifestError($"{where}.range: [lo, hi]");
   }

   /// <summary>The names of the forms, by number.</summary>
   public static List<string> form_names(JsonArray? species)
   {
      return (species ?? []).objects().SelectMany(entry => (entry.array(FORMS) ?? []).objects())
         .Select(form => form.text("name")).OfType<string>().Where(name => name.ToLowerInvariant() != BASE_FORM)
         .Prepend(BASE_FORM).Distinct().ToList();
   }

   /// <summary>Compiles it all.</summary>
   public GrowthInfo compile()
   {
      transformation = compile_transformation(manifest.get(TRANSFORMATION), battle.layout, structure_where);
      scope = new WhenScope(battle, transformation.contexts, $"{structure_where}: {TRANSFORMATION}");
      List<string> names = form_names(manifest.array("species"));
      Dictionary<string, (int index, JsonObject entry)> entries = [];

      foreach ((int i, JsonObject entry) in (manifest.array("species") ?? []).objects().Index())
      {
         entries[entry.text("name")!] = (i, entry);
      }

      List<SpeciesGrowth> species = battle.species.Select(one => compile_species(
         one, entries[one.name].entry, $"{where}: species[{entries[one.name].index}] ({one.name})", names)).ToList();
      int? blocked = null;

      if (transformation.blocked is not null)
      {
         blocked = add(WhenRules.compile(transformation.blocked, null, scope,
                                         $"{structure_where}: {TRANSFORMATION}.blocked", "blocked"));
      }

      if (rules.Count > MAX_RULES)
      {
         throw new ManifestError($"{where}: more than {MAX_RULES} growth rules");
      }

      if (names.Count > MAX_FORM_NAMES)
      {
         throw new ManifestError($"{where}: more than {MAX_FORM_NAMES} distinct form names");
      }

      return new GrowthInfo
      {
         transformation = transformation, training = compile_training(manifest.get("training")), rules = rules,
         species = species, form_names = names, blocked = blocked, rederive = rederived_roles(), scope = scope,
      };
   }

   private int add(GrowthRule rule)
   {
      rules.Add(rule);
      return rules.Count - 1;
   }

   private List<string> rederived_roles()
   {
      return battle.generation.Where(
         one => one.formula is Formula formula && battle.layout.find(one.role) is not null &&
            formula.inputs.Any(name => name.StartsWith(GenerationCompiler.SPECIES_PREFIX, StringComparison.Ordinal) ||
                                  name == transformation.form_role_name)).Select(one => one.role).ToList();
   }

   /// <summary>Checks the transformation rules by themselves.</summary>
   public static TransformationInfo compile_transformation(object? value, RecordLayout layout, string where)
   {
      string place = $"{where}: {TRANSFORMATION}";
      JsonObject given = check_keys(value ?? new JsonObject(), transformation_keys, place);

      if (given.get("cancel", new JsonArray()) is not JsonArray cancel ||
          cancel.Any(trigger => position(TRIGGERS, trigger) < 0))
      {
         throw new ManifestError($"{place}.cancel: a list of triggers ({string.Join(", ", TRIGGERS)})");
      }

      if (cancel.Contains("item_use"))
      {
         throw new ManifestError($"{place}.cancel: 'item_use' is the item's own logic (it transforms or fails); a " +
                                 "player cannot stop it");
      }

      bool learn = flag(given, "learn", true, place);
      (int? id, bool stored) = given.get("form_role") is object role ? form_role(role, layout, place)
         : ((int?)null, false);
      return new TransformationInfo(compile_contexts(given.get("context_values"), $"{place}.context_values"),
                                    cancel.Aggregate(0, (all, trigger) => all | (1 << position(TRIGGERS, trigger))),
                                    learn, id, given.text("form_role"), stored, given.get("blocked"));
   }

   private static (int? id, bool stored) form_role(object value, RecordLayout layout, string place)
   {
      if (value is not string name || layout.every_custom.All(role => role.name != name))
      {
         throw new ManifestError($"{place}.form_role: a custom role of the layout (the record's form)");
      }

      RoleShape? stored = layout.find(name);
      RoleShape role = (stored ?? layout.find_unstored(name))!.Value;
      return role.count == 1
         ? (role.id, stored is not null)
         : throw new ManifestError($"{place}.form_role: {quote(name)} holds {role.count} elements; a form is one " +
                                   "value");
   }

   private SpeciesGrowth compile_species(SpeciesInfo species, JsonObject entry, string place, List<string> names)
   {
      List<TransformInfo> transforms = [];

      if (entry.get("transforms", new JsonArray()) is not JsonArray { Count: <= MAX_TRANSFORMS } given)
      {
         throw new ManifestError($"{place}.transforms: a list of at most {MAX_TRANSFORMS} rules");
      }

      foreach ((int i, object? one) in given.Index())
      {
         transforms.Add(compile_transform(one, species, $"{place}.transforms[{i}]"));
      }

      if (entry.get(FORMS, new JsonArray()) is not JsonArray { Count: <= MAX_FORMS } given_forms)
      {
         throw new ManifestError($"{place}.forms: a list of at most {MAX_FORMS} forms");
      }

      if (given_forms.Count > 0 && transformation.form_role is null)
      {
         throw new ManifestError($"{place}.forms: the structure's transformation.form_role names no record role for " +
                                 "the form");
      }

      List<FormInfo> forms = [];
      int? base_rule = null;

      foreach ((int i, object? one) in given_forms.Index())
      {
         string form_place = $"{place}.forms[{i}]";
         JsonObject form = check_keys(one, form_keys, form_place);

         if (form.text("name")?.ToLowerInvariant() == BASE_FORM)
         {
            base_rule = compile_base(form, species, base_rule is not null, form_place);
         }
         else
         {
            forms.Add(compile_form(form, species, forms, names, form_place));
         }
      }

      return new SpeciesGrowth(species.name, transforms, forms, base_rule,
                               base_rule is int rule ? rules[rule].triggers : 0);
   }

   private TransformInfo compile_transform(object? value, SpeciesInfo species, string place)
   {
      JsonObject given = check_keys(value, transform_keys, place);
      int find(object? name) => name is string text ? battle.species.FindIndex(one => one.name == text) : -1;
      int into = find(given.get("into"));

      if (into < 0 || battle.species[into] == species)
      {
         throw new ManifestError($"{place}.into: another species");
      }

      int also = given.get("also") is null ? NONE16 : find(given["also"]);

      if (also < 0)
      {
         throw new ManifestError($"{place}.also: a species (made beside it into a free party slot)");
      }

      bool takes = flag(given, "takes_item", false, place);

      if (!given.ContainsKey(WHEN))
      {
         throw new ManifestError($"{place}.when: required (the rule's expression)");
      }

      string name = given.text("into")!;
      int rule = add(WhenRules.compile(given[WHEN], given.get(ON), scope, place, $"{species.name} -> {name}"));
      return new TransformInfo(into, name, also, given.text("also"), rule, takes, rules[rule].triggers);
   }

   private int compile_base(JsonObject form, SpeciesInfo species, bool is_known, string place)
   {
      if (is_known || !form.ContainsKey(WHEN) || form.Keys.Any(key => key is not ("name" or WHEN or ON)))
      {
         throw new ManifestError($"{place}: a {quote(BASE_FORM)} entry gives the rule back to the species' own form: " +
                                 "only when (and on), once");
      }

      return compile_form_rule(form, species, BASE_FORM, place);
   }

   private int compile_form_rule(JsonObject form, SpeciesInfo species, string name, string place)
   {
      if (!transformation.form_stored)
      {
         throw new ManifestError($"{place}.when: a form chosen by rules is written to the record: the form role " +
                                 $"{quote(transformation.form_role_name)} must be stored");
      }

      return add(WhenRules.compile(form[WHEN], form.get(ON), scope, place, $"{species.name} form {name}"));
   }

   private FormInfo compile_form(JsonObject form, SpeciesInfo species, List<FormInfo> before, List<string> names,
                                 string place)
   {
      if (form.get("name") is not string name || !is_form_name(name) ||
          before.Any(one => one.name.Equals(name, StringComparison.OrdinalIgnoreCase)))
      {
         throw new ManifestError($"{place}.name: a new word ({quote(BASE_FORM)} is the species itself)");
      }

      FormInfo found = new()
      {
         name = name, name_id = names.IndexOf(name),
         types = form.ContainsKey("types") ? form_types(form["types"], species, place) : species.types,
         base_stats = form.ContainsKey("base") ? form_base(form["base"], place) : species.base_stats,
         passives = form.ContainsKey("passives") ? form_passives(form["passives"], place) : species.passives,
         front = picture(form, "front", species.front, place), back = picture(form, "back", species.back, place),
      };

      if (form.ContainsKey(WHEN))
      {
         int rule = compile_form_rule(form, species, name, place);
         return found with { rule = rule, triggers = rules[rule].triggers };
      }

      return !form.ContainsKey(ON)
         ? found
         : throw new ManifestError($"{place}.on: only a form with `when` has triggers");
   }

   private static bool is_form_name(string name)
   {
      return name.Length > 0 && char.IsAsciiLetter(name[0]) && name.All(c => char.IsAsciiLetterOrDigit(c) || c == '_');
   }

   private List<int> form_types(object? value, SpeciesInfo species, string place)
   {
      return value is JsonArray given && given.Count >= 1 && given.Count <= battle.chart.types_per_species
         ? [
            .. given.Select(type => types.of(type, $"{place}.types")),
            .. Enumerable.Repeat(NONE8, Math.Max(0, species.types.Count - given.Count)),
         ]
         : throw new ManifestError($"{place}.types: 1 to {battle.chart.types_per_species} types");
   }

   private List<int> form_base(object? value, string place)
   {
      return value is JsonArray given && given.Count == battle.stats.Count
         ? given.Select(one => integer(one, 1, U16_MAX, $"{place}.base")).ToList()
         : throw new ManifestError($"{place}.base: {battle.stats.Count} base stats " +
                                   $"({string.Join(' ', battle.stats.Select(stat => stat.name))})");
   }

   private List<int> form_passives(object? value, string place)
   {
      return value is JsonArray given && given.Count <= battle.passive_slots.Count
         ? [
            .. given.Select(one => one is null ? NONE8 : passives.of(one, $"{place}.passives")),
            .. Enumerable.Repeat(NONE8, battle.passive_slots.Count - given.Count),
         ]
         : throw new ManifestError($"{place}.passives: up to {battle.passive_slots.Count}, one per passive slot");
   }

   private static uint picture(JsonObject form, string side, uint usual, string place)
   {
      return !form.ContainsKey(side) ? usual
         : is_true(form[side]) ? asset_key(form[side], $"{place}.{side}") : 0;
   }

   private TrainingInfo? compile_training(object? value)
   {
      if (value is null)
      {
         return null;
      }

      string place = $"{structure_where}: training";
      JsonObject given = check_keys(value, training_keys, place);

      if (battle.layout.find(TRAINING_ROLE) is null)
      {
         throw new ManifestError($"{place}: training values live in the stat_training role, which the layout does " +
                                 $"not " +
                                 "hold");
      }

      long top = Math.Min(battle.layout.highest_value(TRAINING_ROLE), MAX_TRAINING);
      int stat_cap = integer(given.get("stat_cap", top), 0, top, $"{place}.stat_cap");
      long usual = Math.Min(stat_cap * battle.stats.Count, U16_MAX);
      int total_cap = integer(given.get("total_cap", usual), 0, U16_MAX, $"{place}.total_cap");
      Formula gain = gain_formula(given.get("gain"), place);
      (List<int> yields, long most) = compile_yields(given.get("yields", new JsonObject()), place);
      check_gain(gain, [new(0, most), new(0, stat_cap), new(0, total_cap), new(1, battle.rules.level_max)]);
      string? point = given.text("point");

      if (given.get("point") is object other && (point is null || !battle.ruleset.points.ContainsKey(point)))
      {
         throw new ManifestError($"{place}.point: names a point of {battle.ruleset_name} " +
                                 $"({listed(battle.ruleset.points.Keys, "none declared")}), got {quote(other)}");
      }

      return new TrainingInfo(gain.name, stat_cap, total_cap, yields, point);
   }

   private Formula gain_formula(object? value, string place)
   {
      OrderedDictionary<string, Formula> formulas = battle.ruleset.named_formulas;
      string arguments = string.Join(", ", GAIN_ARGUMENTS);

      if (value is not string name || !formulas.TryGetValue(name, out Formula? formula))
      {
         throw new ManifestError($"{place}.gain: names a formula of {battle.ruleset_name} with \"args\" " +
                                 $"({arguments}); " +
                                 $"its named formulas: {listed(formulas.Keys)}");
      }

      return formula.inputs.Count == GAIN_ARGUMENTS.Count
         ? formula
         : throw new ManifestError($"{battle.ruleset_name}: {name} takes {formula.inputs.Count} args; the training " +
                                   $"gain takes ({arguments})");
   }

   private (List<int> yields, long most) compile_yields(object? value, string place)
   {
      JsonObject given = value as JsonObject ?? throw new ManifestError($"{place}.yields: {{stat: species field}}");
      List<string> stats = battle.stats.Select(stat => stat.name).ToList();
      List<string> fields = battle.species_fields.Select(field => field.name).ToList();
      List<int> yields = Enumerable.Repeat(NONE8, stats.Count).ToList();
      long most = 0;

      foreach ((string stat, object? field) in given)
      {
         int index = position(fields, field);

         if (!stats.Contains(stat))
         {
            throw new ManifestError($"{place}.yields.{stat}: not a stat ({string.Join(", ", stats)})");
         }

         if (index < 0)
         {
            throw new ManifestError($"{place}.yields.{stat}: {quote(field)} is not a species field " +
                                    $"({listed(fields, "none declared")}; species_fields)");
         }

         yields[stats.IndexOf(stat)] = index;
         most = Math.Max(most, battle.species_fields[index].max);
      }

      return (yields, most);
   }

   private void check_gain(Formula gain, IReadOnlyList<Bounds> need)
   {
      string place = $"{battle.ruleset_name}: {gain.name} (training gain)";

      foreach ((int i, string input) in gain.inputs.Index())
      {
         if (!gain.ranges[input].holds(need[i]))
         {
            throw new ManifestError($"{place}: input {quote(input)} ({GAIN_ARGUMENTS[i]}) must cover {need[i]} (the " +
                                    $"engine passes values in that range); it declares {gain.ranges[input]}");
         }
      }

      if (!new Bounds(-MAX_TRAINING, MAX_TRAINING).holds(gain.range))
      {
         throw new ManifestError($"{place}: range must lie within [{-MAX_TRAINING}, {MAX_TRAINING}]");
      }
   }
}
