using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A nursery as its panel shows it.</summary>
internal sealed record NurseryRow(string name, long slots, string method, string check, long odds_scale, bool gain,
                                  bool fee, string gain_value, string fee_value);

/// <summary>Whether a system takes eggs.</summary>
internal sealed record EggRefusal(string system, string what, string name, bool is_allowed);

/// <summary>The eggs and the nurseries of the structure.</summary>
internal static class Nurseries
{
   public const string ALLOW = "allow_eggs";
   public const string METHOD = "method";
   public const string CHECK = "check";
   public const string SCALE = "odds_scale";
   public const string GAIN = "gain";
   public const string FEE = "fee";
   private const string EGGS = NurseryCompiler.EGGS;
   private const string ONE = NurseryCompiler.NURSERY;
   private const string SEVERAL = NurseryCompiler.NURSERIES;
   private const string SLOTS = "slots";
   private const string VALUE = "value";
   private const string STEP = "step_effect";
   private const string SCRIPT = "hatch_script";
   private const string CYCLES = "cycles_field";
   private const string LOOK = "sprite_field";
   private const string DEFAULT_NAME = "nursery";
   private const string SCRIPT_WORD = "nursery";
   private const string IN_WORD = "in";

   private static readonly string[] egg_roles = ["role", "counter"];
   private static readonly string[] value_keys = [GAIN, FEE];
   private static readonly string[] required = ["role", "counter", CYCLES, STEP];
   private static readonly string[] created_sections = ["rules", "lead"];

   private static readonly IReadOnlySet<string> stay = new HashSet<string> { NurseryCompiler.STAY };

   private static readonly OrderedDictionary<string, string> sections = new()
   {
      ["rules"] = "battle setup", ["recruit"] = "recruitment", ["lead"] = "encounter lead",
      ["transformation"] = "transformation",
   };

   private static readonly OrderedDictionary<string, string> lists = new()
   {
      ["field_actions"] = "field action", ["items"] = "item", ["combine_methods"] = "combination method",
      ["step_effects"] = "step effect",
   };

   /// <summary>The kinds of script statements that name a nursery.</summary>
   public static readonly IReadOnlyList<string> STATEMENTS =
   [
      "deposit", "withdraw", "count", "levels", "fee", "ready", "odds", "take",
   ];

   /// <summary>What an egg has, in the order of the page.</summary>
   public static readonly IReadOnlyList<string> EGG_KEYS =
   [
      "role", "counter", CYCLES, STEP, SCRIPT, "name", "sprite", LOOK,
   ];

   /// <summary>What the eggs are, or null.</summary>
   public static JsonObject? eggs(BattleProject project) => project.data_of(EGGS).child(EGGS);

   /// <summary>The nurseries, whichever way they are written.</summary>
   public static List<JsonObject> all(JsonObject data)
   {
      return data.array(SEVERAL) is not null ? [.. data.objects(SEVERAL)]
         : data.child(ONE) is JsonObject one ? [one] : [];
   }

   /// <summary>The nurseries.</summary>
   public static List<JsonObject> all(BattleProject project) => all(project.merged());

   /// <summary>Whether the nurseries have names of their own.</summary>
   public static bool is_named(BattleProject project) => project.data_of(SEVERAL).array(SEVERAL) is not null;

   /// <summary>The nurseries' names.</summary>
   public static List<string> names(BattleProject project)
   {
      return all(project).Select(one => StructureWords.shown(one.get(Given.NAME, DEFAULT_NAME))).ToList();
   }

   /// <summary>A nursery, or the first.</summary>
   public static JsonObject? find(BattleProject project, string? name = null)
   {
      return all(project).Zip(names(project)).FirstOrDefault(one => name is null || one.Second == name).First;
   }

   /// <summary>The roles an egg's role and counter can be.</summary>
   public static List<string> role_choices(BattleProject project)
   {
      return Record.rows(project).Where(one => one.is_custom && one.count == 1 && one.is_stored)
                                 .Select(one => one.name).ToList();
   }

   /// <summary>The combination methods that work in a nursery.</summary>
   public static List<string> method_choices(BattleProject project)
   {
      return Combination.LIST.all(project).Where(one => one.text("kind") == CombineCompiler.NURSERY)
                             .Select(one => one.text(Given.NAME)!).ToList();
   }

   /// <summary>The methods that lay eggs, with the steps of a cycle.</summary>
   public static List<(string name, long steps)> egg_methods(BattleProject project)
   {
      return Combination.LIST.all(project).Where(one => one.text("delivery") == CombineCompiler.EGG)
                        .Select(one => (one.text(Given.NAME)!,
                                        one.integer("cycle_steps", CombineCompiler.DEFAULT_CYCLE_STEPS))).ToList();
   }

   /// <summary>What an egg has, as the page shows it.</summary>
   public static OrderedDictionary<string, string>? egg_row(BattleProject project)
   {
      if (eggs(project) is not JsonObject eggs_now)
      {
         return null;
      }

      OrderedDictionary<string, string> row = [];

      foreach (string key in EGG_KEYS)
      {
         row[key] = eggs_now.text(key) ?? "";
      }

      row[Given.NAME] = row[Given.NAME].Length > 0 ? row[Given.NAME] : NurseryCompiler.DEFAULT_EGG_NAME;
      return row;
   }

   /// <summary>A nursery as its panel shows it.</summary>
   public static NurseryRow? row(BattleProject project, string? name = null)
   {
      if (find(project, name) is not JsonObject one)
      {
         return null;
      }

      JsonObject? method = Combination.LIST.all(project)
                                      .FirstOrDefault(given => given.text(Given.NAME) == one.text(METHOD));
      long most = method is null ? 0 : Combination.count_of(method).max;
      return new NurseryRow(StructureWords.shown(one.get(Given.NAME, DEFAULT_NAME)), one.integer(SLOTS, most),
                            one.text(METHOD) ?? "", one.text(CHECK) ?? "",
                            one.integer(SCALE, NurseryCompiler.DEFAULT_ODDS_SCALE), has(GAIN), has(FEE), own(GAIN),
                            own(FEE));

      bool has(string key) => one.get(key) is true or JsonObject;

      string own(string key) => one.child(key) is JsonObject given ? StructureWords.shown(given.get(VALUE, "")) : "";
   }

   /// <summary>Which systems take eggs.</summary>
   public static List<EggRefusal> refusals(BattleProject project)
   {
      List<EggRefusal> rows = [];

      foreach ((string key, string what) in sections)
      {
         JsonObject? given = project.data_of(key).child(key);

         if (given is not null || created_sections.Contains(key))
         {
            rows.Add(new EggRefusal(key, what, "", given?.get(ALLOW) is true));
         }
      }

      foreach ((string key, string what) in lists)
      {
         rows.AddRange(project.data_of(key).objects(key).Where(one => one.text(Given.NAME) is not null)
                              .Select(one => new EggRefusal(key, what, one.text(Given.NAME)!,
                                                            one.get(ALLOW) is true)));
      }

      return rows;
   }

   /// <summary>Lets a system take eggs, or refuse them.</summary>
   public static void set_refusal(BattleProject project, string system, string name, bool is_allowed)
   {
      JsonObject holder = flag_holder(project, system, name, is_allowed);
      project.guarded(() => holder.put(ALLOW, is_allowed ? true : null));
   }

   /// <summary>What happens to eggs from another game.</summary>
   public static string transfer_eggs(BattleProject project)
   {
      string? rule = project.structure.data.text(NurseryCompiler.TRANSFER_EGGS);
      return rule is not null && NurseryCompiler.TRANSFER_RULES.Contains(rule) ? rule
         : NurseryCompiler.TRANSFER_RULES[0];
   }

   /// <summary>Changes what happens to eggs from another game.</summary>
   public static void set_transfer_eggs(BattleProject project, string rule)
   {
      if (!NurseryCompiler.TRANSFER_RULES.Contains(rule))
      {
         throw new DocumentError($"transfer_eggs: one of {string.Join(", ", NurseryCompiler.TRANSFER_RULES)}");
      }

      project.guarded(() => project.structure.data.put(NurseryCompiler.TRANSFER_EGGS,
                                                       rule == NurseryCompiler.TRANSFER_RULES[0] ? null : rule));
   }

   /// <summary>What new eggs would use.</summary>
   public static (string role, string counter, string cycles, string step) egg_defaults(BattleProject project)
   {
      List<string> roles = role_choices(project);
      string role = pick(roles, ["egg"], null, "a custom role of one element for the egg role (Structure > Record)");
      string counter = pick(roles, ["hatch", "counter"], role, "a second custom role for the hatch counter");
      string cycles = pick(SpeciesFields.names(project), ["hatch", "cycle"], null,
                           "a species field for the hatch cycles");
      string step = pick(StepEffects.LIST.names(project), ["egg", "hatch"], null,
                         "a step effect for the egg cycles (Structure > Step effects)");
      return (role, counter, cycles, step);
   }

   /// <summary>What a new nursery would use.</summary>
   public static (string method, string check) nursery_defaults(BattleProject project)
   {
      return (pick(method_choices(project), [], null,
                   "a combination method of kind nursery (Structure > Combination)"),
              pick(StepEffects.LIST.names(project), ["check", "nursery"], null,
                   "a step effect for the nursery's checks"));
   }

   /// <summary>Adds eggs to the game.</summary>
   public static void enable_eggs(BattleProject project, string role, string counter, string cycles, string step)
   {
      if (eggs(project) is not null)
      {
         throw new DocumentError("the structure states eggs already");
      }

      JsonObject made = new() { ["role"] = role, ["counter"] = counter, [CYCLES] = cycles, [STEP] = step };

      foreach ((string key, object? value) in made)
      {
         check_egg(project, key, (string?)value);
      }

      project.guarded(() => project.data_of(EGGS)[EGGS] = made);
   }

   /// <summary>Takes the eggs out of the game.</summary>
   public static void disable_eggs(BattleProject project)
   {
      if (eggs(project) is null)
      {
         return;
      }

      if (egg_methods(project) is [(string name, _), ..])
      {
         throw new DocumentError($"combination method {JsonText.repr(name)} delivers eggs: change its delivery first");
      }

      project.guarded(() => project.data_of(EGGS).Remove(EGGS));
   }

   /// <summary>Changes a part of the eggs.</summary>
   public static void set_egg(BattleProject project, string key, string? value)
   {
      JsonObject eggs_now = eggs(project) ?? throw new DocumentError("the structure states no eggs");

      if (!EGG_KEYS.Contains(key))
      {
         throw new DocumentError($"eggs: one of {string.Join(", ", EGG_KEYS)} (got {JsonText.repr(key)})");
      }

      value = Given.is_filled(value) ? value.Trim() : null;

      if (value is null && required.Contains(key))
      {
         throw new DocumentError($"eggs {key}: the engine needs it");
      }

      if (key == Given.NAME && value is not null && Checks.length(value) > NurseryCompiler.MAX_EGG_NAME)
      {
         throw new DocumentError($"an egg's name is at most {NurseryCompiler.MAX_EGG_NAME} letters");
      }

      check_egg(project, key, value);
      project.guarded(() => eggs_now.put(
         key, key == Given.NAME && value == NurseryCompiler.DEFAULT_EGG_NAME ? null : value));
   }

   /// <summary>Adds the first nursery.</summary>
   public static void enable(BattleProject project, string method, string check)
   {
      if (find(project) is not null)
      {
         throw new DocumentError("the structure states a nursery already");
      }

      check_value(project, METHOD, method);
      check_value(project, CHECK, check);
      project.guarded(() => project.data_of(ONE)[ONE] = new JsonObject { [METHOD] = method, [CHECK] = check });
   }

   /// <summary>Takes every nursery away.</summary>
   public static void disable(BattleProject project)
   {
      if (all(project).Count > 0)
      {
         project.guarded(() =>
         {
            project.data_of(ONE).Remove(ONE);
            project.data_of(SEVERAL).Remove(SEVERAL);
         });
      }
   }

   /// <summary>A name for one more nursery.</summary>
   public static string new_name(BattleProject project)
   {
      List<string> taken = names(project);
      int number = taken.Count + 1;

      while (taken.Contains($"{DEFAULT_NAME}_{number}"))
      {
         number++;
      }

      return $"{DEFAULT_NAME}_{number}";
   }

   /// <summary>Adds a nursery with a name.</summary>
   public static void add(BattleProject project, string name, string method, string check)
   {
      check_name(project, name, null);
      int most = PlatformLimits.PLATFORMS.Min(one => PlatformLimits.of(one).max_nurseries);

      if (all(project).Count >= most)
      {
         throw new DocumentError($"at most {most} nurseries");
      }

      check_value(project, METHOD, method);
      check_value(project, CHECK, check);
      project.guarded(() => live(project).Add(
         new JsonObject { [Given.NAME] = name, [METHOD] = method, [CHECK] = check }));
   }

   /// <summary>Takes a nursery away.</summary>
   public static void remove(BattleProject project, string name)
   {
      JsonObject one = needed(project, name);
      List<string> found = script_users(project, name);

      if (found.Count > 0)
      {
         throw new DocumentError($"nursery {JsonText.repr(name)} is used by {string.Join(", ", found)}");
      }

      if (all(project).Count == 1)
      {
         disable(project);
         return;
      }

      project.guarded(() => live(project).take(one));
   }

   /// <summary>Renames a nursery; the scripts follow.</summary>
   public static List<string> rename(BattleProject project, string old, string name)
   {
      needed(project, old);
      check_name(project, name, old);
      int at = names(project).IndexOf(old);
      project.guarded(() => ((JsonObject)live(project)[at]!)[Given.NAME] = name);
      return ScriptUses.follow(project, SCRIPT_WORD, STATEMENTS, old, name, null, IN_WORD);
   }

   /// <summary>Exchanges a nursery with a neighbour.</summary>
   public static void move(BattleProject project, string name, int by)
   {
      JsonObject one = needed(project, name);
      int to = names(project).IndexOf(name) + by;

      if (to >= 0 && to < all(project).Count)
      {
         project.guarded(() => live(project).move(one, by));
      }
   }

   /// <summary>Changes a nursery.</summary>
   public static void set(BattleProject project, string key, object? value, string? name = null)
   {
      JsonObject one = needed(project, name);
      check_value(project, key, value);
      object? written = value_keys.Contains(key) && value is string text
         ? Given.is_filled(text) ? new JsonObject { [VALUE] = text.Trim() } : true : value;
      bool is_usual = value_keys.Contains(key) ? written is false
         : key == SCALE && written is (long)NurseryCompiler.DEFAULT_ODDS_SCALE;
      project.guarded(() => one.put(key, is_usual ? null : written));
   }

   /// <summary>The scripts that name a nursery.</summary>
   public static List<string> script_users(BattleProject project, string name)
   {
      return ScriptUses.find(project, new Regex($@"\b{SCRIPT_WORD}\s+({string.Join('|', STATEMENTS)})\b[^;]*\s" +
                                                $@"{IN_WORD}\s+{Regex.Escape(name)}\b"));
   }

   /// <summary>The expressions of the nurseries' gains and fees.</summary>
   public static List<WordHolder> expressions(JsonObject data)
   {
      return (from one in places(data)
              from key in value_keys
              let given = one.holder.child(key)
              where given?.text(VALUE) is not null
              select new WordHolder(given, VALUE, $"{one.place}.{key}", stay)).ToList();
   }

   /// <summary>Follows a role's new name.</summary>
   public static List<string> follow_role(JsonObject data, string old, string? name)
   {
      return follow_eggs(data, egg_roles, old, name);
   }

   /// <summary>Follows a species field's new name.</summary>
   public static List<string> follow_species_field(JsonObject data, string old, string? name)
   {
      return follow_eggs(data, [CYCLES, LOOK], old, name);
   }

   /// <summary>Follows a step effect's new name.</summary>
   public static List<string> follow_step_effect(JsonObject data, string old, string? name)
   {
      return [.. follow_eggs(data, [STEP], old, name), .. follow_each(data, CHECK, old, name)];
   }

   /// <summary>Follows a combination method's new name.</summary>
   public static List<string> follow_method(JsonObject data, string old, string? name)
   {
      return follow_each(data, METHOD, old, name);
   }

   /// <summary>Follows a script's new name.</summary>
   public static List<string> follow_script(JsonObject data, string old, string? name)
   {
      return follow_eggs(data, [SCRIPT], old, name);
   }

   private static List<(string place, JsonObject holder)> places(JsonObject data)
   {
      bool is_several = data.array(SEVERAL) is not null;
      return all(data).Select(one => (is_several ? $"{SEVERAL} {StructureWords.shown(one.get(Given.NAME))}" : ONE, one))
         .ToList();
   }

   private static List<string> follow_eggs(JsonObject data, IEnumerable<string> keys, string old, string? name)
   {
      List<string> found = [];

      foreach (string key in keys)
      {
         data.child(EGGS).follow(key, old, name, $"{EGGS}.{key}", found);
      }

      return found;
   }

   private static List<string> follow_each(JsonObject data, string key, string old, string? name)
   {
      List<string> found = [];
      places(data).ForEach(one => one.holder.follow(key, old, name, $"{one.place}.{key}", found));
      return found;
   }

   private static JsonObject flag_holder(BattleProject project, string system, string name, bool creates)
   {
      JsonObject data = project.data_of(system);

      if (sections.TryGetValue(system, out string? what))
      {
         return data.child(system) ?? (!creates ? []
            : created_sections.Contains(system) ? data.child_or_new(system)
            : throw new DocumentError($"the structure states no {system} section ({what})"));
      }

      return !lists.TryGetValue(system, out string? noun)
         ? throw new DocumentError($"no egg refusal on {JsonText.repr(system)} (systems: " +
                                   $"{string.Join(", ", sections.Keys.Concat(lists.Keys))})")
         : data.named(system, name) ?? throw new DocumentError($"no {noun} {JsonText.repr(name)}");
   }

   private static string pick(List<string> names, string[] hints, string? taken, string what)
   {
      List<string> free = names.Where(name => name != taken).ToList();
      return hints.Select(hint => free.FirstOrDefault(name => name.Contains(hint)))
                  .FirstOrDefault(name => name is not null) ?? free.FirstOrDefault() ??
         throw new DocumentError($"eggs and the nursery need {what}");
   }

   private static void check_egg(BattleProject project, string key, string? value)
   {
      List<string>? names = key switch
      {
         "role" or "counter" => role_choices(project), CYCLES or LOOK => SpeciesFields.names(project),
         STEP => StepEffects.LIST.names(project), SCRIPT => FieldActions.script_names(project), _ => null,
      };

      if (names is not null && value is not null)
      {
         Asked.choice(value, names, $"eggs {key}", "none");
      }
   }

   private static void check_name(BattleProject project, string name, string? current)
   {
      if (Checks.length(name) > NurseryCompiler.MAX_NAME || !Checks.is_identifier(name))
      {
         throw new DocumentError($"a nursery's name: 1 to {NurseryCompiler.MAX_NAME} lower-case letters, digits and " +
                                 $"_ (a letter first)");
      }

      if (name != current && names(project).Contains(name))
      {
         throw new DocumentError($"there is already a nursery {JsonText.repr(name)}");
      }
   }

   private static void check_value(BattleProject project, string key, object? value)
   {
      switch (key)
      {
         case GAIN or FEE when value is not (bool or string):
            throw new DocumentError($"nursery {key}: true, false or an expression (got {JsonText.repr(value)})");
         case SLOTS or SCALE when value is not >= 1L:
            throw new DocumentError($"nursery {key}: a whole number 1 or more (got {JsonText.repr(value)})");
         case METHOD when method_choices(project) is var names && !names.Contains(value as string ?? ""):
            throw new DocumentError("nursery method: one of " +
                                    (names.Count > 0 ? string.Join(", ", names) : "none of kind nursery"));
         case CHECK when StepEffects.LIST.names(project) is var names && !names.Contains(value as string ?? ""):
            throw new DocumentError("nursery check: one of " +
                                    (names.Count > 0 ? string.Join(", ", names) : "no step effects"));
         case GAIN or FEE or SLOTS or SCALE or METHOD or CHECK:
            break;
         default:
            throw new DocumentError($"nursery: one of slots, method, check, odds_scale, gain, fee (got " +
                                    $"{JsonText.repr(key)})");
      }
   }

   private static JsonObject needed(BattleProject project, string? name)
   {
      return find(project, name) ?? throw new DocumentError(
         "the structure states no nursery" + (name is null ? "" : $" {JsonText.repr(name)}"));
   }

   private static JsonArray live(BattleProject project)
   {
      JsonObject data = project.data_of(SEVERAL);

      if (data.array(SEVERAL) is null)
      {
         JsonObject? one = data.child(ONE);
         data.Remove(ONE);

         one?.put_first(Given.NAME, one.get(Given.NAME, DEFAULT_NAME));
         data[SEVERAL] = one is null ? new JsonArray() : new JsonArray([one]);
      }

      return data.array(SEVERAL)!;
   }
}
