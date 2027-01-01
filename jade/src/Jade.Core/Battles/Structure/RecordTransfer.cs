using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The values a stat takes when a record without it is transferred.</summary>
internal sealed record TransferDefaultRow(string stat, OrderedDictionary<string, long> values, bool is_given,
                                          bool is_uniform);

/// <summary>What a layout needs on the targets, and whether saved games keep loading.</summary>
internal sealed record LayoutReport(int? bytes, int? bits, uint? hash, string? problem, uint? saved_hash,
                                    IReadOnlyList<(string platform, int used, int most)> budgets,
                                    IReadOnlyList<string> problems)
{
   public bool is_hash_changed => hash is not null && saved_hash is not null && hash != saved_hash;
}

/// <summary>How records are kept over transfers and saves: keys, defaults, sizes and hashes.</summary>
internal static class RecordTransfer
{
   public const string DEFAULTS = "transfer_defaults";
   private const string BY_ID = "by ID";
   private const string UNSTORED = "(computed on read: not transferred)";

   /// <summary>The keys by which transfers find a role.</summary>
   public static string text_of(BattleProject project, RoleRow row, bool has_values = true)
   {
      if (row.is_unknown)
      {
         return "-";
      }

      if (!row.is_stored)
      {
         return UNSTORED;
      }

      if (row.is_custom)
      {
         return "role:" + row.name + (has_values ? " " + hash_text(LayoutCompiler.role_key(row.name)) : "");
      }

      return row.rule == CountRule.Stat
         ? Checks.listed(Stats.rows(project).Select(stat => stat.transfer), "-") : BY_ID;
   }

   public static string hash_text(uint? value) => value is null ? "?" : $"0x{value:X8}";

   public static LayoutReport report(BattleProject project, IReadOnlyList<string> targets)
   {
      (RecordLayout? layout, string? problem) = Record.compile(project);
      long party = Record.party_size(project);
      List<(string platform, int used, int most)> budgets = [];
      List<string> problems = [];

      foreach (string target in targets)
      {
         PlatformLimits limits = PlatformLimits.of(target);

         if (layout is not null)
         {
            budgets.Add((target, layout.bytes, limits.max_record_bytes));

            if (layout.bytes > limits.max_record_bytes)
            {
               problems.Add($"{target}: the record needs {layout.bytes} bytes, the engine stores at most " +
                            $"{limits.max_record_bytes}");
            }
         }

         if (party > limits.max_party_size)
         {
            problems.Add($"{target}: a party of {party}, the engine holds at most {limits.max_party_size}");
         }
      }

      return new LayoutReport(layout?.bytes, layout?.bits, layout?.hash, problem, saved_hash(project), budgets,
                              problems);
   }

   public static List<string> per_stat_roles(BattleProject project)
   {
      return Record.rows(project).Where(row => !row.is_custom && row.rule == CountRule.Stat).Select(row => row.name)
                   .ToList();
   }

   public static List<TransferDefaultRow> defaults(BattleProject project)
   {
      JsonObject given = defaults_given(project);
      List<string> roles = per_stat_roles(project);
      return Stats.names(project).Select(stat =>
      {
         object? value = given.get(stat);
         return new TransferDefaultRow(
            stat, new OrderedDictionary<string, long>(roles.Select(role => KeyValuePair.Create(
               role, value is JsonObject own ? own.integer(role, 0) : value is long all ? all : 0))),
            given.ContainsKey(stat), value is not JsonObject);
      }).ToList();
   }

   /// <summary>Sets a stat's default, for one role or for all.</summary>
   public static void set_default(BattleProject project, string stat, long? value, string? role = null)
   {
      if (!Stats.names(project).Contains(stat))
      {
         throw new DocumentError($"no stat {JsonText.repr(stat)}");
      }

      List<string> roles = per_stat_roles(project);

      if (role is not null && !roles.Contains(role))
      {
         throw new DocumentError($"{JsonText.repr(role)} is no per-stat role of the layout " +
                                 $"({NamedList.or_none(roles)})");
      }

      foreach (string one in value is null ? [] : role is not null ? [role] : roles)
      {
         Given.within(value, 0, Record.role_max(project, one), $"{DEFAULTS}.{stat}.{one}");
      }

      Record.guarded(project, () =>
      {
         JsonObject layout = Record.object_form(project);
         JsonObject given = layout.child_or_new(DEFAULTS);

         if (role is null)
         {
            given.put(stat, value);
         }
         else
         {
            JsonObject own = given.get(stat) switch
            {
               JsonObject one => JsonValues.copy_object(one),
               long all => new JsonObject(roles.Select(one => KeyValuePair.Create(one, (object?)all))), _ => [],
            };
            own.put(role, value);
            given.put(stat, own.Count > 0 ? own : null);
         }

         if (given.Count == 0)
         {
            layout.Remove(DEFAULTS);
         }
      });
   }

   public static void rename_stat(BattleProject project, string old, string name)
   {
      if (defaults_given(project).Remove(old, out object? value))
      {
         defaults_given(project)[name] = value;
      }
   }

   public static void drop_stat(BattleProject project, string name)
   {
      if (defaults_given(project).Remove(name))
      {
         tidy(project);
      }
   }

   public static void drop_role(BattleProject project, string role)
   {
      JsonObject given = defaults_given(project);

      foreach (string stat in given.Keys.ToList())
      {
         if (given.child(stat) is JsonObject own && own.Remove(role) && own.Count == 0)
         {
            given.Remove(stat);
         }
      }

      tidy(project);
   }

   private static JsonObject defaults_given(BattleProject project)
   {
      return project.data_of(Record.KEY).child(Record.KEY)?.child(DEFAULTS) ?? [];
   }

   private static void tidy(BattleProject project)
   {
      if (defaults_given(project).Count == 0)
      {
         project.data_of(Record.KEY).child(Record.KEY)?.Remove(DEFAULTS);
      }
   }

   private static uint? saved_hash(BattleProject project)
   {
      try
      {
         return File.Exists(project.structure.path) && JsonText.load(project.structure.path) is JsonObject saved
            ? Record.compile_value(saved.get(Record.KEY), saved.objects(Stats.KEY).Count()).layout?.hash : null;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or FormatException or DocumentError)
      {
         return null;
      }
   }
}
