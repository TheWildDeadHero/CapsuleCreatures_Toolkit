using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A list of contacts as its panel shows it.</summary>
internal sealed record ContactRow(string label, long capacity, string accepts);

/// <summary>What a call changes in the called creature.</summary>
internal sealed record CallChangeRow(string moment, string role, string value);

/// <summary>The contacts and calls of the structure.</summary>
internal static class Calls
{
   public const string LISTS = CallCompiler.LISTS;
   public const string METHODS = CallCompiler.METHODS;
   public const string CAPACITY = "capacity";
   public const string ACCEPTS = "accepts";
   public const string LABEL = "label";
   public const string LIST = "list";
   public const string DIRECTION = "direction";
   public const string CHECK = "check";
   public const string REQUIRES = "requires";
   public const string ARRIVES = "arrives";
   public const string REST = "rest";
   public const string FEE = "fee";
   public const string ODDS = "odds";
   public const string OUT_OF = "out_of";
   public const string ARRIVE_ODDS = "arrive_odds";
   public const string ARRIVE_OUT_OF = "arrive_out_of";
   public const string AFTER = "after";
   public const long NEW_CAPACITY = 20;
   private const string KEY = CallCompiler.KEY;
   private const string CHANGES = "changes";
   private const string VALUE = "value";
   private const string ROLE = "role";
   private const string SCRIPT_WORD = "contact";

   private static readonly IReadOnlySet<string> records = CallCompiler.RECORDS.ToHashSet();
   private static readonly string[] arrival_moments = ["arrived", "lost"];
   private static readonly string[] arrival_rows = [AFTER, ARRIVE_ODDS, ARRIVE_OUT_OF];
   private static readonly string[] expression_rows = [REQUIRES, ODDS, FEE, AFTER, ARRIVE_ODDS, REST];

   private static readonly string[] list_rows = [LABEL, CAPACITY, ACCEPTS];

   private static readonly string[] list_statements =
   [
      "pick", "count", "add", "meet", "drop", "waiting", "take", "species", "calls", "role",
   ];

   private static readonly string[] method_statements =
   [
      "status", ODDS, FEE, "call", "ringing", "answer", "ignore",
   ];

   private static readonly Dictionary<string, (string[] path, string key)> parts = new()
   {
      [ODDS] = ([ODDS], VALUE), [OUT_OF] = ([ODDS], OUT_OF), [FEE] = ([FEE], VALUE), [AFTER] = ([ARRIVES], AFTER),
      [ARRIVE_ODDS] = ([ARRIVES, ODDS], VALUE), [ARRIVE_OUT_OF] = ([ARRIVES, ODDS], OUT_OF),
   };

   /// <summary>The values of a method, in the order of its panel.</summary>
   public static readonly IReadOnlyList<string> METHOD_ROWS =
   [
      LABEL, LIST, DIRECTION, CHECK, REQUIRES, ODDS, OUT_OF, FEE, ARRIVES, AFTER, ARRIVE_ODDS, ARRIVE_OUT_OF, REST,
   ];

   /// <summary>What an entry of a kind is called.</summary>
   public static string noun(string kind) => kind == LISTS ? "contact list" : "call method";

   /// <summary>The entries of a kind.</summary>
   public static List<JsonObject> all(JsonObject data, string kind) => [.. data.child(KEY)?.objects(kind) ?? []];

   /// <summary>The names of a kind's entries.</summary>
   public static List<string> names(BattleProject project, string kind)
   {
      return all(project.merged(), kind).Select(one => StructureWords.shown(one.get(Given.NAME))).ToList();
   }

   /// <summary>An entry.</summary>
   public static JsonObject entry(BattleProject project, string kind, string name)
   {
      return all(project.merged(), kind).FirstOrDefault(one => one.text(Given.NAME) == name) ??
         throw new DocumentError($"no {noun(kind)} {JsonText.repr(name)}");
   }

   /// <summary>Most entries of a kind on every platform.</summary>
   public static int most(string kind) => PlatformLimits.PLATFORMS.Select(PlatformLimits.of)
      .Min(limits => kind == LISTS ? limits.max_call_lists : limits.max_call_methods);

   /// <summary>A contact list as its panel shows it.</summary>
   public static ContactRow list_row(BattleProject project, string name)
   {
      JsonObject one = entry(project, LISTS, name);
      return new ContactRow(label_of(one, name), one.integer(CAPACITY, 0), shown(one.get(ACCEPTS)));
   }

   /// <summary>A call method's values: texts, numbers and whether it arrives.</summary>
   public static OrderedDictionary<string, object> method_row(BattleProject project, string name)
   {
      JsonObject one = entry(project, METHODS, name);
      OrderedDictionary<string, object> row = [];

      foreach (string key in METHOD_ROWS)
      {
         row[key] = key switch
         {
            LABEL => label_of(one, name),
            DIRECTION => shown(one.get(key, CallCompiler.DIRECTIONS[0])),
            ARRIVES => one.child(ARRIVES) is not null,
            _ when parts.TryGetValue(key, out (string[] path, string key) place) => key is OUT_OF or ARRIVE_OUT_OF
               ? part(one, place.path)?.get(place.key) ?? (long)CallCompiler.DEFAULT_OUT_OF
               : shown(part(one, place.path)?.get(place.key)),
            _ => shown(one.get(key)),
         };
      }

      return row;
   }

   /// <summary>What a method changes in the called creature.</summary>
   public static List<CallChangeRow> changes(BattleProject project, string name)
   {
      JsonObject? given = entry(project, METHODS, name).child(CHANGES);
      return (from moment in CallCompiler.MOMENTS
              from row in given?.objects(moment) ?? []
              select new CallChangeRow(moment, shown(row.get(ROLE)), shown(row.get(VALUE)))).ToList();
   }

   /// <summary>The script an event starts, or an empty text.</summary>
   public static string script_of(BattleProject project, string name)
   {
      return project.merged().child(KEY)?.child(CallCompiler.SCRIPTS)?.text(name) ?? "";
   }

   /// <summary>A name for a new entry.</summary>
   public static string new_name(BattleProject project, string kind)
   {
      string start = kind == LISTS ? "contacts" : "call";
      List<string> taken = names(project, kind);
      string name = start;

      for (int i = 2; taken.Contains(name); i++)
      {
         name = $"{start}_{i}";
      }

      return name;
   }

   /// <summary>Adds a contact list.</summary>
   public static void add_list(BattleProject project, string name, long capacity = NEW_CAPACITY)
   {
      add(project, LISTS, new JsonObject { [Given.NAME] = name, [CAPACITY] = whole(capacity, CAPACITY) });
   }

   /// <summary>Adds a call method.</summary>
   public static void add_method(BattleProject project, string name, string? list = null)
   {
      List<string> lists = names(project, LISTS);

      if (lists.Count == 0)
      {
         throw new DocumentError("a call method needs a contact list: add one first");
      }

      string chosen = Asked.choice(Given.is_filled(list) ? list : lists[0], lists, LIST, "none there yet");
      add(project, METHODS, new JsonObject { [Given.NAME] = name, [LIST] = chosen });
   }

   /// <summary>Takes an entry away.</summary>
   public static void remove(BattleProject project, string kind, string name)
   {
      JsonObject one = entry(project, kind, name);
      List<string> used = all(project.merged(), METHODS).Where(method => kind == LISTS && method.text(LIST) == name)
         .Select(method => $"call method {JsonText.repr(method.get(Given.NAME))}")
         .Concat(script_users(project, kind, name)).ToList();

      if (used.Count > 0)
      {
         throw new DocumentError($"{noun(kind)} {JsonText.repr(name)} is used by {string.Join(", ", used)}");
      }

      project.guarded(() =>
      {
         JsonObject section = project.data_of(KEY).child(KEY)!;
         section.array(kind)!.take(one);

         if (section.array(kind)!.Count == 0)
         {
            (kind == LISTS ? project.data_of(KEY) : section).Remove(kind == LISTS ? KEY : kind);
         }
      });
   }

   /// <summary>Renames an entry; what names it follows.</summary>
   public static List<string> rename(BattleProject project, string kind, string old, string name)
   {
      JsonObject one = entry(project, kind, old);
      check_name(project, kind, name, old);
      project.guarded(() =>
      {
         one[Given.NAME] = name;
         List<string> found = [];

         foreach (JsonObject method in kind == LISTS ? all(project.merged(), METHODS) : [])
         {
            method.follow(LIST, old, name, "", found);
         }
      });
      return ScriptUses.follow(project, SCRIPT_WORD, statements(kind), old, name);
   }

   /// <summary>Exchanges an entry with a neighbour.</summary>
   public static void move(BattleProject project, string kind, string name, int by)
   {
      JsonObject one = entry(project, kind, name);
      int to = names(project, kind).IndexOf(name) + by;

      if (to >= 0 && to < all(project.merged(), kind).Count)
      {
         project.guarded(() => project.data_of(KEY).child(KEY)!.array(kind)!.move(one, by));
      }
   }

   /// <summary>Changes a contact list.</summary>
   public static void set_list(BattleProject project, string name, string key, object? value)
   {
      JsonObject one = entry(project, LISTS, name);
      Asked.choice(key, list_rows, "a contact list's value");
      object? given = key switch
      {
         CAPACITY => whole(value, key), ACCEPTS => Asked.expression(shown(value)), _ => filled(shown(value)),
      };
      project.guarded(() => one.put(key, given));
   }

   /// <summary>Changes a call method.</summary>
   public static void set_method(BattleProject project, string name, string key, object? value)
   {
      JsonObject one = entry(project, METHODS, name);
      Asked.choice(key, METHOD_ROWS, "a call method's value");

      if (arrival_rows.Contains(key) && one.child(ARRIVES) is null)
      {
         throw new DocumentError($"{key}: call method {JsonText.repr(name)} has no arrival (set arrives first)");
      }

      if (key == LIST)
      {
         Asked.choice(value as string, names(project, LISTS), key, "none there yet");
      }

      if (key == CHECK)
      {
         Asked.choice(value as string, StepEffects.LIST.names(project), key, "none there yet");
      }

      project.guarded(key switch
      {
         DIRECTION => turned(project, one, Asked.choice(value as string, CallCompiler.DIRECTIONS, key)),
         ARRIVES => arriving(one, Checks.is_true(value)),
         _ when parts.ContainsKey(key) => with_part(one, key, value),
         _ => () => one.put(key, expression_rows.Contains(key) ? Asked.expression(shown(value))
                                    : filled(shown(value))),
      });
   }

   /// <summary>Adds a change a call makes.</summary>
   public static void add_change(BattleProject project, string name, string moment, string role, string value)
   {
      JsonObject one = entry(project, METHODS, name);
      Asked.choice(moment, CallCompiler.MOMENTS, "moment");
      Asked.choice(role, Nurseries.role_choices(project), ROLE, "none there yet");
      object given = change_value(value);
      project.guarded(() => one.child_or_new(CHANGES).array_or_new(moment)
                               .Add(new JsonObject { [ROLE] = role, [VALUE] = given }));
   }

   /// <summary>Changes the value of a change.</summary>
   public static void set_change(BattleProject project, string name, int index, string value)
   {
      (JsonObject live, string moment, int at) = change_at(project, name, index);
      object given = change_value(value);
      project.guarded(() => live.objects(moment).ElementAt(at)[VALUE] = given);
   }

   /// <summary>Takes a change away.</summary>
   public static void remove_change(BattleProject project, string name, int index)
   {
      (JsonObject live, string moment, int at) = change_at(project, name, index);
      JsonObject one = entry(project, METHODS, name);
      project.guarded(() =>
      {
         live.array(moment)!.take(live.objects(moment).ElementAt(at));

         if (live.array(moment)!.Count == 0)
         {
            live.Remove(moment);
         }

         if (live.Count == 0)
         {
            one.Remove(CHANGES);
         }
      });
   }

   /// <summary>Changes the script an event starts.</summary>
   public static void set_script(BattleProject project, string name, string? script)
   {
      Asked.choice(name, CallCompiler.EVENTS, "event");

      if (all(project.merged(), LISTS).Count == 0)
      {
         throw new DocumentError("the structure has no contact lists: add one first");
      }

      if (Given.is_filled(script))
      {
         Asked.choice(script, FieldActions.script_names(project), "script", "none there yet");
      }

      project.guarded(() =>
      {
         JsonObject section = project.data_of(KEY).child(KEY)!;
         JsonObject now = section.child(CallCompiler.SCRIPTS) ?? [];
         JsonObject kept = [];

         foreach (string one in CallCompiler.EVENTS)
         {
            string? started = one == name ? script : now.text(one);
            kept.put(one, Given.is_filled(started) ? started : null);
         }

         section.put(CallCompiler.SCRIPTS, kept.Count > 0 ? kept : null);
      });
   }

   /// <summary>The expressions of the calls.</summary>
   public static List<WordHolder> expressions(JsonObject data)
   {
      List<(JsonObject? holder, string key, string label)> found = [];

      foreach (JsonObject one in all(data, LISTS))
      {
         found.Add((one, ACCEPTS, $"{noun(LISTS)} {StructureWords.shown(one.get(Given.NAME))}: {ACCEPTS}"));
      }

      foreach (JsonObject one in all(data, METHODS))
      {
         string where = $"{noun(METHODS)} {StructureWords.shown(one.get(Given.NAME))}: ";
         found.AddRange(expression_rows.Select(row => parts.TryGetValue(row, out (string[] path, string key) place)
                                                  ? (part(one, place.path), place.key, where + row)
                                                  : (one, row, where + row)));
         found.AddRange(changes_of(one).Select(change => ((JsonObject?)change.row, VALUE,
            $"{where}{change.moment} {StructureWords.shown(change.row.get(ROLE))}")));
      }

      return found.Where(one => one.holder?.text(one.key) is not null)
                  .Select(one => new WordHolder(one.holder!, one.key, one.label, records)).ToList();
   }

   /// <summary>Follows a role's new name.</summary>
   public static List<string> follow_role(JsonObject data, string old, string? name)
   {
      List<string> found = [];

      foreach (JsonObject one in all(data, METHODS))
      {
         foreach ((string moment, JsonObject row) in changes_of(one))
         {
            row.follow(ROLE, old, name,
                       $"{noun(METHODS)} {StructureWords.shown(one.get(Given.NAME))}: {CHANGES}.{moment}", found);
         }
      }

      return found;
   }

   /// <summary>Follows a step effect's new name.</summary>
   public static List<string> follow_step_effect(JsonObject data, string old, string? name)
   {
      List<string> found = [];
      all(data, METHODS).ForEach(one => one.follow(
         CHECK, old, name, $"{noun(METHODS)} {StructureWords.shown(one.get(Given.NAME))}: {CHECK}", found));
      return found;
   }

   /// <summary>Follows a script's new name.</summary>
   public static List<string> follow_script(JsonObject data, string old, string? name)
   {
      List<string> found = [];
      JsonObject? scripts = data.child(KEY)?.child(CallCompiler.SCRIPTS);

      foreach (string key in scripts?.Keys.ToList() ?? [])
      {
         scripts.follow(key, old, name, $"{KEY}.{CallCompiler.SCRIPTS}.{key}", found);
      }

      return found;
   }

   private static string shown(object? value) => value is null ? "" : StructureWords.shown(value);

   private static string? filled(string text) => Given.is_filled(text) ? text.Trim() : null;

   private static string label_of(JsonObject one, string name)
   {
      return one.ContainsKey(LABEL) ? shown(one[LABEL])
         : name.Length > FieldCompiler.MAX_LABEL ? name[..FieldCompiler.MAX_LABEL] : name;
   }

   private static JsonObject? part(JsonObject one, string[] path)
   {
      return path.Aggregate((JsonObject?)one, (at, key) => at?.child(key));
   }

   private static IEnumerable<(string moment, JsonObject row)> changes_of(JsonObject method)
   {
      return (method.child(CHANGES) ?? []).Where(one => one.Value is JsonArray)
         .SelectMany(one => ((JsonArray)one.Value!).objects().Select(row => (one.Key, row)));
   }

   private static string[] statements(string kind) => kind == LISTS ? list_statements : method_statements;

   private static List<string> script_users(BattleProject project, string kind, string name)
   {
      return ScriptUses.find(project, new Regex($@"\b{SCRIPT_WORD}\s+({string.Join('|', statements(kind))})\s+" +
                                                $@"{Regex.Escape(name)}\b"), true);
   }

   private static void check_name(BattleProject project, string kind, string name, string? current)
   {
      if (Checks.length(name) > CallCompiler.MAX_NAME || !Checks.is_identifier(name))
      {
         throw new DocumentError($"a {noun(kind)}'s name: 1 to {CallCompiler.MAX_NAME} lower-case letters, digits " +
                                 "and _ (a letter first)");
      }

      if (name != current && names(project, kind).Contains(name))
      {
         throw new DocumentError($"there is already a {noun(kind)} {JsonText.repr(name)}");
      }
   }

   private static void add(BattleProject project, string kind, JsonObject made)
   {
      check_name(project, kind, (string)made[Given.NAME]!, null);

      if (all(project.merged(), kind).Count >= most(kind))
      {
         throw new DocumentError($"at most {most(kind)} {noun(kind)}s");
      }

      project.guarded(() =>
      {
         JsonObject data = project.data_of(KEY);

         if (!data.ContainsKey(KEY))
         {
            data[KEY] = new JsonObject { [LISTS] = new JsonArray() };
         }

         data.child_or_new(KEY).array_or_new(kind).Add(made);
      });
   }

   private static long whole(object? value, string what)
   {
      return value is long number and >= 1 ? number
         : throw new DocumentError($"{what}: a whole number 1 or more (got {JsonText.repr(value)})");
   }

   private static object change_value(string value)
   {
      return Asked.expression(value) ??
         throw new DocumentError("a change needs a value: a number or an expression");
   }

   private static Action turned(BattleProject project, JsonObject one, string direction)
   {
      object? check = one.get(CHECK);
      bool is_incoming = direction == CallCompiler.INCOMING;

      if (is_incoming && check is null)
      {
         List<string> steps = StepEffects.LIST.names(project);
         check = steps.FirstOrDefault(step => step.Contains("call")) ?? steps.FirstOrDefault() ??
            throw new DocumentError(
               "an incoming call needs a step effect for its check (Structure > Step effects)");
      }

      return () =>
      {
         one.put(DIRECTION, direction == CallCompiler.DIRECTIONS[0] ? null : direction);
         one.put(CHECK, is_incoming ? check : null);

         if (is_incoming)
         {
            one.Remove(FEE);
         }
      };
   }

   private static Action arriving(JsonObject one, bool is_on)
   {
      return () =>
      {
         if (is_on)
         {
            one.TryAdd(ARRIVES, new JsonObject());
            return;
         }

         one.Remove(ARRIVES);
         arrival_moments.ToList().ForEach(moment => one.child(CHANGES)?.Remove(moment));

         if (one.child(CHANGES) is not { Count: > 0 })
         {
            one.Remove(CHANGES);
         }
      };
   }

   private static Action with_part(JsonObject one, string key, object? value)
   {
      (string[] path, string own) = parts[key];
      object? given;

      if (key is OUT_OF or ARRIVE_OUT_OF)
      {
         if (part(one, path)?.get(VALUE) is null)
         {
            throw new DocumentError($"{key}: set {(key == OUT_OF ? ODDS : ARRIVE_ODDS)} first");
         }

         given = whole(value, key) == CallCompiler.DEFAULT_OUT_OF ? null : value;
      }
      else
      {
         given = Asked.expression(shown(value));
      }

      return () =>
      {
         JsonObject holder = part(one, path[..^1])!;

         if (given is null && own == VALUE)
         {
            holder.Remove(path[^1]);
         }
         else
         {
            holder.child_or_new(path[^1]).put(own, given);
         }
      };
   }

   private static (JsonObject live, string moment, int at) change_at(BattleProject project, string name, int index)
   {
      List<CallChangeRow> rows = changes(project, name);

      if (index < 0 || index >= rows.Count)
      {
         throw new DocumentError($"call method {JsonText.repr(name)} has no change {index} ({rows.Count} changes, " +
                                 "counted from 0)");
      }

      string moment = rows[index].moment;
      return (entry(project, METHODS, name).child(CHANGES)!, moment,
              index - rows.FindIndex(row => row.moment == moment));
   }
}
