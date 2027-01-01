using System.Text.RegularExpressions;
using Jade.Core.Battles.Logic;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Content;

/// <summary>A rule by which a species turns into another.</summary>
internal sealed record TransformRow(int index, string into, string when, List<string>? on, List<string> triggers,
                                    bool takes_item, string? also);

/// <summary>A form of a species; form 0 is the species itself.</summary>
internal sealed record FormRow(int form, string name, bool is_base, List<string> overrides, string? when,
                               List<string>? on);

/// <summary>What a beaten creature gives to a stat.</summary>
internal sealed record YieldRow(string stat, string field, long value, long max, bool is_own);

/// <summary>A rule in a growth preview: whether it listens to the moment, and whether it holds.</summary>
internal sealed record RuleRow(string owner, string when, List<string> on, bool listens, bool holds);

/// <summary>How species change: the rules into others, the forms and the training they give.</summary>
internal static class GrowthEdits
{
   public const string TRANSFORMS = "transforms";
   public const string FORMS = "forms";
   public const string INTO = "into";
   public const string WHEN = "when";
   public const string ON = "on";
   public const string TAKES_ITEM = "takes_item";
   public const string ALSO = "also";
   private const string TRAINING = "training";
   private const string YIELDS = "yields";
   private const string BLOCKED = "blocked";
   private const string SECTION = "transformation";

   private static readonly string[] logic_lists = [FORMS];

   /// <summary>What a form can have of its own.</summary>
   public static readonly IReadOnlyList<string> OVERRIDES = ["types", "base", "passives", "front", "back"];

   public static List<string> form_names(BattleProject project)
   {
      return GrowthCompiler.form_names(project.battle.data.array(BattleKinds.SPECIES));
   }

   public static List<TransformRow> transforms(BattleProject project, string species)
   {
      SpeciesGrowth? compiled = project.compile().battle?.growth_rules.species.FirstOrDefault(
         one => one.name == species);
      return entry(project, species).objects(TRANSFORMS).Select((one, i) => new TransformRow(
         i, StructureWords.shown(one.get(INTO, "")), StructureWords.shown(one.get(WHEN, "")),
         one.array(ON) is null ? null : one.texts(ON),
         triggers_of(compiled is not null && i < compiled.transforms.Count ? compiled.transforms[i].triggers : 0),
         one.get(TAKES_ITEM) is true, one.text(ALSO))).ToList();
   }

   public static List<FormRow> forms(BattleProject project, string species)
   {
      List<FormRow> rows = [];
      int number = 0;

      foreach (JsonObject one in entry(project, species).objects(FORMS))
      {
         string name = StructureWords.shown(one.get(Given.NAME, ""));
         bool is_base = is_own(name);
         rows.Add(new FormRow(is_base ? 0 : ++number, name, is_base, OVERRIDES.Where(one.ContainsKey).ToList(),
                              one.text(WHEN), one.array(ON) is null ? null : one.texts(ON)));
      }

      return rows;
   }

   public static JsonObject form(BattleProject project, string species, string name)
   {
      return entry(project, species).objects(FORMS).ElementAt(form_index(project, species, name));
   }

   public static List<YieldRow> yields(BattleProject project, string species)
   {
      List<FieldValue> values = SpeciesFields.values_of(project, species);
      return (project.data_of(TRAINING).child(TRAINING)?.child(YIELDS) ?? [])
         .Select(one => (stat: one.Key, value: values.FirstOrDefault(v => v.field.name == one.Value as string)))
         .Where(one => one.value is not null)
         .Select(one => new YieldRow(one.stat, one.value!.field.name, one.value.value as long? ?? 0,
                                     one.value.field.max, one.value.is_own))
         .ToList();
   }

   public static void set_yield(BattleProject project, string species, string stat, long? value)
   {
      YieldRow row = yields(project, species).FirstOrDefault(one => one.stat == stat) ?? throw new DocumentError(
         $"the training names no yield for {JsonText.repr(stat)} (Structure > Growth: training yields)");
      SpeciesFields.set_value(project, species, row.field, value);
   }

   public static void add_transform(BattleProject project, string species, string into, string when,
                                    IReadOnlyList<string>? on = null, bool takes_item = false, string? also = null)
   {
      JsonObject one = entry(project, species);
      check_species(project, into, INTO);

      if (also is not null)
      {
         check_species(project, also, ALSO);
      }

      if (!Given.is_filled(when))
      {
         throw new DocumentError("when: the rule's expression (e.g. level >= 16)");
      }

      if (one.objects(TRANSFORMS).Count() >= GrowthCompiler.MAX_TRANSFORMS)
      {
         throw new DocumentError($"at most {GrowthCompiler.MAX_TRANSFORMS} rules per species (the engine's limit)");
      }

      JsonObject rule = new() { [INTO] = into, [WHEN] = when.Trim() };
      rule.put(ON, checked_triggers(on));
      rule.put(TAKES_ITEM, takes_item ? true : null);
      rule.put(ALSO, also);
      project.guarded(() => one.array_or_new(TRANSFORMS).Add(rule));
   }

   public static void remove_transform(BattleProject project, string species, int index)
   {
      JsonObject one = entry(project, species);
      check_transform(one, species, index);
      project.guarded(() => remove_at(one, TRANSFORMS, index));
   }

   public static void move_transform(BattleProject project, string species, int index, int by)
   {
      JsonObject one = entry(project, species);
      check_transform(one, species, index);
      JsonArray rules = one.array(TRANSFORMS)!;
      project.guarded(() => rules.move(rules[index], by));
   }

   public static void set_transform(BattleProject project, string species, int index, string field, object? value)
   {
      JsonObject one = entry(project, species);
      check_transform(one, species, index);

      if (field == INTO || (field == ALSO && value is string { Length: > 0 }))
      {
         check_species(project, value as string, field);
      }

      if (field == WHEN)
      {
         value = Given.is_filled(value as string) ? ((string)value).Trim()
            : throw new DocumentError("when: the rule's expression");
      }

      value = field == ON ? checked_triggers(value as IReadOnlyList<string>) : value is "" or false ? null : value;
      project.guarded(() => ((JsonObject)one.array(TRANSFORMS)![index]!).put(field, value));
   }

   public static void add_form(BattleProject project, string species, string name, string? when = null,
                               IReadOnlyList<string>? on = null, JsonObject? overrides = null)
   {
      JsonObject one = entry(project, species);
      List<string> names = forms(project, species).Select(form => form.name).ToList();

      if (!Given.is_filled(name))
      {
         throw new DocumentError("a form's name is a word");
      }

      name = name.Trim();

      if (names.Any(taken => same(taken, name)))
      {
         throw new DocumentError($"{species} already has a form {JsonText.repr(name)}");
      }

      if (names.Count(taken => !is_own(taken)) >= GrowthCompiler.MAX_FORMS && !is_own(name))
      {
         throw new DocumentError($"at most {GrowthCompiler.MAX_FORMS} forms per species (the engine's limit)");
      }

      JsonObject made = new((overrides ?? []).Prepend(KeyValuePair.Create(Given.NAME, (object?)name)));
      made.put(WHEN, Given.is_filled(when) ? when.Trim() : null);
      made.put(ON, checked_triggers(on));
      project.guarded(() => one.array_or_new(FORMS).Add(made));
   }

   public static void remove_form(BattleProject project, string species, string name)
   {
      int index = form_index(project, species, name);
      JsonObject one = entry(project, species);
      project.guarded(() => remove_at(one, FORMS, index));
   }

   /// <summary>What saved records lose when a form goes, or null.</summary>
   public static string? removal_warning(BattleProject project, string species, string name)
   {
      List<string> numbered = forms(project, species).Where(form => !form.is_base).Select(form => form.name).ToList();
      int at = numbered.IndexOf(name) + 1;

      if (at == 0 || project.data_of(SECTION).child(SECTION)?.text("form_role") is not { Length: > 0 } role)
      {
         return null;
      }

      IEnumerable<string> after = numbered.Index().Skip(at).Select(
         one => $"{JsonText.repr(one.Item)} ({one.Index + 1} -> {one.Index})");
      return $"Saved {species} records keep their form number in the {JsonText.repr(role)} role: number {at} " +
             $"({JsonText.repr(name)}) then names {(at < numbered.Count ? JsonText.repr(numbered[at]) : "no form")}" +
             (at < numbered.Count ? $"; the forms after it move down: {string.Join(", ", after)}" : "");
   }

   public static List<string> form_users(BattleProject project, string name)
   {
      return LogicReferences.follow(project, logic_lists, name);
   }

   /// <returns>How many places of the logic followed.</returns>
   public static int rename_form(BattleProject project, string species, string old, string name)
   {
      int index = form_index(project, species, old);
      name = name.Trim();

      if (is_own(old) || is_own(name))
      {
         throw new DocumentError(
            $"{JsonText.repr(GrowthCompiler.BASE_FORM)} is the species' own form: it is not renamed");
      }

      JsonObject one = entry(project, species);

      if (forms(project, species).Any(form => same(form.name, name)))
      {
         throw new DocumentError($"{species} already has a form {JsonText.repr(name)}");
      }

      List<string> shared = project.battle.data.objects(BattleKinds.SPECIES)
         .Where(other => !ReferenceEquals(other, one) && other.names(FORMS).Contains(old))
         .Select(other => StructureWords.shown(other.get(Given.NAME))).ToList();
      List<string> users = shared.Count > 0 ? form_users(project, old) : [];

      if (users.Count > 0)
      {
         throw new DocumentError(
            $"other species ({string.Join(", ", shared)}) have a form {JsonText.repr(old)} too and the effect logic " +
            $"names it ({string.Join(", ", users)}): rename it in each species and the logic together, or give this " +
            "species' form a name of its own in the logic first");
      }

      int count = 0;
      project.guarded(() =>
      {
         count = shared.Count > 0 ? 0 : LogicReferences.follow(project, logic_lists, old, name, "Rename form").Count;
         ((JsonObject)one.array(FORMS)![index]!)[Given.NAME] = name;
      });
      return count;
   }

   public static void set_form(BattleProject project, string species, string name, string field, object? value)
   {
      JsonObject one = form(project, species, name);
      value = field switch
      {
         ON => checked_triggers(value as IReadOnlyList<string>),
         WHEN => Given.is_filled(value as string) ? ((string)value).Trim() : null,
         _ => JsonValues.copy(value),
      };
      project.guarded(() =>
      {
         one.put(field, value);

         if (field == WHEN && value is null)
         {
            one.Remove(ON); // A form without a rule has no moments.
         }
      });
   }

   /// <summary>What a creature becomes at a moment, with every rule that could decide it.</summary>
   public static (GrowthChange? change, List<RuleRow> rules) preview(
      BattleProject project, string species, JsonObject roles, string trigger, string? item = null,
      JsonObject? context = null)
   {
      BattleInfo battle = project.compiled_or_throw();
      GrowthInfo growth = battle.growth_rules;
      Asked.choice(trigger, GrowthCompiler.TRIGGERS, "trigger");

      if (item is not null && !battle.names["items"].Contains(item))
      {
         throw new DocumentError($"no item {JsonText.repr(item)}");
      }

      SpeciesGrowth own = growth.species.FirstOrDefault(one => one.name == species) ??
                          throw new DocumentError($"no species {JsonText.repr(species)}");
      check_context(growth.transformation.contexts, context ?? []);
      JsonObject record = new() { ["species"] = species, ["level"] = 1L };

      foreach ((string role, object? value) in roles)
      {
         record[role] = value;
      }

      Dictionary<string, long> values = GrowthValues.of(battle, record, trigger, item, context);
      int bit = 1 << Checks.position(GrowthCompiler.TRIGGERS, trigger);
      List<(int rule, int triggers)> rules =
      [
         .. growth.blocked is int blocked ? [(blocked, growth.rules[blocked].triggers)] : Array.Empty<(int, int)>(),
         .. own.transforms.Select(one => (one.rule, one.triggers)),
         .. own.forms.Where(one => one.rule is not null).Select(one => (one.rule!.Value, one.triggers)),
         .. own.base_rule is int own_rule ? [(own_rule, own.base_triggers)] : Array.Empty<(int, int)>(),
      ];
      return (GrowthValues.change_of(battle, record, trigger, item, context), rules.Select(one =>
      {
         GrowthRule rule = growth.rules[one.rule];
         return new RuleRow(rule.owner, rule.expr, triggers_of(rule.triggers), (one.triggers & bit) != 0,
                            rule.holds(values));
      }).ToList());
   }

   /// <summary>The training after beating a foe.</summary>
   public static List<long> trained(BattleProject project, string foe, long level, IReadOnlyList<long>? training = null)
   {
      BattleInfo battle = project.compiled_or_throw();

      if (battle.growth_rules.training is null)
      {
         throw new DocumentError("the structure has no training (Structure > Growth)");
      }

      if (!battle.species_names.Contains(foe))
      {
         throw new DocumentError($"no species {JsonText.repr(foe)}");
      }

      training ??= battle.stats.Select(_ => 0L).ToList();

      if (training.Count != battle.stats.Count)
      {
         throw new DocumentError(
            $"one training value per stat ({string.Join(' ', battle.stats.Select(stat => stat.name))})");
      }

      LevelRules.check(project, level);
      return GrowthValues.trained(battle, training, foe, level);
   }

   /// <summary>Lets the rules into a species follow its new name.</summary>
   public static void follow_species(JsonObject data, string old, string? name, List<string> found)
   {
      each_rule(data, TRANSFORMS, (label, rule, i) =>
      {
         rule.follow(INTO, old, name, $"{label} transforms[{i}].{INTO}", found);
         rule.follow(ALSO, old, name, $"{label} transforms[{i}].{ALSO}", found);
      });
   }

   /// <summary>Lets conditions that name an item follow its new name.</summary>
   public static void follow_item(JsonObject data, string old, string? name, List<string> found)
   {
      Regex word = new($@"(?<![A-Za-z0-9_.])((?:item\.)?){Regex.Escape(item_word(old))}(?![A-Za-z0-9_])");
      each_rule(data, TRANSFORMS, (label, rule, i) => fix(rule, WHEN, $"{label} transforms[{i}].when"));
      each_rule(data, FORMS, (label, form, _) =>
                   fix(form, WHEN, $"{label} form {StructureWords.shown(form.get(Given.NAME))} when"));
      fix(data.child(SECTION), BLOCKED, "transformation.blocked");

      void fix(JsonObject? holder, string key, string label)
      {
         if (holder?.text(key) is string text && word.IsMatch(text))
         {
            found.Add(label);

            if (name is not null)
            {
               holder[key] = word.Replace(text, match => match.Groups[1].Value + item_word(name));
            }
         }
      }
   }

   private static string item_word(string name) => Checks.ident(name).ToLowerInvariant();

   private static void each_rule(JsonObject data, string key, Action<string, JsonObject, int> visit)
   {
      foreach (JsonObject species in data.objects(BattleKinds.SPECIES))
      {
         foreach ((int i, JsonObject one) in species.objects(key).Index())
         {
            visit($"species {StructureWords.shown(species.get(Given.NAME))}", one, i);
         }
      }
   }

   private static JsonObject entry(BattleProject project, string species)
   {
      return BattleEntries.entry(project, BattleKinds.SPECIES, species);
   }

   private static bool same(string a, string b) => a.Equals(b, StringComparison.OrdinalIgnoreCase);

   private static bool is_own(string name) => same(name, GrowthCompiler.BASE_FORM);

   private static List<string> triggers_of(int bits)
   {
      return GrowthCompiler.TRIGGERS.Where((_, i) => ((bits >> i) & 1) != 0).ToList();
   }

   private static void remove_at(JsonObject one, string key, int index)
   {
      JsonArray list = one.array(key)!;
      list.RemoveAt(index);

      if (list.Count == 0)
      {
         one.Remove(key);
      }
   }

   private static void check_context(IReadOnlyList<ContextValue> known, JsonObject given)
   {
      foreach ((string name, object? value) in given)
      {
         ContextValue one = known.FirstOrDefault(one => one.name == name) ?? throw new DocumentError(
            $"no context value {JsonText.repr(name)} (Structure > Growth: " +
            $"{Checks.listed(known.Select(one => one.name))})");

         if (value is string word && !one.values.Contains(word))
         {
            throw new DocumentError(
               $"{name}: one of {string.Join(", ", one.values)} (got {JsonText.repr(value)})");
         }
      }
   }

   private static void check_species(BattleProject project, string? name, string what)
   {
      if (name is null || !project.names(BattleKinds.SPECIES).Contains(name))
      {
         throw new DocumentError($"{what}: a species of the battle (got {JsonText.repr(name)})");
      }
   }

   private static void check_transform(JsonObject one, string species, int index)
   {
      int count = one.objects(TRANSFORMS).Count();

      if (index < 0 || index >= count)
      {
         throw new DocumentError($"{species} has {count} rule(s): no rule {index}");
      }
   }

   private static int form_index(BattleProject project, string species, string name)
   {
      List<string> names = forms(project, species).Select(form => form.name.ToLowerInvariant()).ToList();
      int at = names.IndexOf(name.ToLowerInvariant());
      return at >= 0 ? at : throw new DocumentError(
         $"{species} has no form {JsonText.repr(name)} (forms: {Checks.listed(names)})");
   }

   private static JsonArray? checked_triggers(IReadOnlyList<string>? on)
   {
      if (on is null || on.Count == 0)
      {
         return null;
      }

      return on.All(GrowthCompiler.TRIGGERS.Contains) ? new JsonArray(on.Distinct()) : throw new DocumentError(
         $"on: triggers among {string.Join(", ", GrowthCompiler.TRIGGERS)} (got {JsonText.repr(new JsonArray(on))})");
   }
}
