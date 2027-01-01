using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>What a combined creature gets from its inputs: moves and lists of values.</summary>
internal static class CombinePasses
{
   public const string LIMIT = "limit";
   public const string CHOOSER = "chooser";
   public const string FILL = "fill";
   public const string PUSH = "push";
   public const string KIND = "kind";
   public const string ON = "on";
   public const string ALL = "all";
   public const string FROM = "from";
   public const string ENTRIES = "entries";
   public const string NAMES = "names";

   private static readonly string[] list_parts =
   [
      ENTRIES, CombineWords.AMOUNTS, FROM, LIMIT, CHOOSER, FILL, CombineWords.AMOUNT, NAMES,
   ];

   /// <summary>The words that name a list's entries, other than names of its own.</summary>
   public static List<string> name_words => CombineLists.LIST_NAMES.Where(one =>
                                                                          one != CombineLists.OWN_NAMES).ToList();

   /// <summary>The roles that can be a list, with their lengths; none while the battle does not compile.</summary>
   public static OrderedDictionary<string, int> roles(BattleProject project)
   {
      return project.compile().battle is BattleInfo battle ? CombineLists.list_counts(battle.layout) : [];
   }

   /// <summary>The roles that can hold the amounts of a list.</summary>
   public static List<string> amount_roles(BattleProject project, string role)
   {
      OrderedDictionary<string, int> all = roles(project);
      return is_per_stat(role) || !all.TryGetValue(role, out int count) ? []
         : all.Where(one => one.Key != role && one.Value == count
                     && !is_per_stat(one.Key)).Select(one => one.Key).ToList();
   }

   /// <summary>Sets how many moves are passed on, who picks them, and what fills or pushes.</summary>
   public static void set_moves(BattleProject project, string method, long? limit = null, string? chooser = null,
                                bool? fill = null, bool? push = null)
   {
      JsonObject one = Combination.LIST.entry(project, method);

      if (chooser is not null)
      {
         Asked.choice(chooser, CombineCompiler.CHOOSERS, CHOOSER);
      }

      Combination.LIST.change(project, () =>
      {
         JsonObject moves = one.child_or_new(CombineWords.MOVES);

         if (limit is not null)
         {
            moves.put(LIMIT, limit == 0 ? null : limit);
         }

         if (chooser is not null)
         {
            moves.put(CHOOSER, chooser == CombineCompiler.CHOOSERS[0] ? null : chooser);
         }

         if (fill is not null)
         {
            moves.put(FILL, fill.Value ? null : false);
         }

         if (push is not null)
         {
            moves.put(PUSH, push.Value ? true : null);
         }

         CombineRules.drop_empty(one, CombineWords.MOVES);
      });
   }

   /// <summary>Adds a source of moves or sets the one of this kind.</summary>
   public static void set_source(BattleProject project, string method, string kind, bool is_on = true, long limit = 0,
                                 bool takes_all = false, string? role = null)
   {
      Asked.choice(kind, CombineLists.MOVE_SOURCES, "move source");
      JsonObject one = Combination.LIST.entry(project, method);
      List<string> places = CombineWords.record_roles(one);

      if (role is not null && !places.Contains(role))
      {
         throw new DocumentError(
            $"from {JsonText.repr(role)}: one of {method}'s slot roles ({string.Join(", ", places)})");
      }

      if (role is not null && takes_all)
      {
         throw new DocumentError("a source reading one input does not take the whole list");
      }

      Combination.LIST.change(project, () =>
      {
         JsonArray list = one.child_or_new(CombineWords.MOVES).array_or_new(CombineWords.SOURCES);
         JsonObject? source = list.objects().FirstOrDefault(given => given.text(KIND) == kind);

         if (source is null)
         {
            if (list.Count >= CombineLists.MAX_SOURCES)
            {
               throw new DocumentError($"at most {CombineLists.MAX_SOURCES} move sources");
            }

            source = new JsonObject { [KIND] = kind };
            list.Add(source);
         }

         source.put(ON, is_on ? null : false);
         source.put(LIMIT, limit == 0 ? null : limit);
         source.put(ALL, takes_all ? true : null);
         source.put(FROM, role);
      });
   }

   /// <summary>Takes a source of moves away.</summary>
   public static void remove_source(BattleProject project, string method, string kind)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      JsonObject source = CombineWords.sources(one).FirstOrDefault(given => given.text(KIND) == kind) ??
                          throw new DocumentError($"{method} has no move source {JsonText.repr(kind)}");
      Combination.LIST.change(project, () =>
      {
         JsonObject moves = one.child(CombineWords.MOVES)!;
         moves.array(CombineWords.SOURCES)!.take(source);
         CombineRules.drop_empty(moves, CombineWords.SOURCES);
         CombineRules.drop_empty(one, CombineWords.MOVES);
      });
   }

   /// <summary>Passes one more list on.</summary>
   public static void add_list(BattleProject project, string method, string role, int? at = null)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      List<JsonObject> given = CombineWords.lists(one);

      if (given.Count >= CombineLists.MAX_LISTS)
      {
         throw new DocumentError($"at most {CombineLists.MAX_LISTS} lists");
      }

      // Without roles the battle does not compile already: there is nothing to check against.
      if (roles(project) is { Count: > 0 } all)
      {
         Asked.choice(role, all.Keys, "list");
      }

      if (given.Any(list => role == list.text(CombineWords.ROLE) || role == list.text(CombineWords.AMOUNTS)))
      {
         throw new DocumentError($"{role} is in a list of {method} already");
      }

      Combination.LIST.change(project, () => one.array_or_new(CombineCompiler.LISTS)
                                                .insert(new JsonObject { [CombineWords.ROLE] = role }, at));
   }

   /// <summary>No longer passes a list on.</summary>
   public static void remove_list(BattleProject project, string method, string role)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      JsonObject list = list_of(one, role);
      Combination.LIST.change(project, () =>
      {
         one.array(CombineCompiler.LISTS)!.take(list);
         CombineRules.drop_empty(one, CombineCompiler.LISTS);
      });
   }

   /// <summary>Exchanges a list with a neighbour.</summary>
   public static void move_list(BattleProject project, string method, string role, int by)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      JsonObject list = list_of(one, role);
      int to = CombineWords.lists(one).IndexOf(list) + by;

      if (to >= 0 && to < CombineWords.lists(one).Count)
      {
         Combination.LIST.change(project, () => one.array(CombineCompiler.LISTS)!.move(list, by));
      }
   }

   /// <summary>Gives a list's part a value; the usual one takes it away.</summary>
   public static void set_list(BattleProject project, string method, string role, string part, object? value)
   {
      JsonObject list = list_of(Combination.LIST.entry(project, method), role);

      if (!list_parts.Contains(part))
      {
         throw new DocumentError($"unknown list part(s) {part}");
      }

      bool is_usual = value is null or "" || (part, value) is (LIMIT, 0L) or (FILL, true) ||
                      (part == CHOOSER && value is string who && who == CombineCompiler.CHOOSERS[0]);
      Combination.LIST.change(project, () => list.put(part, is_usual ? null : JsonValues.copy(value)));
   }

   /// <summary>Typed names of a list's entries: one word for a known kind, else the names.</summary>
   public static object? read_names(string text)
   {
      List<string> names = Asked.names(text);
      return names.Count == 0 ? null : names.Count == 1 && name_words.Contains(names[0]) ? names[0]
         : new JsonArray(names);
   }

   /// <summary>Names of a list's entries as text.</summary>
   public static string names_text(object? given)
   {
      return given is JsonArray list ? string.Join(", ", list.Select(StructureWords.shown))
         : given is null ? "" : StructureWords.shown(given);
   }

   /// <summary>A passed on list in one line.</summary>
   public static string describe(JsonObject list)
   {
      string text = StructureWords.shown(list.get(CombineWords.ROLE));
      text += list.ContainsKey(CombineWords.AMOUNTS) ? $" with {shown(CombineWords.AMOUNTS)}" : "";
      text += list.ContainsKey(ENTRIES) ? $" ({shown(ENTRIES)})" : "";
      text += $": {StructureWords.shown(list.get(CHOOSER, CombineCompiler.CHOOSERS[0]))} picks " +
              StructureWords.shown(list.get(LIMIT, "as many as fit"));
      text += list.ContainsKey(FROM) ? $" from {shown(FROM)}" : "";
      text += list.ContainsKey(CombineWords.AMOUNT) ? $", amount {shown(CombineWords.AMOUNT)}" : "";
      text += list.get(FILL) is false ? ", its own emptied" : "";
      return text + (list.ContainsKey(NAMES) ? $", named {names_text(list[NAMES])}" : "");

      string shown(string key) => StructureWords.shown(list[key]);
   }

   private static bool is_per_stat(string role) => RecordLayout.PER_STAT_ROLES.Contains(role);

   private static JsonObject list_of(JsonObject method, string role)
   {
      List<JsonObject> lists = CombineWords.lists(method);
      return lists.FirstOrDefault(one => one.text(CombineWords.ROLE) == role) ?? throw new DocumentError(
         $"{method.text(Given.NAME)} has no list {JsonText.repr(role)} (lists: " +
         $"{NamedList.or_none(lists.Select(one => StructureWords.shown(one.get(CombineWords.ROLE))))})");
   }
}
