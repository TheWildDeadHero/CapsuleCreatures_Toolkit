using Jade.Core.Battles.Logic;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One resource as the Resources page shows it.</summary>
internal sealed record ResourceRow(int index, string name, string label, string? scope, string? stat,
                                   string? base_field,
                                   string? max, string? raises, string? persist, string empty, object? regen,
                                   int payers)
{
   public bool is_of_moves => scope == ResourceInfo.MOVE;
}

/// <summary>What one move pays of a resource.</summary>
internal sealed record CostRow(string resource, string? scope, object? amount, bool is_default, bool is_fallback);

/// <summary>The resources battlers and moves draw on, and what the moves cost.</summary>
internal static class Resources
{
   public const string KEY = "resources";
   public const string BATTLER = "battler";
   public const string MOVE = ResourceInfo.MOVE;
   public const string FAINT = ResourceInfo.FAINT;
   public const string NO_EMPTY = "none";
   public const string COST = "cost";
   public const string LABEL = "label";
   public const string STAT = "stat";
   public const string BASE = "base";
   public const string MAX = "max";
   public const string RAISES = "raises";
   public const string PERSIST = "persist";
   public const string EMPTY = "empty";
   public const string REGEN = "regen";
   public const long LOWEST_REGEN = -Checks.I16_MAX - 1;
   public const long HIGHEST_REGEN = Checks.I16_MAX;
   private const string SCOPE = "scope";
   private const string MOVES = BattleKinds.MOVES;
   private const string FORMS = "transformation";

   private static readonly string[] logic_lists = [KEY];
   private static readonly string[] move_only = [BASE, MAX, RAISES];

   private static readonly string[] key_order =
   [
      Given.NAME, LABEL, SCOPE, STAT, BASE, MAX, RAISES, PERSIST, EMPTY, REGEN,
   ];

   public static List<string> names(BattleProject project, string? scope = null)
   {
      return listed(project).Where(one => scope is null || one.text(SCOPE) == scope)
                            .Select(one => one.text(Given.NAME)).OfType<string>().ToList();
   }

   public static JsonObject entry(BattleProject project, string name)
   {
      return listed(project).FirstOrDefault(one => one.text(Given.NAME) == name) ?? throw new DocumentError(
         $"no resource {JsonText.repr(name)} (resources: {NamedList.or_none(names(project))})");
   }

   public static List<string> persist_roles(BattleProject project)
   {
      return listed(project).Select(one => one.text(PERSIST)).OfType<string>().ToList();
   }

   /// <summary>The resources a record role belongs to.</summary>
   public static List<string> of_role(BattleProject project, string role)
   {
      return (from one in listed(project)
              from key in new[] { PERSIST, RAISES }
              where one.text(key) == role
              select $"resource {StructureWords.shown(one.get(Given.NAME))} {key}").ToList();
   }

   public static void rename_role(BattleProject project, string old, string name)
   {
      foreach (JsonObject one in listed(project))
      {
         one.follow(PERSIST, old, name, "", []);
         one.follow(RAISES, old, name, "", []);
      }
   }

   public static List<ResourceRow> rows(BattleProject project)
   {
      List<JsonObject> costs = moves(project).Select(move => cost_of(project, move)).ToList();
      return listed(project).Select((one, i) =>
      {
         string name = one.text(Given.NAME) ?? "";
         return new ResourceRow(i, name, one.text(LABEL) ?? name, one.text(SCOPE), one.text(STAT), one.text(BASE),
                                one.text(MAX), one.text(RAISES), one.text(PERSIST), one.text(EMPTY) ?? NO_EMPTY,
                                one.get(REGEN), costs.Count(cost => cost.ContainsKey(name)));
      }).ToList();
   }

   /// <summary>The most resources of a scope on the given platforms.</summary>
   public static int most(string scope, IReadOnlyList<string>? targets = null)
   {
      return Targets.least(targets, limits => scope == MOVE ? limits.max_move_resources
                              : limits.max_battler_resources);
   }

   /// <summary>Checks the resources by themselves, as the compiler does.</summary>
   public static void compile(BattleProject project)
   {
      const string WHERE = "structure";
      compile(project, WHERE);
   }

   /// <summary>The ruleset's formulas of two arguments, which maxima, costs and regeneration name.</summary>
   public static List<string> formula_choices(BattleProject project)
   {
      return Formulas.named(project).Where(name => Formulas.arguments_of(project, name)?.Count == 2).ToList();
   }

   /// <summary>The record roles that can hold a pool.</summary>
   public static List<string> role_choices(BattleProject project, string? scope, string? current = null)
   {
      long count = scope == MOVE ? Record.move_slots(project) : 1;
      long bits = scope == MOVE ? 8 : 16;
      HashSet<string?> taken = listed(project).Where(one => one.text(Given.NAME) != current)
         .SelectMany(one => new[] { one.text(PERSIST), one.text(RAISES) })
         .Append(project.data_of(FORMS).child(FORMS)?.text(Transformation.FORM_ROLE)).ToHashSet();
      return Record.rows(project).Where(row => !row.is_unknown && row.count == count && row.width <= bits &&
                                               !taken.Contains(row.name) &&
                                               (row.is_custom || ResourceCompiler.ENGINE_STORAGE_ROLES
                                                                                 .GetValueOrDefault(row.name) == scope))
                   .Select(row => row.name).ToList();
   }

   public static void add(BattleProject project, string name, string scope, string? label = null, string? stat = null,
                          string? base_field = null, int? at = null)
   {
      name = check_name(project, name, null);
      check_scope(scope);
      IReadOnlyList<string> targets = project.targets();

      if (names(project, scope).Count >= most(scope, targets))
      {
         throw new DocumentError($"at most {most(scope, targets)} {scope} resources on {string.Join(", ", targets)}");
      }

      JsonObject one = new()
      {
         [Given.NAME] = name, [LABEL] = Given.is_filled(label) ? label.Trim() : name, [SCOPE] = scope,
      };

      if (scope == BATTLER)
      {
         stat ??= free_stat(project);
         one[STAT] = stat is not null && Stats.names(project).Contains(stat) ? stat : throw new DocumentError(
            $"a battler resource's maximum is a stat ({string.Join(", ", Stats.names(project))}); got " +
            $"{JsonText.repr(stat)} (add the stat on the Stats page first)");
      }
      else
      {
         one[BASE] = check_base(project, base_field ?? name, null);
      }

      guarded(project, () =>
      {
         project.data_of(KEY).array_or_new(KEY).insert(one, at);

         if (scope == MOVE)
         {
            set_bases(project, (string)one[BASE]!, null);
         }
      });
   }

   public static void remove(BattleProject project, string name)
   {
      JsonObject one = entry(project, name);

      if (one.text(EMPTY) == FAINT)
      {
         throw new DocumentError($"{name} is the faint resource (hit points): every battle needs it");
      }

      List<string> users = [.. payers(project, name), .. LogicReferences.users(project, KEY, name)];

      if (users.Count > 0)
      {
         throw new DocumentError($"resource {JsonText.repr(name)} is still used by: " +
                                 string.Join(", ", users.Take(Given.SHOWN_USERS)));
      }

      string? before = project.ruleset_problem();
      guarded(project, () =>
      {
         if (one.text(SCOPE) == MOVE && one.text(BASE) is string field)
         {
            moves(project).ForEach(move => move.Remove(field));
         }

         project.data_of(KEY).array(KEY)!.take(one);
      });
      project.check_ruleset_kept($"resource {JsonText.repr(name)}", before);
   }

   public static void move(BattleProject project, string name, int by)
   {
      JsonArray list = project.data_of(KEY).array_or_new(KEY);
      JsonObject one = entry(project, name);
      int to = list.position_of(one) + by;

      if (to >= 0 && to < list.Count)
      {
         guarded(project, () => list.move(one, by));
      }
   }

   /// <returns>How many places followed.</returns>
   public static int rename(BattleProject project, string old, string name)
   {
      JsonObject one = entry(project, old);
      name = check_name(project, name, old);

      if (name == old)
      {
         return 0;
      }

      bool follows_base = one.text(SCOPE) == MOVE && one.text(BASE) == old;

      if (follows_base)
      {
         check_base(project, name, old);
      }

      List<JsonObject> costs = moves(project).Select(move => move.child(COST)).OfType<JsonObject>()
                                             .Where(cost => cost.ContainsKey(old)).ToList();
      int count = costs.Count;
      guarded(project, () =>
      {
         one[Given.NAME] = name;
         costs.ForEach(cost => cost.rename_key(old, name));

         if (follows_base)
         {
            one[BASE] = name;
            set_bases(project, name, old, false);
         }

         count += LogicReferences.per_owner(
            LogicReferences.follow(project, logic_lists, old, name, "Rename resource")).Count;
      });
      return count + (follows_base ? moves(project).Count(move => move.ContainsKey(name)) : 0);
   }

   public static void set_scope(BattleProject project, string name, string scope)
   {
      JsonObject one = entry(project, name);
      check_scope(scope);

      if (one.text(SCOPE) == scope)
      {
         return;
      }

      if (one.text(EMPTY) == FAINT)
      {
         throw new DocumentError($"{name} is the faint resource: it is a battler resource");
      }

      if (names(project, scope).Count >= most(scope))
      {
         throw new DocumentError($"at most {most(scope)} {scope} resources");
      }

      string? stat = scope != BATTLER ? null : free_stat(project) ?? throw new DocumentError(
         "every stat is another resource's maximum (or the pool stat): add a stat first");
      string? field = scope == MOVE ? check_base(project, name, name) : null;
      guarded(project, () =>
      {
         string? old_base = one.text(BASE);

         foreach (string key in new[] { STAT, BASE, MAX, RAISES, PERSIST })
         {
            one.Remove(key);
         }

         one[SCOPE] = scope;
         one.put(STAT, stat);
         one.put(BASE, field);

         if (field is not null)
         {
            set_bases(project, field, null);
         }
         else if (old_base is not null)
         {
            moves(project).ForEach(move => move.Remove(old_base));
         }

         put_in_order(one);
      });
   }

   public static void set(BattleProject project, string name, string key, object? value)
   {
      JsonObject one = entry(project, name);
      string? scope = one.text(SCOPE);

      if (value is not null && (key == STAT ? scope != BATTLER : move_only.Contains(key) && scope != MOVE))
      {
         throw new DocumentError($"only a {(key == STAT ? BATTLER : MOVE)} resource has a {key}");
      }

      Action? after = null;

      switch (key)
      {
         case LABEL:
            value = value is null ? null : Given.is_filled(value as string) ? ((string)value).Trim()
               : throw new DocumentError("label: a non-empty text");
            value = value as string == name ? null : value;
            break;
         case STAT:
            check_stat(project, one, name, value as string);
            break;
         case BASE:
            string field = check_base(project, value as string ??
                                      throw new DocumentError("a move resource always reads a base field"), name);
            string? old = one.text(BASE);
            value = field;
            after = () => set_bases(project, field, old);
            break;
         case MAX when value is null:
            if (one.get(RAISES) is not null)
            {
               throw new DocumentError($"{name}'s raises change its max formula: take the raises off first");
            }

            break;
         case MAX:
            check_formula(project, value as string, MAX);
            break;
         case RAISES or PERSIST when value is not null:
            check_role(project, one, key, value as string);
            break;
         case EMPTY:
            after = check_empty(project, one, value as string ?? NO_EMPTY);
            value = value as string == NO_EMPTY ? null : value;
            break;
         case REGEN when value is not null:
            value = check_amount(project, value, REGEN, LOWEST_REGEN, HIGHEST_REGEN);
            after = () => Turn.need_phase(project, REGEN);
            break;
      }

      guarded(project, () =>
      {
         one.put(key, value);
         put_in_order(one);
         after?.Invoke();
      });
   }

   /// <summary>The cost a move pays: its own, or one of every move resource.</summary>
   public static JsonObject cost_of(BattleProject project, JsonObject move)
   {
      JsonObject given = move.child(COST) ?? default_cost(project);
      return new JsonObject(names(project).Where(name => given.get(name) is not (null or 0L))
                                          .Select(name => KeyValuePair.Create(name, given[name])));
   }

   public static string? fallback_move(BattleProject project)
   {
      return project.data_of("rules").child("rules")?.text("fallback_move");
   }

   public static List<CostRow> cost_rows(BattleProject project, string move)
   {
      JsonObject? stated = BattleEntries.entry(project, MOVES, move).child(COST);
      JsonObject given = stated ?? default_cost(project);
      bool is_fallback = move == fallback_move(project);
      return listed(project).Select(one => new CostRow(
         one.text(Given.NAME) ?? "", one.text(SCOPE),
         is_fallback ? 0L : given.get(one.text(Given.NAME) ?? "", 0L), stated is null, is_fallback)).ToList();
   }

   /// <summary>Sets what a move pays: an amount, a formula's name, or nothing for the default.</summary>
   public static void set_cost(BattleProject project, string move, string resource, object? amount)
   {
      JsonObject given = BattleEntries.entry(project, MOVES, move);
      JsonObject one = entry(project, resource);
      bool of_moves = one.text(SCOPE) == MOVE;

      if (move == fallback_move(project))
      {
         throw new DocumentError($"{move} is rules.fallback_move: it pays nothing, so it states no cost");
      }

      amount = amount is null ? of_moves ? (long)ResourceCompiler.DEFAULT_COST : 0L
         : check_amount(project, amount, COST, 0, of_moves ? Checks.U8_MAX : Checks.U16_MAX);

      if (one.text(EMPTY) == FAINT && amount is long number && highest(project, resource) is long top && number >= top)
      {
         throw new DocumentError($"a {resource} cost must stay below the most {resource} ({top}): paying never " +
                                 $"faints the user");
      }

      JsonObject cost = JsonValues.copy_object(given.child(COST) ?? default_cost(project));
      cost[resource] = amount;
      guarded(project, () =>
      {
         List<string> known = names(project);
         JsonObject written = new(known.Where(name => cost.get(name) is not (null or 0L))
                                       .Select(name => KeyValuePair.Create(name, cost[name])));

         // What names no resource stays: the compiler reports it.
         foreach ((string name, object? value) in cost.Where(other => !known.Contains(other.Key)))
         {
            written[name] = value;
         }

         given.put(COST, is_same(written, default_cost(project)) ? null : written);
      });
   }

   public static void reset_cost(BattleProject project, string move)
   {
      BattleEntries.entry(project, MOVES, move).Remove(COST);
   }

   /// <summary>A move's base value of every move resource.</summary>
   public static List<(string resource, string field, object? value)> base_rows(BattleProject project, string move)
   {
      JsonObject given = BattleEntries.entry(project, MOVES, move);
      return listed(project).Where(one => one.text(SCOPE) == MOVE && one.text(BASE) is not null)
         .Select(one => (one.text(Given.NAME) ?? "", one.text(BASE)!, given.get(one.text(BASE)!))).ToList();
   }

   /// <summary>How many formulas the resources and the costs use.</summary>
   public static int formula_count(BattleProject project)
   {
      return listed(project).SelectMany(one => new[] { one.text(MAX), one.text(REGEN) })
         .Concat(moves(project).SelectMany(move => (move.child(COST) ?? []).Values).Select(value => value as string))
         .OfType<string>().Distinct().Count();
   }

   /// <summary>The highest value a resource can have, once the data compiles.</summary>
   public static long? highest(BattleProject project, string name)
   {
      BattleInfo? battle = project.compile().battle;
      ResourceInfo? made = battle?.resources.FirstOrDefault(one => one.name == name);
      return made is null || battle is null ? null
         : new ResourceChecks(battle.resources, battle.moves, battle.ruleset, battle.ruleset_name,
                              battle.layout, battle.rules, battle.stats).cap(made);
   }

   private static List<JsonObject> listed(BattleProject project) => [.. project.data_of(KEY).objects(KEY)];

   private static List<JsonObject> moves(BattleProject project) => [.. project.data_of(MOVES).objects(MOVES)];

   private static List<string> payers(BattleProject project, string name)
   {
      return moves(project).Where(move => move.child(COST)?.ContainsKey(name) == true)
                           .Select(move => $"move {StructureWords.shown(move.get(Given.NAME))}").ToList();
   }

   private static JsonObject default_cost(BattleProject project)
   {
      return new JsonObject(names(project, MOVE).Select(
                               name => KeyValuePair.Create(name, (object?)(long)ResourceCompiler.DEFAULT_COST)));
   }

   private static bool is_same(JsonObject one, JsonObject other)
   {
      return one.Count == other.Count && one.All(pair => other.ContainsKey(pair.Key) &&
                                                         JsonValues.same(pair.Value, other[pair.Key]));
   }

   private static List<ResourceInfo> compile(BattleProject project, string where)
   {
      JsonObject data = (JsonObject)Manifests.strip(project.merged())!;
      string rules = Path.GetFileName(project.ruleset.path);
      Ruleset ruleset = GenerationScope.of(project).ruleset;
      BattleTexts texts = project.texts();
      List<StatInfo> stats = StatCompiler.compile_stats(data.get(Stats.KEY), ruleset, rules,
                                                        new PlatformLimits().max_stats,
                                                        where, texts);
      RecordLayout layout = Record.compile(project) is (RecordLayout made, _) ? made
         : throw new ManifestError($"the record layout does not compile: {Record.compile(project).problem}");
      IReadOnlyList<string> targets = project.targets();
      PlatformLimits limits = new()
      {
         max_move_resources = most(MOVE, targets), max_battler_resources = most(BATTLER, targets),
      };
      return new ResourceCompiler(ruleset, rules).compile(data.get(KEY), stats, layout,
                                                          TurnCompiler.compile_turn(data.get(Turn.KEY), where), limits,
                                                          where, texts);
   }

   private static void guarded(BattleProject project, Action change)
   {
      project.guarded(change, () => compile(project));
   }

   private static string? free_stat(BattleProject project)
   {
      List<string?> used = [.. listed(project).Select(one => one.text(STAT)), Stats.pool_stat(project)];
      return Stats.names(project).FirstOrDefault(name => !used.Contains(name));
   }

   // Every move gives the base; a former field's values move over, in place.
   private static void set_bases(BattleProject project, string field, string? old, bool fills = true)
   {
      foreach (JsonObject move in moves(project))
      {
         if (old is not null && move.ContainsKey(old))
         {
            move.rename_key(old, field);
         }
         else if (fills && !move.ContainsKey(field))
         {
            move[field] = BattleKinds.NEW_RESOURCE_BASE;
         }
      }
   }

   private static void put_in_order(JsonObject one)
   {
      foreach (string key in key_order.Reverse().Where(one.ContainsKey))
      {
         one.put_first(key, one[key]);
      }
   }

   private static string check_name(BattleProject project, string name, string? current)
   {
      string given = name.Trim();
      return !Checks.is_identifier(given)
         ? throw new DocumentError($"a resource name is a lower-case identifier (got {JsonText.repr(given)})")
         : given != current && names(project).Contains(given)
            ? throw new DocumentError($"there is already a resource {JsonText.repr(given)}") : given;
   }

   private static string check_base(BattleProject project, string field, string? current)
   {
      field = field.Trim();

      if (!Checks.is_identifier(field) || ResourceCompiler.MOVE_FIELDS.Contains(field) || field == Given.EDITOR)
      {
         throw new DocumentError(
            "a base is a move field: a lower-case identifier that is none of the move's own fields (" +
            string.Join(", ", ResourceCompiler.MOVE_FIELDS.Where(one => one != Given.EDITOR)
                                              .Order(StringComparer.Ordinal)) + $"); got {JsonText.repr(field)}");
      }

      return listed(project).FirstOrDefault(one => one.text(BASE) == field && one.text(Given.NAME) != current)
                ?.get(Given.NAME) is object other
         ? throw new DocumentError($"the resource {JsonText.repr(other)} reads the move field {JsonText.repr(field)} " +
                                   "already") : field;
   }

   private static void check_stat(BattleProject project, JsonObject one, string name, string? stat)
   {
      List<string> stats = Stats.names(project);

      if (stat is null || !stats.Contains(stat))
      {
         throw new DocumentError($"stat: one of {string.Join(", ", stats)}");
      }

      string? pool = Stats.pool_stat(project);

      if (one.text(EMPTY) == FAINT && stat != pool)
      {
         throw new DocumentError($"{name} is the faint resource: its maximum is the pool stat ({pool})");
      }
   }

   private static string check_formula(BattleProject project, string? name, string use)
   {
      List<string> choices = formula_choices(project);
      return name is not null && choices.Contains(name) ? name : throw new DocumentError(
         $"a {use} formula is a named formula of the ruleset with \"args\" " +
         $"({string.Join(", ", ResourceCompiler.FORMULA_ARGUMENTS[use])}); named formulas of two args: " +
         NamedList.or_none(choices));
   }

   private static object check_amount(BattleProject project, object value, string use, long low, long high)
   {
      if (value is string text)
      {
         if (!long.TryParse(text.Trim(), out long parsed))
         {
            return check_formula(project, text.Trim(), use);
         }

         value = parsed;
      }

      return value is long number && number >= low && number <= high ? number : throw new DocumentError(
         $"a {use} amount is a whole number from {low} to {high} or a named formula (got {JsonText.repr(value)})");
   }

   private static void check_role(BattleProject project, JsonObject one, string key, string? role)
   {
      string? name = one.text(Given.NAME);

      if (key == RAISES && one.get(MAX) is null)
      {
         throw new DocumentError("raises only change a max formula of (" +
                                 $"{string.Join(", ", ResourceCompiler.FORMULA_ARGUMENTS[MAX])}): give {name} a max " +
                                 "formula first");
      }

      List<string> choices = role_choices(project, one.text(SCOPE), name);

      if (role is null || !choices.Contains(role))
      {
         throw new DocumentError($"{key}: a record role of the layout fitting a {one.text(SCOPE)} pool and no other " +
                                 "resource's (" + Checks.listed(choices, "none: add one on the Record page") + ")");
      }

      if (key == PERSIST && Generation.fillers(project, role).Count > 0)
      {
         throw new DocumentError($"the generation list sets {JsonText.repr(role)}; a persisted pool's role is filled " +
                                 "by the engine (remove those entries on the Progression page first)");
      }
   }

   // Only one resource faints: the former one stops.
   private static Action? check_empty(BattleProject project, JsonObject one, string value)
   {
      if (!ResourceInfo.EMPTY_RULES.Contains(value))
      {
         throw new DocumentError($"empty: one of {string.Join(", ", ResourceInfo.EMPTY_RULES)}");
      }

      string? pool = Stats.pool_stat(project);

      if (value == FAINT && (one.text(SCOPE) != BATTLER || one.text(STAT) != pool))
      {
         throw new DocumentError($"only a battler resource on the pool stat ({pool}) faints its battler");
      }

      if (value != FAINT && one.text(EMPTY) == FAINT)
      {
         throw new DocumentError($"{one.text(Given.NAME)} is the faint resource: make another resource the faint one " +
                                 "instead");
      }

      JsonObject? former = listed(project).FirstOrDefault(other => other.text(EMPTY) == FAINT);
      return value == FAINT && former is not null && !ReferenceEquals(former, one) ? () => former.Remove(EMPTY) : null;
   }

   private static void check_scope(string scope)
   {
      if (!ResourceInfo.SCOPES.Contains(scope))
      {
         throw new DocumentError(
            $"a resource's scope is one of {string.Join(", ", ResourceInfo.SCOPES)} (got {JsonText.repr(scope)})");
      }
   }
}
