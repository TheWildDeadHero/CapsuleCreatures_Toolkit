using System.Text.RegularExpressions;
using Jade.Core.Battles.Bench;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>How much of a kind of conditions the engine has room for.</summary>
internal sealed record ConditionBudget(string label, int used, int most, string note = "")
{
   public string text => $"{label} {used}/{most}{(used > most ? " OVER" : "")}{(note.Length > 0 ? $" ({note})" : "")}";
}

/// <summary>The statuses, volatiles, weathers, side and field conditions of the structure.</summary>
internal static partial class Conditions
{
   public const string TEXTS = "texts";
   public const string MESSAGE = "message";
   public const string DURATION = "duration";
   public const string COUNTS = "counts";
   public const string CHAIN = "chain";
   public const string COUNTER = "counter";
   public const string WORD = "word";
   public const string BOUND = "bound_to";
   public const string CAP = "cap";
   public const string DEN = "den";
   public const string KEPT_BY = "kept_by";

   /// <summary>The duration of a volatile with its own number of turns.</summary>
   public const string RANGE_DURATION = "range";

   /// <summary>The fewest of a chain's denominator.</summary>
   public const int MIN_CHAIN_DEN = 2;

   /// <summary>The engine's own cap of a growing residual.</summary>
   public const long DEFAULT_CAP = Checks.U8_MAX;

   private const string LAYOUT = "monster_layout";
   private const string STATUS_BITS = "status_bits";
   private const string AUTO = "auto";
   private const string TAGS = "tags";
   private const string MOVE_FLAGS = "move_flags";
   private const string NONE = "none";

   /// <summary>The lists with what one entry is called.</summary>
   public static readonly IReadOnlyList<(string list, string kind)> LISTS =
      ConditionKind.ALL.Select(kind => (kind.list, kind.name)).ToList();

   private static string usual_duration => VolatileCompiler.DURATIONS[1];

   public static List<string> names(BattleProject project, string kind)
   {
      string list = ConditionKind.of(kind).list;
      return project.data_of(list).names(list);
   }

   public static JsonObject record(BattleProject project, string kind, string name)
   {
      string list = ConditionKind.of(kind).list;
      return project.data_of(list).named(list, name) ?? throw new DocumentError(
         $"no {kind} {JsonText.repr(name)} ({list}: {Checks.listed(names(project, kind))})");
   }

   /// <summary>How long a volatile lasts: a word, or its own fewest and most turns.</summary>
   public static (string word, long low, long high) duration_of(JsonObject one)
   {
      return one.get(DURATION) switch
      {
         JsonArray turns => (RANGE_DURATION, turns.FirstOrDefault() as long? ?? 0,
                             turns.ElementAtOrDefault(1) as long? ?? turns.FirstOrDefault() as long? ?? 0),
         string word => (word, 0, 0),
         _ => (usual_duration, 0, 0),
      };
   }

   public static bool has_counter(JsonObject one)
   {
      return Checks.is_true(one.get(COUNTER)) || one.array(DURATION) is not null || one.get(CHAIN) is not null;
   }

   /// <summary>How the record holds the status: what the layout asks for, and the bits it gets.</summary>
   public static (object? choice, int? bits) status_bits(BattleProject project)
   {
      object? choice = project.data_of(LAYOUT).child(LAYOUT)?.get(STATUS_BITS, AUTO) ?? AUTO;

      try
      {
         return (choice, LayoutCompiler.status_id_bits(choice, names(project, ConditionKind.STATUS).Count,
                                                       STATUS_BITS));
      }
      catch (ManifestError)
      {
         return (choice, null);
      }
   }

   public static List<ConditionBudget> budget(BattleProject project)
   {
      List<JsonObject> volatiles = project.data_of("volatiles").objects("volatiles").ToList();
      (object? choice, int? bits) = status_bits(project);
      int most = bits is int width && choice as string != AUTO
         ? Math.Min(BattleCompiler.LIMITS["statuses"], (1 << width) - 1) : ConditionKind.of(ConditionKind.STATUS).most;
      string note = bits is null ? "too many for the status id bits"
         : choice as string == AUTO ? $"{bits} id bits (auto: up to {LayoutCompiler.MAX_STATUS_BITS})"
            : $"{bits} id bits (status_bits {Checks.shown(choice)})";
      return
      [
         new("volatile bits", volatiles.Count, VolatileCompiler.MAX_VOLATILES),
         new("volatile counters", volatiles.Count(has_counter), VolatileCompiler.MAX_COUNTERS),
         new("volatile words", volatiles.Count(one => Checks.is_true(one.get(WORD))), VolatileCompiler.MAX_WORDS),
         new("bound volatiles", volatiles.Count(one => one.get(BOUND) is not null), VolatileCompiler.MAX_BOUND),
         new("status ids", names(project, ConditionKind.STATUS).Count, most, note),
         new("weathers", names(project, ConditionKind.WEATHER).Count, BattleCompiler.LIMITS["weathers"]),
         new("side conditions", names(project, ConditionKind.SIDE).Count, VolatileCompiler.MAX_SIDE_CONDITIONS),
         new("field conditions", names(project, ConditionKind.FIELD).Count, VolatileCompiler.MAX_FIELD_CONDITIONS),
      ];
   }

   public static string? text_problem(BattleProject project, string kind, string text)
   {
      return Guarded.problem_of(
         () => project.texts().term_text(text, "text", ConditionKind.of(kind).arguments));
   }

   public static string? name_problem(BattleProject project, string kind, string name, string? current = null)
   {
      if (!Given.is_filled(name))
      {
         return "names can't be empty";
      }

      name = name.Trim();
      return name != current && names(project, kind).Contains(name)
         ? $"there is already a {kind} {JsonText.repr(name)}"
         : Guarded.problem_of(() => project.texts().text(name, "name"));
   }

   public static void add(BattleProject project, string kind, string name, string? copy_of = null, int? at = null)
   {
      ConditionKind of = ConditionKind.of(kind);
      name = checked_name(project, kind, name);

      if (names(project, kind).Count >= of.most)
      {
         throw new DocumentError($"at most {of.most} {of.list} (the engine's limit)");
      }

      JsonObject made = copy_of is null ? BattleKinds.new_entry(of.list)
         : JsonValues.copy_object(record(project, kind, copy_of));
      made.put_first(Given.NAME, name);
      project.data_of(of.list).array_or_new(of.list).insert(made, at);
   }

   public static List<string> users(BattleProject project, string kind, string name)
   {
      return LogicReferences.follow(project, [ConditionKind.of(kind).list], name);
   }

   public static void remove(BattleProject project, string kind, string name)
   {
      JsonObject one = record(project, kind, name);
      string list = ConditionKind.of(kind).list;
      List<string> found = LogicReferences.per_owner(users(project, kind, name));

      if (found.Count > 0)
      {
         throw new DocumentError($"{kind} {JsonText.repr(name)} is still named by: {Given.users(found)}");
      }

      string? before = project.ruleset_problem();
      project.data_of(list).array(list)!.take(one);
      project.check_ruleset_kept($"{kind} {JsonText.repr(name)}", before);
   }

   /// <returns>How many places followed.</returns>
   public static int rename(BattleProject project, string kind, string old, string name)
   {
      JsonObject one = record(project, kind, old);
      name = checked_name(project, kind, name, old);

      if (name == old)
      {
         return 0;
      }

      int count = LogicReferences.follow(project, [ConditionKind.of(kind).list], old, name, "Rename " + kind).Count;

      if (kind == ConditionKind.STATUS && Recruit.follow_status(project, old, name))
      {
         count++;
      }

      one[Given.NAME] = name;
      return count;
   }

   public static bool move(BattleProject project, string kind, string name, int by)
   {
      string list = ConditionKind.of(kind).list;
      JsonObject one = record(project, kind, name);
      return project.data_of(list).array(list)!.move(one, by);
   }

   /// <summary>Sets a field; what says nothing is left out.</summary>
   public static void set(BattleProject project, string kind, string name, string key, object? value)
   {
      JsonObject one = record(project, kind, name);
      OrderedDictionary<string, ConditionField> known = ConditionKind.of(kind).fields;

      if (!known.TryGetValue(key, out ConditionField field))
      {
         throw new DocumentError($"unknown {kind} field {JsonText.repr(key)} (fields: " +
                                 $"{string.Join(", ", known.Keys)}; the name: rename; texts: text)");
      }

      value = value is null ? null : new ConditionValue(project, one, $"{kind}.{key}").normal(field, value);
      one.put(key, value);

      if (key == DURATION && value is not JsonArray)
      {
         one.Remove(COUNTS); // Where a duration counts down only goes with [min, max].
      }
   }

   /// <summary>Sets a text: words, or the key of one of the battle's messages; null removes it.</summary>
   public static void set_text(BattleProject project, string kind, string name, string slot, string? text,
                               bool is_message = false)
   {
      JsonObject one = record(project, kind, name);
      IReadOnlyList<string>? slots = ConditionKind.of(kind).slots;

      if (slots?.Contains(slot) == false)
      {
         throw new DocumentError(
            $"a {kind}'s text slots are {string.Join(", ", slots)} (got {JsonText.repr(slot)})");
      }

      if (slots is null && !slot_name().IsMatch(slot))
      {
         throw new DocumentError($"a text slot is a lower-case name (got {JsonText.repr(slot)})");
      }

      if (text is null)
      {
         one.child(TEXTS)?.Remove(slot);

         if (one.child(TEXTS)?.Count == 0)
         {
            one.Remove(TEXTS);
         }

         return;
      }

      if (is_message && slots is not null)
      {
         throw new DocumentError(
            $"a {kind}'s texts are texts (engine messages: volatiles, side and field conditions)");
      }

      if (is_message && !StepEffects.message_choices(project).Contains(text))
      {
         throw new DocumentError("{\"message\": KEY} names an engine message the battle data gives (an optional one " +
                                 "needs its text in the messages first)");
      }

      if (!is_message && text_problem(project, kind, text) is string problem)
      {
         throw new DocumentError(problem);
      }

      one.child_or_new(TEXTS)[slot] = is_message ? new JsonObject { [MESSAGE] = text } : text;
   }

   /// <summary>A condition's texts: every slot of its kind, then its own.</summary>
   public static List<(string slot, object? text)> texts_of(BattleProject project, string kind, string name)
   {
      JsonObject given = record(project, kind, name).child(TEXTS) ?? [];
      ConditionKind of = ConditionKind.of(kind);
      List<string> order = [.. of.slots ?? of.usual_slots.Where(given.ContainsKey)];
      return order.Concat(given.Keys.Where(slot => !order.Contains(slot)))
                  .Select(slot => (slot, given.get(slot))).ToList();
   }

   /// <summary>The bench scenarios that start with a condition.</summary>
   public static List<string> bench_users(BattleProject project, string kind, string name)
   {
      string list = ConditionKind.of(kind).list;
      return ScenarioFiles.all(project).SelectMany(path =>
      {
         try
         {
            return ScenarioFiles.names_in(JsonText.load(path)).Where(one => one.list == list && one.name == name)
                                .Select(one => $"{ScenarioFiles.relative(project, path)}: {one.where}");
         }
         catch (Exception error) when (error is IOException or System.Text.Json.JsonException)
         {
            return [];
         }
      }).ToList();
   }

   /// <summary>A condition in one line.</summary>
   public static string line_of(string kind, JsonObject one)
   {
      List<string> parts = ConditionKind.of(kind).fields.Keys.Where(one.ContainsKey).Select(
         key => $"{key} {one[key] as string ?? JsonText.format_flat(one[key])}").ToList();

      if (kind == ConditionKind.VOLATILE)
      {
         string[] slots = [has_counter(one) ? COUNTER : "", Checks.is_true(one.get(WORD)) ? WORD : ""];
         parts.Add("slots: " + Checks.listed(slots.Where(slot => slot.Length > 0), NONE));
      }

      if (one.child(TEXTS) is { Count: > 0 } texts)
      {
         parts.Add("texts " + string.Join(", ", texts.Keys));
      }

      if (one.array("handlers") is { Count: > 0 } handlers)
      {
         parts.Add($"{handlers.Count} point handler(s)");
      }

      return parts.Count > 0 ? string.Join("; ", parts) : "no fields";
   }

   private static string checked_name(BattleProject project, string kind, string name, string? current = null)
   {
      return name_problem(project, kind, name, current) is string problem ? throw new DocumentError(problem)
         : name.Trim();
   }

   [GeneratedRegex(@"^[a-z_][a-z0-9_]*\z")]
   private static partial Regex slot_name();

   // Checks a field's value and drops what says nothing.
   private sealed class ConditionValue(BattleProject project, JsonObject one, string what)
   {
      public object? normal(ConditionField field, object value)
      {
         switch (field)
         {
            case ConditionField.Switch:
               return value is bool on ? on ? true : null : throw new DocumentError($"{what} is true or false");

            case ConditionField.Byte:
               return number(value, 0, Checks.U8_MAX, what);

            case ConditionField.Layers:
               return number(value, 1, Checks.U8_MAX, what);

            case ConditionField.Share:
               value = trimmed(value);
               return value is "" || read(() => Checks.q8(value, what, 0, Checks.U8_MAX)) == 0 ? null : value;

            case ConditionField.Odds or ConditionField.Skip:
               value = trimmed(value);
               return value is true && field == ConditionField.Skip ? true
                  : value is "" or false || read(() => Checks.odds(value, what, Checks.U8_MAX)).number == 0 ? null
                     : value;

            case ConditionField.Turns:
               return pair(value) is [long, 0L] ? null : pair(value);

            case ConditionField.Types:
               return several(value, project.names(BattleKinds.TYPES), "types");

            case ConditionField.Type:
               return several(new JsonArray([value]), project.names(BattleKinds.TYPES), "types")![0];

            case ConditionField.MoveFlag:
               return several(new JsonArray([value]), project.data_of(MOVE_FLAGS).texts(MOVE_FLAGS), "move flags")![0];

            case ConditionField.Tags:
               return several(value, project.data_of(TAGS).texts(TAGS), TAGS);

            case ConditionField.Clears:
               JsonArray? events = several(value, VolatileCompiler.CLEARS_ON.Keys.ToList(), "events");
               return events?.Count == VolatileCompiler.CLEARS_ON.Count ? null : events ?? [];

            default:
               return of_volatile(field, value);
         }
      }

      private object? of_volatile(ConditionField field, object value)
      {
         switch (field)
         {
            case ConditionField.Escalating:
               return escalating(value);

            case ConditionField.Duration when value is JsonArray:
               return pair(value);

            case ConditionField.Duration:
               return !VolatileCompiler.DURATIONS.Contains(value) ? throw new DocumentError(
                  $"{what} is one of {string.Join(", ", VolatileCompiler.DURATIONS)} or [min, max]")
                  : value as string == usual_duration ? null : value;

            case ConditionField.Counts:
               one_of(value, VolatileCompiler.COUNTS, "");
               return one.array(DURATION) is null
                  ? throw new DocumentError($"{what} goes with a [min, max] duration")
                  : value as string == VolatileCompiler.COUNTS[0] ? null : value;

            case ConditionField.Bound:
               if (value is string text && !Given.is_filled(text))
               {
                  return null;
               }

               one_of(value, VolatileCompiler.BOUND_TO, " (or left out)");
               return value;

            default:
               return chain(value);
         }
      }

      private object? escalating(object value)
      {
         if (value is bool on)
         {
            return on ? true : null;
         }

         long cap = number(value is JsonObject given ? given.get(CAP) : value, 1, Checks.U8_MAX, $"{what}.{CAP}");
         return cap == DEFAULT_CAP ? true : new JsonObject { [CAP] = cap };
      }

      private JsonObject chain(object value)
      {
         if (value is not JsonObject given || given.Keys.Any(key => key is not (DEN or CAP or KEPT_BY)))
         {
            throw new DocumentError($"{what} is {{den, cap, kept_by}}");
         }

         long den = number(given.get(DEN), MIN_CHAIN_DEN, Checks.U8_MAX, $"{what}.{DEN}");
         long cap = number(given.get(CAP), 1, VolatileCompiler.MAX_CHAIN_CAP, $"{what}.{CAP}");

         if (System.Numerics.BigInteger.Pow(den, (int)cap) > int.MaxValue)
         {
            throw new DocumentError($"{what}: den^cap must stay below 2^31");
         }

         JsonObject made = new() { [DEN] = den, [CAP] = cap };

         if (given.get(KEPT_BY) is object flag)
         {
            made[KEPT_BY] = several(new JsonArray([flag]), project.data_of(MOVE_FLAGS).texts(MOVE_FLAGS), "move flags",
                                    $"{what}.{KEPT_BY}")![0];
         }

         return made;
      }

      private JsonArray pair(object value)
      {
         if (value is not JsonArray { Count: Checks.PAIR } ends)
         {
            throw new DocumentError($"{what} is [min, max]");
         }

         long low = number(ends[0], 0, Checks.U8_MAX, what);
         long high = number(ends[1], 0, Checks.U8_MAX, what);
         return low <= high ? new JsonArray([low, high])
            : throw new DocumentError($"{what}: min {low} is above max {high}");
      }

      private JsonArray? several(object value, List<string> allowed, string kinds, string? where = null)
      {
         where ??= what;

         if (value is not JsonArray list || list.Any(one => one is not string) || list.Distinct().Count() < list.Count)
         {
            throw new DocumentError($"{where} is a list of distinct names");
         }

         List<string> unknown = list.Cast<string>().Where(one => !allowed.Contains(one)).ToList();
         return unknown.Count > 0
            ? throw new DocumentError($"{where}: {string.Join(", ", unknown)} not among the {kinds} " +
                                      $"({Checks.listed(allowed)})")
            : list.Count > 0 ? new JsonArray(list) : null;
      }

      private void one_of(object value, IReadOnlyList<string> choices, string rest)
      {
         if (!choices.Contains(value as string))
         {
            throw new DocumentError($"{what} is one of {string.Join(", ", choices)}{rest}");
         }
      }

      private static long number(object? value, long lowest, long highest, string where)
      {
         return value is long given && given >= lowest && given <= highest ? given : throw new DocumentError(
            $"{where} is a whole number from {lowest} to {highest} (got {JsonText.repr(value)})");
      }

      private static object trimmed(object value) => value is string text ? text.Trim() : value;

      private static T read<T>(Func<T> parse) => LogicParts.read(parse);
   }
}
