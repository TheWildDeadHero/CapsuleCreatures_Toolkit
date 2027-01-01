using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One entry of the generation list as the Progression page shows it.</summary>
internal sealed record GenerationRow(int index, string? role, string? way, object? low, object? high, string? order,
                                     bool is_wide, object? value, string? expression, JsonArray? range, string? kind,
                                     int elements, int draws, bool is_species, int? first, string? problem);

/// <summary>What compiling a generation list needs besides the list.</summary>
internal sealed record GenerationScope(RecordLayout? layout, Ruleset ruleset, RulesInfo rules, int traits,
                                       List<string> filled, List<SpeciesField> fields)
{
   private const string WHERE = "battle";
   private const string NO_LAYOUT = "the record layout does not compile (see the Record page)";

   public static GenerationScope of(BattleProject project)
   {
      JsonObject? given = project.data_of("rules").child("rules");
      return new GenerationScope(
         Record.compile(project).layout, ruleset_of(project), new RulesInfo
         {
            stat_cap = (int)(given?.integer("stat_cap", Checks.U16_MAX) ?? Checks.U16_MAX),
            level_max = (int)(given?.integer("level_max", RulesCompiler.DEFAULT_LEVEL_MAX) ??
                              RulesCompiler.DEFAULT_LEVEL_MAX),
            rank_max = 0, self_hit_power = 0, self_hit_category = 0, fallback_move = 0,
         }, project.data_of("traits").array("traits")?.Count ?? 0, Resources.persist_roles(project),
         fields_of(project).fields);
   }

   public static (List<SpeciesField> fields, string? problem) fields_of(BattleProject project)
   {
      const string FIELDS = "species_fields";

      try
      {
         return (SpeciesCompiler.compile_fields(project.data_of(FIELDS).get(FIELDS), WHERE), null);
      }
      catch (ManifestError error)
      {
         return ([], error.Message);
      }
   }

   public (List<GenerationEntry> entries, string? problem) compile(object? list, RecordLayout? with = null)
   {
      if ((with ?? layout) is not RecordLayout held)
      {
         return ([], NO_LAYOUT);
      }

      try
      {
         return (GenerationCompiler.compile(Manifests.strip(list), held, ruleset, rules, traits, WHERE, filled, fields),
                 null);
      }
      catch (ManifestError error)
      {
         return ([], error.Message);
      }
   }

   /// <summary>Compiles one entry by itself.</summary>
   public (GenerationEntry? entry, string? problem) compile_entry(object? entry)
   {
      const string LIST = Generation.KEY;
      string? role = (entry as JsonObject)?.text(Generation.ROLE);
      RecordLayout? alone = layout is null ? null
         : layout with { unstored = layout.unstored.Where(one => one.name == role).ToList() };
      (List<GenerationEntry> entries, string? problem) = compile(new JsonArray([entry]), alone);
      return (entries.FirstOrDefault(), problem?.Replace($"{LIST}[0]", LIST, StringComparison.Ordinal));
   }

   // A ruleset that does not compile is reported by the battle's own compile.
   private static Ruleset ruleset_of(BattleProject project)
   {
      try
      {
         return RulesetCompiler.load(Manifests.strip(project.ruleset.data), Path.GetFileName(project.ruleset.path));
      }
      catch (ManifestError)
      {
         return new Ruleset
         {
            constants = new Dictionary<string, long>(), inputs = new Dictionary<string, Bounds>(), formulas = [],
            stat_formulas = [], points = [], pipelines = [],
         };
      }
   }
}

/// <summary>How new creatures learn, gain experience and are generated.</summary>
internal static partial class Generation
{
   public const string KEY = "generation";
   public const string LEARN = "learn";
   public const string EXPERIENCE = "exp_policy";
   public const string ROLE = "role";
   public const string RANDOM = "random_range";
   public const string CONSTANT = "constant";
   public const string DERIVED = GenerationCompiler.DERIVED;
   public const string RANGE = "range";
   public const string ORDER = "order";
   public const string MAX = "max";
   public const string LAST = "last";
   private const string WHERE = "battle";

   /// <summary>The ways an entry fills its role.</summary>
   public static readonly IReadOnlyList<string> WAYS = [RANDOM, CONSTANT, DERIVED];

   /// <summary>Every setting of the two policies with its words.</summary>
   public static readonly OrderedDictionary<string, IReadOnlyList<string>> CHOICES = new()
   {
      [$"{LEARN}.on_full"] = ProgressCompiler.LEARN_ON_FULL,
      [$"{LEARN}.default_moves"] = ProgressCompiler.DEFAULT_MOVE_RULES,
      [$"{EXPERIENCE}.share"] = ProgressCompiler.EXP_SHARES,
      [$"{EXPERIENCE}.receivers"] = ProgressCompiler.EXP_RECEIVERS,
      [$"{EXPERIENCE}.outsider"] = ProgressCompiler.EXP_OUTSIDERS,
   };

   private static readonly Dictionary<string, string> usual_choices = new()
   {
      [$"{LEARN}.on_full"] = "skip", [$"{EXPERIENCE}.receivers"] = "human_side", [$"{EXPERIENCE}.outsider"] = "never",
   };

   private static readonly HashSet<string> wide_kinds = [.. GenerationCompiler.WIDE_ORDERS.Values];

   /// <summary>The word a policy uses, and whether the engine's default gives it.</summary>
   public static (string? value, bool is_default) choice(BattleProject project, string key)
   {
      (string part, string name) = split(key);
      JsonObject? given = project.data_of(part).child(part);
      return given?.ContainsKey(name) == true ? (given.text(name), false)
         : (usual_choices.GetValueOrDefault(key), usual_choices.ContainsKey(key));
   }

   public static void set_choice(BattleProject project, string key, string? value)
   {
      if (!CHOICES.TryGetValue(key, out IReadOnlyList<string>? words))
      {
         throw new DocumentError($"no progression setting {JsonText.repr(key)} ({string.Join(", ", CHOICES.Keys)})");
      }

      if (value is not null && !words.Contains(value))
      {
         throw new DocumentError($"{key}: one of {string.Join(", ", words)}, got {JsonText.repr(value)}");
      }

      if (value is null && !usual_choices.ContainsKey(key))
      {
         throw new DocumentError($"{key} has no engine default: the game states it ({string.Join(", ", words)})");
      }

      (string part, string name) = split(key);
      guarded(project, part, () =>
      {
         JsonObject given = project.data_of(part).child_or_new(part);
         given.put(name, value);

         if (given.Count == 0)
         {
            project.data_of(part).Remove(part);
         }
      });
   }

   /// <summary>What does not compile in one of the three parts.</summary>
   public static string? problem_of(BattleProject project, string part)
   {
      const string NO_LAYOUT = "the record layout does not compile (see the Record page)";
      object? given = project.data_of(part).get(part);

      switch (part)
      {
         case LEARN:
            return Guarded.problem_of(() => ProgressCompiler.compile_learn(given, WHERE));
         case EXPERIENCE:
            return Record.compile(project).layout is RecordLayout layout
               ? Guarded.problem_of(() => ProgressCompiler.compile_experience(given, layout, WHERE)) : NO_LAYOUT;
         default:
            return GenerationScope.of(project).compile(given).problem;
      }
   }

   public static bool is_default(BattleProject project) => project.data_of(KEY).array(KEY) is null;

   public static List<object?> entries(BattleProject project) => project.data_of(KEY).array(KEY) ?? [];

   public static string? way_of(object? entry)
   {
      List<string> ways = entry is JsonObject given ? WAYS.Where(given.ContainsKey).ToList() : [];
      return ways.Count == 1 ? ways[0] : null;
   }

   /// <summary>The roles an entry can fill.</summary>
   public static List<string> role_choices(BattleProject project)
   {
      HashSet<string> filled = [.. GenerationCompiler.BY_ENGINE, .. Resources.persist_roles(project)];
      return RecordLayout.ROLE_NAMES.Except(RecordLayout.RETIRED_ROLES)
                         .Concat(Record.compile(project).layout?.every_custom.Select(one => one.name) ?? [])
                         .Where(name => !filled.Contains(name)).ToList();
   }

   /// <summary>The names a derived expression can read.</summary>
   public static List<string> derived_inputs(BattleProject project)
   {
      return Record.compile(project).layout is RecordLayout layout
         ? [.. GenerationCompiler.inputs_of(layout).Keys,
            .. GenerationScope.fields_of(project).fields.Select(one => GenerationCompiler.SPECIES_PREFIX + one.name),
            GenerationCompiler.ELEMENT] : [];
   }

   public static ExpressionNames derived_names(BattleProject project)
   {
      GenerationScope scope = GenerationScope.of(project);
      List<string> roles = role_choices(project);
      IReadOnlyDictionary<string, long>? constants = roles.Count == 0 ? null
         : scope.compile_entry(new JsonObject { [ROLE] = roles[0], [DERIVED] = "0" }).entry?.formula?.constants;
      return new ExpressionNames(derived_inputs(project), constants?.Keys.ToList() ?? [], FormulaParser.FUNCTIONS);
   }

   public static List<GenerationRow> rows(BattleProject project)
   {
      GenerationScope scope = GenerationScope.of(project);
      List<GenerationRow> rows = [];
      int next = 1;

      foreach ((int i, object? one) in entries(project).Index())
      {
         (GenerationEntry? made, string? problem) = scope.compile_entry(one);
         JsonObject given = one as JsonObject ?? [];
         int draws = draws_of(made);
         (object? low, object? high) = given.get(RANDOM) is JsonArray { Count: 2 } ends ? (ends[0], ends[1])
            : (null, null);
         rows.Add(new GenerationRow(i, given.text(ROLE), way_of(one), low, high, given.text(ORDER),
                                    made is not null && wide_kinds.Contains(made.kind), given.get(CONSTANT),
                                    given.text(DERIVED), given.array(RANGE), made?.kind, made?.count ?? 0, draws,
                                    made?.kind == "passive_slot", draws > 0 ? next : null, problem));
         next += draws;
      }

      return rows;
   }

   public static void add(BattleProject project, string role, string way = RANDOM, int? at = null)
   {
      check_way(way);
      check_role(project, role);

      if (entries(project).Count >= GenerationCompiler.MAX_ENTRIES)
      {
         throw new DocumentError($"at most {GenerationCompiler.MAX_ENTRIES} generation entries (the engine's limit)");
      }

      guarded(project, KEY, () => project.data_of(KEY).array_or_new(KEY).insert(new_entry(role, way), at));
   }

   public static void remove(BattleProject project, int index)
   {
      entry(project, index);
      guarded(project, KEY, () => project.data_of(KEY).array(KEY)!.RemoveAt(index));
   }

   public static void move_to(BattleProject project, int index, int to)
   {
      entry(project, index);
      JsonArray list = project.data_of(KEY).array(KEY)!;

      if (to >= 0 && to < list.Count && to != index)
      {
         guarded(project, KEY, () =>
         {
            object? one = list[index];
            list.RemoveAt(index);
            list.Insert(to, one);
         });
      }
   }

   public static void set_role(BattleProject project, int index, string role)
   {
      check_role(project, role);
      write(project, index, null, one => one[ROLE] = role);
   }

   public static void set_way(BattleProject project, int index, string way)
   {
      check_way(way);
      write(project, index, null, one =>
      {
         if (way_of(one) != way)
         {
            JsonObject made = new_entry(StructureWords.shown(one.get(ROLE)), way);
            one.Clear();

            foreach ((string key, object? value) in made)
            {
               one[key] = value;
            }
         }
      });
   }

   /// <summary>Sets the bounds of a random range: numbers, "max" or "last".</summary>
   public static void set_random(BattleProject project, int index, string low, string high)
   {
      JsonArray range = new([bound(low), bound(high)]);
      write(project, index, RANDOM, one => one[RANDOM] = range);
   }

   public static void set_order(BattleProject project, int index, string? order)
   {
      if (order is not null && !GenerationCompiler.WIDE_ORDERS.ContainsKey(order))
      {
         throw new DocumentError($"a draw order is one of {string.Join(", ", GenerationCompiler.WIDE_ORDERS.Keys)}, " +
                                 $"got {JsonText.repr(order)}");
      }

      write(project, index, RANDOM, one => one.put(ORDER, order));
      GenerationEntry? made = checked_entry(project, index);

      if (order is not null && (made is null || !wide_kinds.Contains(made.kind)))
      {
         throw new DocumentError($"entry {index}: only a wide random range (two draws) has a draw order");
      }
   }

   public static void set_constant(BattleProject project, int index, long value)
   {
      write(project, index, CONSTANT, one => one[CONSTANT] = value);
   }

   public static void set_derived(BattleProject project, int index, string expression, JsonArray? range = null)
   {
      if (!Given.is_filled(expression))
      {
         throw new DocumentError("a derived entry needs an expression");
      }

      write(project, index, DERIVED, one =>
      {
         one[DERIVED] = expression.Trim();
         one.put(RANGE, range);
      });
      checked_entry(project, index);
   }

   public static void reset(BattleProject project) => project.data_of(KEY).Remove(KEY);

   /// <summary>The values a species gives the expressions.</summary>
   public static OrderedDictionary<string, long> species_values(BattleProject project, string? species)
   {
      OrderedDictionary<string, long> values = [];
      SpeciesInfo? made = project.compile().battle?.species.FirstOrDefault(one => one.name == species);
      JsonObject given = species is null ? [] : project.data_of("species").named("species", species)?.child("fields") ??
                                                [];

      foreach (SpeciesField field in GenerationScope.fields_of(project).fields)
      {
         values[GenerationCompiler.SPECIES_PREFIX + field.name] = made?.fields.GetValueOrDefault(field.name) ??
            (given.get(field.name) is long number ? number : field.usual);
      }

      return values;
   }

   /// <summary>What a derived entry gives with the given values.</summary>
   public static long preview(BattleProject project, int index, IReadOnlyDictionary<string, long> values,
                              int element = 0, string? species = null)
   {
      List<object?> list = entries(project);

      if (index < 0 || index >= list.Count || way_of(list[index]) != DERIVED)
      {
         throw new DocumentError($"entry {index} is not a derived entry");
      }

      (GenerationEntry? made, string? problem) = GenerationScope.of(project).compile_entry(list[index]);
      Formula formula = made?.formula ?? throw new DocumentError(problem ?? "the entry draws nothing");
      Dictionary<string, long> given = derived_inputs(project).ToDictionary(name => name, _ => 0L);

      foreach ((string name, long value) in species_values(project, species).Concat(values))
      {
         given[name] = value;
      }

      given[GenerationCompiler.ELEMENT] = element;

      try
      {
         return formula.range.clamp(FormulaMath.evaluate(formula.tree, given, formula.constants));
      }
      catch (ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   /// <summary>The entries whose expression reads a role.</summary>
   public static List<string> role_readers(BattleProject project, string role)
   {
      HashSet<string> names = [.. input_names(Record.compile(project).layout, role)];
      return readers(project, names.Contains);
   }

   public static List<int> fillers(BattleProject project, string role)
   {
      return entries(project).Index().Where(one => (one.Item as JsonObject)?.text(ROLE) == role)
                             .Select(one => one.Index).ToList();
   }

   public static void rename_role(BattleProject project, string old, string name, RecordLayout? layout)
   {
      Dictionary<string, string> renamed = input_names(layout, old).ToDictionary(one => one,
                                                                                 one => name + one[old.Length..]);

      foreach (JsonObject one in project.data_of(KEY).objects(KEY))
      {
         one.follow(ROLE, old, name, "", []);
         rename_words(one, renamed);
      }
   }

   /// <summary>Drops a custom role's entries; an expression still reading it refuses.</summary>
   public static void drop_role(BattleProject project, string role, bool is_custom)
   {
      if (role_readers(project, role) is { Count: > 0 } users)
      {
         throw new DocumentError($"role {JsonText.repr(role)} is read by the derived expression of " +
                                 string.Join(", ", users));
      }

      if (is_custom)
      {
         foreach (int at in Enumerable.Reverse(fillers(project, role)))
         {
            project.data_of(KEY).array(KEY)!.RemoveAt(at);
         }
      }
   }

   public static List<string> field_readers(BattleProject project, string name)
   {
      return readers(project, word => word == GenerationCompiler.SPECIES_PREFIX + name);
   }

   public static int rename_field(BattleProject project, string old, string name)
   {
      const string PREFIX = GenerationCompiler.SPECIES_PREFIX;
      Dictionary<string, string> renamed = new() { [PREFIX + old] = PREFIX + name };
      return project.data_of(KEY).objects(KEY).Count(one => rename_words(one, renamed));
   }

   private static (string part, string name) split(string key)
   {
      int dot = key.IndexOf('.', StringComparison.Ordinal);
      return (key[..dot], key[(dot + 1)..]);
   }

   private static void guarded(BattleProject project, string part, Action change)
   {
      string? before = problem_of(project, part);
      change();

      if (before is null && problem_of(project, part) is string now)
      {
         throw new DocumentError(now);
      }
   }

   private static JsonObject entry(BattleProject project, int index)
   {
      JsonArray list = project.data_of(KEY).array_or_new(KEY);
      return index >= 0 && index < list.Count && list[index] is JsonObject one ? one
         : throw new DocumentError($"no generation entry {index} (0-{list.Count - 1})");
   }

   private static void write(BattleProject project, int index, string? way, Action<JsonObject> fill)
   {
      entry(project, index);
      guarded(project, KEY, () =>
      {
         JsonObject one = entry(project, index);

         if (way is not null && way_of(one) != way)
         {
            throw new DocumentError($"entry {index} is not " + way switch
            {
               RANDOM => "a random range", CONSTANT => "a constant", _ => DERIVED,
            });
         }

         fill(one);
      });
   }

   private static GenerationEntry? checked_entry(BattleProject project, int index)
   {
      (GenerationEntry? made, string? problem) = GenerationScope.of(project).compile_entry(entry(project, index));
      return problem is null ? made : throw new DocumentError(problem);
   }

   private static int draws_of(GenerationEntry? made)
   {
      int per = made?.kind switch
      {
         null or CONSTANT or DERIVED => 0, "random" => made.span <= 1 ? 0 : 1, "passive_slot" => 1, _ => 2,
      };
      return per * Math.Max(made?.count ?? 0, 1);
   }

   private static JsonObject new_entry(string role, string way)
   {
      return new JsonObject
      {
         [ROLE] = role, [way] = way switch
         {
            RANDOM => new JsonArray([0L, GenerationCompiler.LAST_ROLES.Contains(role) ? LAST : MAX]),
            CONSTANT => 0L, _ => "0",
         },
      };
   }

   private static object bound(string text)
   {
      return long.TryParse(text.Trim(), out long number) ? number : text is MAX or LAST ? text
         : throw new DocumentError($"a bound is a number, '{MAX}' or '{LAST}', got {JsonText.repr(text)}");
   }

   private static void check_way(string way)
   {
      if (!WAYS.Contains(way))
      {
         throw new DocumentError($"an entry fills its role by {string.Join(", ", WAYS)}, got {JsonText.repr(way)}");
      }
   }

   private static void check_role(BattleProject project, string role)
   {
      List<string> roles = role_choices(project);

      if (!roles.Contains(role))
      {
         throw new DocumentError($"no role {JsonText.repr(role)} a generation entry may fill " +
                                 $"({string.Join(", ", roles)})");
      }
   }

   private static List<string> input_names(RecordLayout? layout, string role)
   {
      return layout?.find(role) is null ? []
         : GenerationCompiler.inputs_of(layout).Where(one => one.Value.role == role).Select(one => one.Key).ToList();
   }

   private static List<string> readers(BattleProject project, Func<string, bool> is_wanted)
   {
      return entries(project).Index().Where(one => way_of(one.Item) == DERIVED &&
                                                   ((JsonObject)one.Item!).text(DERIVED) is string text &&
                                                   word().Matches(text).Any(found => is_wanted(found.Value)))
         .Select(one => $"{KEY}[{one.Index}] ({StructureWords.shown(((JsonObject)one.Item!).get(ROLE))})").ToList();
   }

   private static bool rename_words(JsonObject one, Dictionary<string, string> renamed)
   {
      if (one.text(DERIVED) is not string text)
      {
         return false;
      }

      string now = word().Replace(text, found => renamed.GetValueOrDefault(found.Value, found.Value));
      one[DERIVED] = now;
      return now != text;
   }

   [GeneratedRegex(@"[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)?")]
   private static partial Regex word();
}
