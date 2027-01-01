using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;
using static Jade.Core.Compilers.Battles.CombineCompiler;

namespace Jade.Core.Compilers.Battles;

/// <summary>Compiles what a result takes over from the inputs: moves and lists of the record.</summary>
/// <param name="battle">The battle so far.</param>
/// <param name="method">The method.</param>
/// <param name="values">Compiles its values.</param>
/// <param name="texts">Encodes names of entries.</param>
internal sealed class CombineLists(BattleInfo battle, MethodRecord method, ValueCompiler values, BattleTexts texts)
{
   /// <summary>The most candidates for a list.</summary>
   public const int MAX_CANDIDATES = 16;

   /// <summary>The most sources of moves.</summary>
   public const int MAX_SOURCES = 4;

   /// <summary>The most lists of a method.</summary>
   public const int MAX_LISTS = 4;

   private const string AMOUNTS = "amounts";
   private const string AMOUNT = "amount";
   private const string ENTRIES = "entries";
   private const string FROM = "from";
   private const string LIMIT = "limit";
   private const string CHOOSER = "chooser";
   private const string FILL = "fill";
   private const string ROLE = "role";
   private const string VALUES = "values";
   private const string PLACES = "places";
   public const string OWN_NAMES = "texts";
   private const string LEARNED = "combine_moves";
   private const int MIN_ELEMENTS = 2;
   private const int MAX_ELEMENTS = 16;
   private const int MAX_BITS = 16;
   private const int MAX_NAMES = 64;

   /// <summary>Where moves can come from.</summary>
   public static readonly IReadOnlyList<string> MOVE_SOURCES =
      ["known", LEARNED, "shared_level_up", "teachable_known"];

   /// <summary>What an entry of a list is.</summary>
   public static readonly IReadOnlyList<string> LIST_ENTRIES = [VALUES, PLACES];

   /// <summary>What names the entries of a list.</summary>
   public static readonly IReadOnlyList<string> LIST_NAMES =
      ["numbers", OWN_NAMES, "moves", "passives", "items", "species", "types"];

   private static readonly HashSet<string> moves_keys = ["sources", LIMIT, CHOOSER, FILL, "push"];
   private static readonly HashSet<string> source_keys = ["kind", LIMIT, "on", "all", FROM];

   private static readonly HashSet<string> list_keys =
      [ROLE, ENTRIES, AMOUNTS, FROM, LIMIT, CHOOSER, FILL, AMOUNT, "names"];

   /// <summary>Compiles the moves of a result.</summary>
   public static CombineMoves compile_moves(object? value, int move_slots, MethodRecord method, string where)
   {
      JsonObject given = check_keys(value ?? new JsonObject(), moves_keys, where);

      if (given.get("sources", new JsonArray()) is not JsonArray { Count: <= MAX_SOURCES } sources)
      {
         throw new ManifestError($"{where}.sources: a list of at most {MAX_SOURCES} sources");
      }

      List<MoveSource> found = [];

      foreach ((int i, object? source) in sources.Index())
      {
         found.Add(compile_source(source, found, method.creature_places, $"{where}.sources[{i}]"));
      }

      int limit = integer(given.get(LIMIT, (long)move_slots), 1, move_slots, $"{where}.limit");
      string chooser = one_of(given.get(CHOOSER, CHOOSERS[0]), CHOOSERS, $"{where}.chooser");
      return given.get(FILL, true) is bool fill && given.get("push", false) is bool push
         ? new CombineMoves(found, limit, chooser, fill, push)
         : throw new ManifestError($"{where}: fill / push are true or false");
   }

   private static MoveSource compile_source(object? value, List<MoveSource> before,
                                            OrderedDictionary<string, int> places, string where)
   {
      JsonObject given = check_keys(value, source_keys, where);

      if (position(MOVE_SOURCES, given.get("kind")) < 0 || before.Any(one => one.kind == given.text("kind")))
      {
         throw new ManifestError($"{where}.kind: one of {string.Join(", ", MOVE_SOURCES)} (each once)");
      }

      string kind = given.text("kind")!;
      int limit = integer(given.get(LIMIT, 0L), 0, MAX_CANDIDATES, $"{where}.limit");

      if (given.get("on", true) is not bool is_on || given.get("all", false) is not bool takes_all)
      {
         throw new ManifestError($"{where}: on / all are true or false");
      }

      if (takes_all && kind != LEARNED)
      {
         throw new ManifestError($"{where}.all: only combine_moves takes the whole list");
      }

      object? role = given.get(FROM);

      if (role is not null && (role is not string name || !places.ContainsKey(name)))
      {
         throw new ManifestError($"{where}.{FROM}: a slot role of the method ({listed(places.Keys)})");
      }

      return role is null || !takes_all
         ? new MoveSource(kind, limit, is_on, takes_all, role as string, role is string from ? places[from] : NONE8)
         : throw new ManifestError($"{where}: all takes the whole list; {FROM} reads one input's moves (not both)");
   }

   /// <summary>The roles that can be a list and their numbers of elements.</summary>
   public static OrderedDictionary<string, int> list_counts(RecordLayout layout)
   {
      return new OrderedDictionary<string, int>(
         RecordLayout.PER_STAT_ROLES.Concat(layout.custom.Select(role => role.name)).Where(
            name => layout.find(name) is { count: >= MIN_ELEMENTS and <= MAX_ELEMENTS, width: <= MAX_BITS }).Select(
            name => KeyValuePair.Create(name, layout.find(name)!.Value.count)));
   }

   /// <summary>Compiles the lists.</summary>
   public List<CombineList> compile(object? value, string where)
   {
      if ((value ?? new JsonArray()) is not JsonArray { Count: <= MAX_LISTS } given)
      {
         throw new ManifestError($"{where}: a list of at most {MAX_LISTS} lists");
      }

      HashSet<string> used = [];
      return given.Select((one, i) => compile_list(one, used, $"{where}[{i}]")).ToList();
   }

   private CombineList compile_list(object? value, HashSet<string> used, string where)
   {
      JsonObject given = check_keys(value, list_keys, where);
      (string entries, string? amounts) = check_roles(given, where);
      string role = given.text(ROLE)!;
      List<string> twice = new[] { role, amounts }.OfType<string>().Where(name => !used.Add(name)).ToList();

      if (twice.Count > 0)
      {
         throw new ManifestError($"{where}: {string.Join(", ", twice.Order(Text.PythonText.order))} is in another " +
                                 $"list " +
                                 "of the method already");
      }

      RoleShape shape = battle.layout.find(role)!.Value;
      bool by_place = entries == PLACES;
      long highest = battle.layout.highest_value(role);
      long top = by_place ? highest : amounts is not null ? battle.layout.highest_value(amounts) : 1;
      OrderedDictionary<string, int> places = method.creature_places;
      object? from = given.get(FROM);

      if (from is not null && (from is not string input || !places.ContainsKey(input)))
      {
         throw new ManifestError($"{where}.{FROM}: a slot role of the method that takes a record " +
                                 $"({listed(places.Keys)})");
      }

      string chooser = one_of(given.get(CHOOSER, CHOOSERS[0]), CHOOSERS, $"{where}.chooser");
      bool fill = flag(given, FILL, true, where);
      int amount = NONE16;

      if (given.get(AMOUNT) is object text)
      {
         values.scope.set_entry(by_place ? new Bounds(0, shape.count - 1) : new Bounds(1, highest), top);
         amount = values.compile(text, ValueKind.Entry, $"{method.name} {role} amount", $"{where}.{AMOUNT}");
      }

      (string kind, List<string> names, List<List<int>> codes) =
         names_of(given.get("names"), RecordLayout.PER_STAT_ROLES.Contains(role), by_place ? shape.count : null,
                  $"{where}.names");
      return new CombineList
      {
         role = role, role_id = shape.id, count = shape.count, by_place = by_place, amounts = amounts,
         amounts_id = amounts is null ? NONE8 : battle.layout.find(amounts)!.Value.id, top = top,
         from_place = from is string own ? places[own] : NONE8,
         limit = integer(given.get(LIMIT, (long)shape.count), 1, shape.count, $"{where}.limit"), chooser = chooser,
         fill = fill, amount = amount, name_kind = kind, names = names, name_codes = codes,
      };
   }

   private (string entries, string? amounts) check_roles(JsonObject given, string where)
   {
      OrderedDictionary<string, int> counts = list_counts(battle.layout);
      bool is_custom(string name) => battle.layout.custom.Any(role => role.name == name);

      if (given.get(ROLE) is not string role || !counts.TryGetValue(role, out int count))
      {
         throw new ManifestError($"{where}.role: a stored per-stat or custom role of {MIN_ELEMENTS} to " +
                                 $"{MAX_ELEMENTS} " +
                                 $"elements of at most {MAX_BITS} bits ({listed(counts.Keys, "the layout has none")})");
      }

      object? entries = given.get(ENTRIES, is_custom(role) ? VALUES : PLACES);

      if (position(LIST_ENTRIES, entries) < 0 || (!is_custom(role) && entries is not PLACES))
      {
         throw new ManifestError($"{where}.{ENTRIES}: one of {string.Join(", ", LIST_ENTRIES)} (a per-stat role: " +
                                 $"{PLACES})");
      }

      if (given.get(AMOUNTS) is not object amounts)
      {
         return ((string)entries!, null);
      }

      if (entries is not VALUES)
      {
         throw new ManifestError($"{where}.{AMOUNTS}: the places are amounts themselves; only a list of values has " +
                                 "amounts beside it");
      }

      return amounts is string beside && beside != role && is_custom(beside)
         && counts.GetValueOrDefault(beside) == count
         ? (VALUES, beside)
         : throw new ManifestError($"{where}.{AMOUNTS}: another custom role of {count} elements");
   }

   private (string kind, List<string> names, List<List<int>> codes) names_of(object? value, bool of_stats, int? places,
                                                                             string where)
   {
      if (value is null)
      {
         return of_stats && battle.stats.Count > 0
            ? (OWN_NAMES, battle.stats.Select(stat => stat.name).ToList(),
               battle.stats.Select(stat => stat.label).ToList())
            : (LIST_NAMES[0], [], []);
      }

      if (value is string kind && LIST_NAMES.Contains(kind) && kind != OWN_NAMES)
      {
         return (kind, [], []);
      }

      if (value is not JsonArray { Count: >= 1 and <= MAX_NAMES } own ||
          own.Any(name => name is not string text || length(text) is < 1 or > FieldCompiler.MAX_LABEL))
      {
         throw new ManifestError($"{where}: one of {string.Join(", ", LIST_NAMES.Where(name => name != OWN_NAMES))}, " +
                                 $"or " +
                                 $"a list of 1 to {MAX_NAMES} texts of at most {FieldCompiler.MAX_LABEL} characters");
      }

      return places is null || own.Count == places
         ? (OWN_NAMES, own.Cast<string>().ToList(),
            own.Select((name, i) => texts.text(name, $"{where}[{i}]")).ToList())
         : throw new ManifestError($"{where}: a name for each of the {places} places");
   }
}
