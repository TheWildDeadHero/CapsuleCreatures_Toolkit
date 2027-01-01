using Jade.Core.Battles.Logic;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One role of the record layout as the Record page shows it.</summary>
internal sealed record RoleRow
{
   public required int index { get; init; }

   public required string name { get; init; }

   public required bool is_custom { get; init; }

   /// <summary>Whether it is neither an engine role nor a custom one.</summary>
   public bool is_unknown { get; init; }

   /// <summary>Whether it is an engine role of earlier layouts, written as a bare name.</summary>
   public bool is_former { get; init; }

   public bool is_stored { get; init; } = true;

   public bool is_required { get; init; }

   public int? id { get; init; }

   public long? width { get; init; }

   public long? max_width { get; init; }

   public bool can_set_width { get; init; }

   public long? count { get; init; }

   public long? max_count { get; init; }

   public bool can_set_count { get; init; }

   /// <summary>What decides the count: a rule of the engine, or the custom role itself.</summary>
   public CountRule? rule { get; init; }

   public long? usual { get; init; }

   public long? bits => width is null || count is null ? null : is_stored ? width * count : 0;

   public string kind => is_unknown ? "unknown" : is_custom ? "custom" : "engine";
}

/// <summary>The record layout: what every creature stores.</summary>
internal static class Record
{
   public const string KEY = "monster_layout";
   public const string WIDTH = "width";
   public const string COUNT = "count";
   public const string DEFAULT = "default";
   public const string PARTY_SIZE = "party_size";
   public const string MOVE_SLOTS = "move_slots";
   public const string GENES = "stat_genes";
   private const string CUSTOM = "custom";
   private const string ROLES = "roles";
   private const string ROLE = "role";
   private const string STORED = "stored";
   private const string PARTIES = "parties";
   private const string MEMBERS = "members";
   private const string FORMATS = "formats";
   private const string PARTY_MAX = "party_max";

   private static readonly string[] logic_lists = [ROLES];

   private static readonly PlatformLimits unlimited = new()
   {
      max_record_bytes = (int)Checks.U16_MAX,
      max_party_size = PlatformLimits.PLATFORMS.Max(name => PlatformLimits.of(name).max_party_size),
   };

   public static object? layout_value(BattleProject project) => project.data_of(KEY).get(KEY);

   public static bool states(BattleProject project, string setting)
   {
      return project.data_of(KEY).child(KEY)?.get(setting) is long;
   }

   public static long move_slots(BattleProject project) => setting(project, MOVE_SLOTS,
                                                                   LayoutCompiler.DEFAULT_MOVE_SLOTS);

   public static long party_size(BattleProject project) => setting(project, PARTY_SIZE,
                                                                   LayoutCompiler.DEFAULT_PARTY_SIZE);

   public static long max_party_size(IReadOnlyList<string>? targets)
   {
      return Targets.least(targets, limits => limits.max_party_size);
   }

   public static List<string> role_names(BattleProject project)
   {
      return listed(project).Select(name_of).OfType<string>().ToList();
   }

   /// <summary>The engine roles the record does not hold.</summary>
   public static List<string> free_roles(BattleProject project)
   {
      return RecordLayout.ROLE_NAMES.Except(RecordLayout.RETIRED_ROLES).Except(role_names(project)).ToList();
   }

   /// <summary>The compiled layout, or why it does not compile.</summary>
   public static (RecordLayout? layout, string? problem) compile(BattleProject project)
   {
      return compile_value(layout_value(project), Stats.names(project).Count);
   }

   public static List<RoleRow> rows(BattleProject project)
   {
      List<object?> list = listed(project);
      int stored = list.Count(one => is_custom(one) && is_stored(one));
      int next_stored = RecordLayout.FIRST_CUSTOM;
      int next_unstored = RecordLayout.FIRST_CUSTOM + stored;
      return list.Select((one, i) =>
      {
         string name = name_of(one) ?? "";
         JsonObject given = one as JsonObject ?? [];
         EngineRole? engine = RecordLayout.ROLES.FirstOrDefault(role => role.name == name);

         if (is_custom(one))
         {
            bool is_former = one is string;
            return new RoleRow
            {
               index = i, name = name, is_custom = true, is_former = is_former, is_stored = is_stored(one),
               is_required = LayoutCompiler.REQUIRED_ROLES.Contains(name),
               id = is_stored(one) ? next_stored++ : next_unstored++,
               width = is_former ? engine!.width : given.get(WIDTH) as long?, max_width = LayoutCompiler.MAX_ROLE_BITS,
               can_set_width = true, count = is_former ? engine!.count : given.get(COUNT, 1L) as long?,
               max_count = LayoutCompiler.MAX_CUSTOM_COUNT, can_set_count = true,
               usual = is_former ? 0 : given.get(DEFAULT, 0L) as long?,
            };
         }

         if (engine is null)
         {
            return new RoleRow { index = i, name = name, is_custom = false, is_unknown = true };
         }

         return new RoleRow
         {
            index = i, name = name, is_custom = false, is_required = LayoutCompiler.REQUIRED_ROLES.Contains(name),
            id = RecordLayout.number_of(name), width = given.get(WIDTH, (long)engine.width) as long?,
            max_width = engine.max_width ?? engine.width, can_set_width = engine.max_width is not null,
            count = engine.rule switch
            {
               CountRule.Stat => Stats.names(project).Count, CountRule.Move => move_slots(project),
               _ => given.get(COUNT, (long)engine.count) as long?,
            },
            rule = engine.rule, can_set_count = engine.max_count is not null,
            max_count = engine.max_count ?? engine.count,
         };
      }).ToList();
   }

   public static List<string> unstored_roles(BattleProject project)
   {
      return rows(project).Where(row => !row.is_stored).Select(row => row.name).ToList();
   }

   /// <summary>The highest value of a role.</summary>
   public static long role_max(BattleProject project, string name)
   {
      if (compile(project).layout is RecordLayout layout)
      {
         return layout.highest_value(name);
      }

      long width = rows(project).FirstOrDefault(row => row.name == name)?.width ??
         RecordLayout.ROLES.FirstOrDefault(role => role.name == name)?.width ?? LayoutCompiler.MAX_ROLE_BITS;
      return (1L << (int)width) - 1;
   }

   /// <summary>The highest value of each input the stats read from a member's record.</summary>
   public static OrderedDictionary<string, long> stat_inputs(BattleProject project)
   {
      List<string> held = role_names(project);
      return new OrderedDictionary<string, long>(
         RulesCompiler.STAT_INPUT_ROLES.Where(one => held.Contains(one.Value))
                      .Select(one => KeyValuePair.Create(one.Key, role_max(project, one.Value))));
   }

   public static void check_stat_input(BattleProject project, string input, IEnumerable<long> values)
   {
      string role = RulesCompiler.STAT_INPUT_ROLES[input];
      long most = role_max(project, role);

      foreach (long value in values.Where(value => value < 0 || value > most))
      {
         throw new DocumentError($"{input}: 0 to {most} (the record layout's {role} width), got {value}");
      }
   }

   public static void set_move_slots(BattleProject project, long value)
   {
      Given.within(value, 1, LayoutCompiler.MAX_MOVE_SLOTS, MOVE_SLOTS);

      if (value == move_slots(project) && states(project, MOVE_SLOTS))
      {
         return;
      }

      List<string> over = (from party in project.data_of(PARTIES).objects(PARTIES)
                           from member in (party.array(MEMBERS) ?? []).Index()
                           where (member.Item as JsonObject)?.array("moves")?.Count > value
                           select $"{StructureWords.shown(party.get(Given.NAME))} member {member.Index + 1}").ToList();

      if (over.Count > 0)
      {
         throw new DocumentError($"{string.Join(", ", over.Take(Given.SHOWN_USERS))} name(s) more than {value} moves");
      }

      guarded(project, () => set_setting(project, MOVE_SLOTS, value));
   }

   public static void set_party_size(BattleProject project, long value, IReadOnlyList<string>? targets = null)
   {
      Given.within(value, 1, max_party_size(targets),
                   $"{PARTY_SIZE} (on {string.Join(", ", targets ?? Targets.USUAL)})");

      if (value == party_size(project) && states(project, PARTY_SIZE))
      {
         return;
      }

      List<string> over = project.data_of(PARTIES).objects(PARTIES).Where(one => one.array(MEMBERS)?.Count > value)
         .Select(one => StructureWords.shown(one.get(Given.NAME)))
         .Concat(project.data_of(FORMATS).objects(FORMATS)
                        .Where(one => one.get(PARTY_MAX) is long most && most > value)
                        .Select(one => $"format {StructureWords.shown(one.get(Given.NAME))} ({PARTY_MAX})")).ToList();

      if (over.Count > 0)
      {
         throw new DocumentError($"{string.Join(", ", over.Take(Given.SHOWN_USERS))}: larger than a party of {value}");
      }

      guarded(project, () => set_setting(project, PARTY_SIZE, value));
   }

   public static void add_engine_role(BattleProject project, string name, int? at = null)
   {
      if (RecordLayout.RETIRED_ROLES.Contains(name))
      {
         throw new DocumentError($"{JsonText.repr(name)} is a custom role now (add it as a custom role)");
      }

      if (!RecordLayout.ROLE_NAMES.Contains(name))
      {
         throw new DocumentError(
            $"unknown engine role {JsonText.repr(name)} (engine roles: " +
            $"{string.Join(", ", RecordLayout.ROLE_NAMES.Except(RecordLayout.RETIRED_ROLES))})");
      }

      if (role_names(project).Contains(name))
      {
         throw new DocumentError($"the record already holds {JsonText.repr(name)}");
      }

      guarded(project, () => entries(project).insert(name, at));
   }

   public static void add_custom_role(BattleProject project, string name, long width, long? count = null,
                                      long? usual = null, int? at = null)
   {
      name = check_name(project, name, null);

      if (listed(project).Count(is_custom) >= LayoutCompiler.MAX_CUSTOM_ROLES)
      {
         throw new DocumentError($"at most {LayoutCompiler.MAX_CUSTOM_ROLES} custom roles");
      }

      JsonObject one = new()
      {
         [CUSTOM] = name, [WIDTH] = Given.within(width, 1, LayoutCompiler.MAX_ROLE_BITS, WIDTH),
      };
      one.put(COUNT, count is null ? null : Given.within(count, 1, LayoutCompiler.MAX_CUSTOM_COUNT, COUNT));
      one.put(DEFAULT, usual is null ? null : Given.within(usual, 0, (1L << (int)width) - 1, DEFAULT));
      guarded(project, () => entries(project).insert(one, at));
   }

   public static void remove(BattleProject project, string name)
   {
      int at = index_of(project, name);

      if (LayoutCompiler.REQUIRED_ROLES.Contains(name))
      {
         throw new DocumentError($"battles need the role {JsonText.repr(name)}");
      }

      if (Resources.of_role(project, name) is { Count: > 0 } held)
      {
         throw new DocumentError($"role {JsonText.repr(name)} holds {string.Join(", ", held)}: change that on the " +
                                 "Resources page first");
      }

      JsonObject data = project.merged();
      List<string> users =
      [
         .. LogicReferences.per_owner(LogicReferences.follow(project, logic_lists, name)),
         .. follow_structure(data, name, null),
      ];

      if (users.Count > 0)
      {
         throw new DocumentError($"role {JsonText.repr(name)} is still used by: " +
                                 string.Join(", ", users.Take(Given.SHOWN_USERS)));
      }

      Generation.drop_role(project, name, is_custom(listed(project)[at]));
      guarded(project, () => entries(project).RemoveAt(at));
      RecordTransfer.drop_role(project, name);
   }

   public static void move_to(BattleProject project, string name, int to)
   {
      int from = index_of(project, name);
      JsonArray list = entries(project);
      to = Math.Clamp(to, 0, list.Count - 1);

      if (to != from)
      {
         guarded(project, () =>
         {
            object? one = list[from];
            list.RemoveAt(from);
            list.Insert(to, one);
         });
      }
   }

   public static void move(BattleProject project, string name, int by)
   {
      int to = index_of(project, name) + by;

      if (to >= 0 && to < listed(project).Count)
      {
         move_to(project, name, to);
      }
   }

   public static void rename(BattleProject project, string old, string name)
   {
      int at = index_of(project, old);

      if (!is_custom(listed(project)[at]))
      {
         throw new DocumentError($"{JsonText.repr(old)} is an engine role: its name is fixed");
      }

      name = check_name(project, name, old);

      if (name == old)
      {
         return;
      }

      RecordLayout? before = compile(project).layout;
      guarded(project, () =>
      {
         custom_entry(project, at)[CUSTOM] = name;
         Resources.rename_role(project, old, name);
         Recruit.follow_role(project, old, name);
         Transformation.follow_role(project, old, name);
         follow_structure(project.merged(), old, name);
      });
      Generation.rename_role(project, old, name, before);
      LogicReferences.follow(project, logic_lists, old, name, "Rename role");
   }

   public static void set(BattleProject project, string name, string key, long? value)
   {
      int at = index_of(project, name);

      if (is_custom(listed(project)[at]))
      {
         guarded(project, () => set_custom(custom_entry(project, at), key, value));
      }
      else if (RecordLayout.ROLES.FirstOrDefault(role => role.name == name) is EngineRole engine)
      {
         guarded(project, () => set_engine(project, at, engine, key, value));
      }
      else
      {
         throw new DocumentError($"unknown role {JsonText.repr(name)}");
      }
   }

   /// <summary>Why a role can't be computed on read instead of stored.</summary>
   public static string? stored_problem(BattleProject project, string name)
   {
      List<object?> generation = Generation.entries(project);
      List<string?> ways = Generation.fillers(project, name).Select(i => Generation.way_of(generation[i])).ToList();
      return ways is [string way] && GenerationCompiler.UNSTORED_WAYS.Contains(way) ? null
         : $"role {JsonText.repr(name)} is computed on read when unstored: give it exactly one " +
           $"{string.Join(" or ", GenerationCompiler.UNSTORED_WAYS)} generation entry first (Progression page; it " +
           $"has {(ways.Count > 0 ? string.Join(", ", ways.Select(way => way ?? "None")) : "none")})";
   }

   public static void set_stored(BattleProject project, string name, bool stored)
   {
      int at = index_of(project, name);

      if (!is_custom(listed(project)[at]))
      {
         throw new DocumentError($"{JsonText.repr(name)} is an engine role: the record always holds it");
      }

      if (is_stored(listed(project)[at]) == stored)
      {
         return;
      }

      if (!stored && stored_problem(project, name) is string problem)
      {
         throw new DocumentError(problem);
      }

      string? before = Generation.problem_of(project, Generation.KEY);
      guarded(project, () => custom_entry(project, at).put(STORED, stored ? null : false));

      if (before is null && Generation.problem_of(project, Generation.KEY) is string now)
      {
         throw new DocumentError(now);
      }
   }

   /// <summary>Turns an earlier layout, a bare list of roles, into its object form.</summary>
   internal static JsonObject object_form(BattleProject project)
   {
      JsonObject data = project.data_of(KEY);

      if (data.child(KEY) is not JsonObject layout)
      {
         data[KEY] = layout = new JsonObject
         {
            [PARTY_SIZE] = party_size(project), [MOVE_SLOTS] = move_slots(project), [ROLES] = data.array(KEY) ?? [],
         };
      }
      else if (!states(project, PARTY_SIZE) || !states(project, MOVE_SLOTS))
      {
         (layout[PARTY_SIZE], layout[MOVE_SLOTS]) = (party_size(project), move_slots(project));
         put_in_order(layout);
      }

      return layout;
   }

   internal static void guarded(BattleProject project, Action change)
   {
      string? before = compile(project).problem;
      change();

      if (before is null && compile(project).problem is string now)
      {
         throw new DocumentError(now);
      }
   }

   internal static (RecordLayout? layout, string? problem) compile_value(object? value, int stats)
   {
      try
      {
         return (LayoutCompiler.compile(Manifests.strip(value), KEY, unlimited, stats), null);
      }
      catch (ManifestError error)
      {
         return (null, error.Message);
      }
   }

   private static List<string> follow_structure(JsonObject data, string old, string? name)
   {
      return StructureWords.follow_role(data, old, name);
   }

   private static long setting(BattleProject project, string key, long usual)
   {
      return project.data_of(KEY).child(KEY)?.get(key) is long value ? value : usual;
   }

   private static void set_setting(BattleProject project, string key, long value)
   {
      JsonObject layout = object_form(project);
      layout[key] = value;
      put_in_order(layout);
   }

   private static void put_in_order(JsonObject layout)
   {
      foreach (string key in new[] { ROLES, MOVE_SLOTS, PARTY_SIZE }.Where(layout.ContainsKey))
      {
         layout.put_first(key, layout[key]);
      }
   }

   private static List<object?> listed(BattleProject project)
   {
      return (layout_value(project) is JsonObject layout ? layout.get(ROLES)
              : layout_value(project)) as JsonArray ?? [];
   }

   private static JsonArray entries(BattleProject project) => object_form(project).array_or_new(ROLES);

   private static string? name_of(object? entry)
   {
      return entry as string ?? (entry as JsonObject)?.get(CUSTOM, (entry as JsonObject)?.get(ROLE)) as string;
   }

   private static bool is_custom(object? entry)
   {
      return entry is JsonObject one ? one.ContainsKey(CUSTOM)
         : entry is string name && RecordLayout.RETIRED_ROLES.Contains(name);
   }

   private static bool is_stored(object? entry)
   {
      return entry is not JsonObject one || !one.ContainsKey(CUSTOM) || one.get(STORED) is not false;
   }

   private static int index_of(BattleProject project, string name)
   {
      int at = listed(project).FindIndex(one => name_of(one) == name);
      return at >= 0 ? at : throw new DocumentError(
         $"the record holds no role {JsonText.repr(name)} (roles: {NamedList.or_none(role_names(project))})");
   }

   // A bare former name becomes the custom role of its old shape.
   private static JsonObject custom_entry(BattleProject project, int at)
   {
      JsonArray list = entries(project);

      if (list[at] is string name)
      {
         EngineRole former = RecordLayout.ROLES.First(role => role.name == name);
         JsonObject made = new() { [CUSTOM] = name, [WIDTH] = (long)former.width };
         made.put(COUNT, former.count == 1 ? null : (long)former.count);
         list[at] = made;
      }

      return (JsonObject)list[at]!;
   }

   private static void set_engine(BattleProject project, int at, EngineRole engine, string key, long? value)
   {
      string name = JsonText.repr(engine.name);

      switch (key)
      {
         case DEFAULT:
            throw new DocumentError($"{name} is an engine role: only custom roles have a default here");
         case WIDTH when value is not null:
            Given.within(value, 1, engine.max_width ?? throw new DocumentError(
                            $"the width of role {name} is fixed ({engine.width} bits)"), $"{engine.name} width");
            break;
         case COUNT when value is not null:
            string by = engine.rule switch { CountRule.Move => MOVE_SLOTS, CountRule.Stat => "the stats", _ => "1" };
            Given.within(value, 1, engine.max_count ?? throw new DocumentError(
                            $"the count of role {name} is fixed by the layout ({by})"), $"{engine.name} count");
            break;
      }

      JsonArray list = entries(project);
      JsonObject one = list[at] as JsonObject ?? new JsonObject { [ROLE] = engine.name };
      one.put(key, value);
      list[at] = one is { Count: 1 } && one.ContainsKey(ROLE) ? engine.name : one;
   }

   private static void set_custom(JsonObject one, string key, long? value)
   {
      long? width = one.get(WIDTH) as long?;

      switch (key)
      {
         case WIDTH:
            width = value is null
               ? throw new DocumentError($"a custom role needs a width (1-{LayoutCompiler.MAX_ROLE_BITS} bits)")
               : Given.within(value, 1, LayoutCompiler.MAX_ROLE_BITS, WIDTH);

            if (one.get(DEFAULT) is long usual && usual > (1L << (int)width) - 1)
            {
               throw new DocumentError($"the default {usual} does not fit in {width} bits");
            }

            break;
         case COUNT when value is not null:
            Given.within(value, 1, LayoutCompiler.MAX_CUSTOM_COUNT, COUNT);
            break;
         case DEFAULT when value is not null:
            Given.within(value, 0, (1L << (int)(width ?? LayoutCompiler.MAX_ROLE_BITS)) - 1, DEFAULT);
            break;
      }

      one.put(key, value);
   }

   private static string check_name(BattleProject project, string name, string? current)
   {
      string given = name.Trim();

      return !Checks.is_identifier(given)
         ? throw new DocumentError($"a custom role's name is a lower-case identifier (got {JsonText.repr(given)})")
         : RecordLayout.ROLE_NAMES.Contains(given) && !RecordLayout.RETIRED_ROLES.Contains(given)
            ? throw new DocumentError($"{JsonText.repr(given)} is an engine role (add it as one)")
            : given != current && role_names(project).Contains(given)
               ? throw new DocumentError($"the record already holds a role {JsonText.repr(given)}") : given;
   }
}
