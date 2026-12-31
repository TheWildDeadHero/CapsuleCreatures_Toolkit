using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A battle format: who stands where and whom a move reaches.</summary>
internal sealed class FormatInfo
{
   /// <summary>The codes of its name.</summary>
   public required List<int> name { get; init; }

   /// <summary>The number of positions.</summary>
   public required int positions { get; init; }

   /// <summary>The number of sides.</summary>
   public required int sides { get; init; }

   /// <summary>The side of each position.</summary>
   public required IReadOnlyList<int> side_of { get; init; }

   /// <summary>The positions each one reaches, a bit each.</summary>
   public required IReadOnlyList<int> reach { get; init; }

   /// <summary>Where each position is on screen.</summary>
   public required IReadOnlyList<(int x, int y)> layout { get; init; }

   /// <summary>Where each side's presenter stands.</summary>
   public required IReadOnlyList<(int x, int y)> stands { get; init; }

   /// <summary>Most creatures of a party.</summary>
   public required int party_max { get; init; }

   /// <summary>The number of what happens to a move whose target fainted.</summary>
   public required int on_target_fainted { get; init; }
}

/// <summary>A phase at the end of a turn.</summary>
/// <param name="phase">Its kind's number.</param>
/// <param name="each">0: once per creature, 1: once.</param>
/// <param name="sources">The numbers of the sources whose hooks run, in order.</param>
internal sealed record EndPhase(int phase, int each, IReadOnlyList<int> sources);

/// <summary>The order of a turn.</summary>
internal sealed class TurnInfo
{
   /// <summary>The bracket of running away.</summary>
   public required int run { get; init; }

   /// <summary>The bracket of switching.</summary>
   public required int switching { get; init; }

   /// <summary>The bracket of using an item.</summary>
   public required int item { get; init; }

   /// <summary>The bracket of moves, or null when each move has its own.</summary>
   public required int? move { get; init; }

   /// <summary>The number of the rule for ties.</summary>
   public required int tie { get; init; }

   /// <summary>The number of the order creatures are sent out in.</summary>
   public required int send_order { get; init; }

   /// <summary>The number of the order of the start's hooks.</summary>
   public required int start_hooks { get; init; }

   /// <summary>The numbers of the sources of hooks, in order.</summary>
   public required IReadOnlyList<int> effect_order { get; init; }

   /// <summary>The phases at the end.</summary>
   public required IReadOnlyList<EndPhase> end { get; init; }

   /// <summary>Whether a phase is among the end's.</summary>
   public bool ends_with(string phase) => end.Any(e => TurnCompiler.END_PHASES[e.phase] == phase);
}

/// <summary>Checks the battle formats and the order of a turn.</summary>
internal static class TurnCompiler
{
   /// <summary>Most positions of a format.</summary>
   public const int MAX_POSITIONS = 6;

   /// <summary>Most sides of a format.</summary>
   public const int MAX_SIDES = 4;

   /// <summary>Fewest sides of a format.</summary>
   public const int MIN_SIDES = 2;

   /// <summary>Most parties of a battle.</summary>
   public const int MAX_PARTIES = 6;

   /// <summary>Most creatures that share experience.</summary>
   public const int MAX_BATTLERS = 24;

   /// <summary>Most attempts to run that count.</summary>
   public const int MAX_ESCAPE_ATTEMPTS = 255;

   /// <summary>Most phases at the end of a turn.</summary>
   public const int MAX_END_PHASES = 8;

   /// <summary>The lowest bracket.</summary>
   public const int MIN_BRACKET = -64;

   /// <summary>The highest bracket.</summary>
   public const int MAX_BRACKET = 63;

   /// <summary>The bracket that stands for each move's own priority.</summary>
   public const string MOVE_PRIORITY = "priority";

   /// <summary>Whom a move reaches.</summary>
   public static readonly IReadOnlyList<string> FORMAT_RANGES = ["all", "adjacent"];

   /// <summary>What happens to a move whose target fainted.</summary>
   public static readonly IReadOnlyList<string> ON_TARGET_FAINTED = ["redirect", "fail"];

   /// <summary>The sources of hooks, by number.</summary>
   public static readonly IReadOnlyList<string> SOURCES =
      ["status", "volatile", "side", "field", "weather", "passive", "item"];

   /// <summary>The kinds of end phases, by number.</summary>
   public static readonly IReadOnlyList<string> END_PHASES =
      ["weather", "battlers", "sides", "field", "regen", "delayed"];

   /// <summary>The phases every turn has once.</summary>
   public static readonly IReadOnlyList<string> ONCE_PHASES = ["weather", "sides", "field"];

   /// <summary>For whom a phase runs, by number.</summary>
   public static readonly IReadOnlyList<string> PHASE_EACH = ["battler", "once"];

   /// <summary>The phases that say for whom they run.</summary>
   public static readonly IReadOnlyList<string> EACH_PHASES = ["sides", "field"];

   /// <summary>The rules for ties, by number.</summary>
   public static readonly IReadOnlyList<string> TIE_RULES = ["random_byte", "position"];

   /// <summary>The orders creatures are sent out in, by number.</summary>
   public static readonly IReadOnlyList<string> SEND_ORDERS = ["foes_first", "position"];

   /// <summary>The orders of the hooks at the start, by number.</summary>
   public static readonly IReadOnlyList<string> SWITCH_IN_ORDERS = ["speed", "send_out"];

   private const string BATTLERS = "battlers";
   private const string DELAYED = "delayed";
   private const string DEFAULTS = """
      {
         "brackets": {"run": 30, "switch": 20, "item": 25, "move": "priority"},
         "tie": "random_byte",
         "end_of_turn": [{"run": "weather"}, {"run": "battlers"}, {"run": "sides"}, {"run": "field"}],
         "effect_order": ["status", "volatile", "side", "field", "weather", "passive", "item"],
         "switching": {"send_out": "foes_first", "switch_in": "speed"}
      }
      """;

   private static readonly HashSet<string> format_keys =
      ["name", "sides", "range", "layout", "stands", "party_max", "on_target_fainted"];

   private static readonly HashSet<string> turn_keys =
      ["brackets", "tie", "end_of_turn", "effect_order", "switching"];

   private static readonly HashSet<string> bracket_keys = ["run", "switch", "item", "move"];
   private static readonly HashSet<string> phase_keys = ["run", "sources", "each"];
   private static readonly HashSet<string> switching_keys = ["send_out", "switch_in"];

   /// <summary>The order of a turn of a battle that says nothing.</summary>
   public static JsonObject default_turn() => (JsonObject)JsonText.parse(DEFAULTS)!;

   /// <summary>Checks the formats.</summary>
   public static List<FormatInfo> compile_formats(JsonArray entries, string where, BattleTexts texts, int party_size)
   {
      return entries.Select((value, i) =>
      {
         string place = $"{where}: formats[{i}] ({shown((value as JsonObject)?.get("name"))})";
         return format(check_keys(value, format_keys, place), place, texts, party_size);
      }).ToList();
   }

   /// <summary>Checks the order of a turn.</summary>
   public static TurnInfo compile_turn(object? value, string where)
   {
      string place = $"{where}: turn";
      JsonObject usual = default_turn();
      JsonObject given = check_keys(value ?? new JsonObject(), turn_keys, place);
      JsonObject brackets = merged(usual.child("brackets")!,
                                   check_keys(given.get("brackets", new JsonObject()), bracket_keys,
                                              $"{place}.brackets"));
      int bracket(string key, string remark = "")
      {
         return integer(brackets.get(key), MIN_BRACKET, MAX_BRACKET, $"{place}.brackets.{key}{remark}");
      }

      (int run, int switching, int item) = (bracket("run"), bracket("switch"), bracket("item"));
      int? move = brackets.get("move") is MOVE_PRIORITY ? null : bracket("move", $" ('{MOVE_PRIORITY}' or a bracket)");
      List<int> order = sources(given.get("effect_order", usual["effect_order"]), $"{place}.effect_order", true);
      List<EndPhase> end = end_phases(given.get("end_of_turn", usual["end_of_turn"]), order, place);
      JsonObject changes = merged(usual.child("switching")!,
                                  check_keys(given.get("switching", new JsonObject()), switching_keys,
                                             $"{place}.switching"));
      return new TurnInfo
      {
         run = run, switching = switching, item = item, move = move,
         tie = choice(given.get("tie", usual["tie"]), TIE_RULES, $"{place}.tie"),
         send_order = choice(changes["send_out"], SEND_ORDERS, $"{place}.switching.send_out"),
         start_hooks = choice(changes["switch_in"], SWITCH_IN_ORDERS, $"{place}.switching.switch_in"),
         effect_order = order, end = end,
      };
   }

   /// <summary>An object with another one's entries over its own.</summary>
   public static JsonObject merged(JsonObject usual, JsonObject given)
   {
      JsonObject all = JsonValues.copy_object(usual);

      foreach ((string key, object? value) in given)
      {
         all[key] = value;
      }

      return all;
   }

   private static List<EndPhase> end_phases(object? value, List<int> order, string place)
   {
      if (value is not JsonArray { Count: >= 1 and <= MAX_END_PHASES } phases)
      {
         throw new ManifestError($"{place}.end_of_turn: a list of 1-{MAX_END_PHASES} phases");
      }

      List<EndPhase> end = [];

      for (int i = 0; i < phases.Count; i++)
      {
         end.Add(end_phase(phases[i], order, $"{place}.end_of_turn[{i}]"));
      }

      int times(string phase) => end.Count(e => END_PHASES[e.phase] == phase);

      if (ONCE_PHASES.FirstOrDefault(phase => times(phase) != 1) is string wrong)
      {
         throw new ManifestError($"{place}.end_of_turn: the {wrong} phase must appear exactly once (the {wrong} " +
                                 "countdowns run in it)");
      }

      if (times(BATTLERS) == 0)
      {
         throw new ManifestError($"{place}.end_of_turn: needs a battlers phase (the residual hooks)");
      }

      return times(DELAYED) <= 1
         ? end
         : throw new ManifestError($"{place}.end_of_turn: the {DELAYED} phase may appear only once");
   }

   private static EndPhase end_phase(object? value, List<int> order, string place)
   {
      JsonObject entry = check_keys(value, phase_keys, place);
      int kind = choice(entry.get("run"), END_PHASES, $"{place}.run");
      string run = END_PHASES[kind];

      if (entry.ContainsKey("sources") && run != BATTLERS)
      {
         throw new ManifestError($"{place}.sources: only a battlers phase lists sources");
      }

      if (entry.ContainsKey("each") && !EACH_PHASES.Contains(run))
      {
         throw new ManifestError($"{place}.each: only a sides or field phase says for whom its residual runs");
      }

      List<int> own = entry.ContainsKey("sources") ? sources(entry["sources"], $"{place}.sources", false) : order;
      return new EndPhase(kind, choice(entry.get("each", PHASE_EACH[0]), PHASE_EACH, $"{place}.each"),
                          run == BATTLERS ? own : []);
   }

   private static List<int> sources(object? value, string where, bool must_have_all)
   {
      if (value is not JsonArray { Count: > 0 } names)
      {
         throw new ManifestError($"{where}: a non-empty list of {string.Join(", ", SOURCES)}");
      }

      List<int> found = names.Select(name => choice(name, SOURCES, where)).ToList();

      if (found.Distinct().Count() != found.Count)
      {
         throw new ManifestError($"{where}: a source is listed twice");
      }

      List<string> missing = SOURCES.Where((_, i) => !found.Contains(i)).ToList();
      return !must_have_all || missing.Count == 0
         ? found
         : throw new ManifestError($"{where}: must list every source (missing {string.Join(", ", missing)}): a " +
                                   "source left out would never run its handlers");
   }

   private static FormatInfo format(JsonObject entry, string place, BattleTexts texts, int party_size)
   {
      if (entry.get("sides") is not JsonArray { Count: >= MIN_SIDES and <= MAX_SIDES } given)
      {
         throw new ManifestError($"{place}.sides: 2-4 lists of positions");
      }

      List<List<int>> sides = [];
      Dictionary<int, int> side_of = [];

      for (int side = 0; side < given.Count; side++)
      {
         if (given[side] is not JsonArray { Count: > 0 } positions)
         {
            throw new ManifestError($"{place}.sides[{side}]: a non-empty list of positions");
         }

         sides.Add([]);

         foreach (object? value in positions)
         {
            int at = integer(value, 0, MAX_POSITIONS - 1, $"{place}.sides[{side}]");
            sides[side].Add(at);

            if (!side_of.TryAdd(at, side))
            {
               throw new ManifestError($"{place}: position {at} is on two sides");
            }
         }
      }

      int count = side_of.Count;

      if (side_of.Keys.Max() != count - 1)
      {
         throw new ManifestError($"{place}: positions must be 0..{count - 1}");
      }

      int[] reach = reach_of(entry.get("range", FORMAT_RANGES[0]), sides, side_of, place);

      if (entry.get("layout", new JsonArray()) is not JsonArray layout || layout.Count != count)
      {
         throw new ManifestError($"{place}.layout: one [x, y] per position");
      }

      List<(int, int)> places = points(layout, $"{place}.layout");
      object? given_stands = entry.get("stands", new JsonArray(sides.Select(side => layout[side[0]])));

      if (given_stands is not JsonArray stands || stands.Count != sides.Count ||
          stands.Any(stand => stand is not JsonArray { Count: PAIR }))
      {
         throw new ManifestError($"{place}.stands: one [x, y] per side");
      }

      return new FormatInfo
      {
         positions = count, sides = sides.Count, reach = reach, layout = places,
         side_of = Enumerable.Range(0, MAX_POSITIONS).Select(at => side_of.GetValueOrDefault(at)).ToList(),
         stands = points(stands, $"{place}.stands"),
         on_target_fainted = position(ON_TARGET_FAINTED, entry.get("on_target_fainted", ON_TARGET_FAINTED[0])) is
            >= 0 and int rule
            ? rule
            : throw new ManifestError($"{place}.on_target_fainted: {string.Join(" or ", ON_TARGET_FAINTED)}"),
         name = texts.text(entry.get("name"), $"{place}.name"),
         party_max = integer(entry.get("party_max", (long)party_size), 1, party_size, $"{place}.party_max"),
      };
   }

   private static List<(int, int)> points(JsonArray given, string where)
   {
      // A text in place of a point is refused for its first letter, as the engine's tools do.
      List<JsonArray> all = given.Select(value => value switch
      {
         JsonArray { Count: >= PAIR } point => point,
         string { Length: > 0 } text => new JsonArray { text[..1], text },
         _ => throw new ManifestError($"{where}: [x, y]"),
      }).ToList();

      // Every x is checked before the first y, as the engine's tools do.
      List<int> left = all.Select(point => integer(point[0], 0, U8_MAX, where)).ToList();
      return left.Zip(all, (x, point) => (x, integer(point[1], 0, U8_MAX, where))).ToList();
   }

   private static int[] reach_of(object? range, List<List<int>> sides, Dictionary<int, int> side_of, string place)
   {
      int[] reach = new int[MAX_POSITIONS];

      for (int from = 0; from < side_of.Count; from++)
      {
         for (int to = 0; to < side_of.Count; to++)
         {
            if (from != to && reaches(range, sides, side_of, from, to, place))
            {
               reach[from] |= 1 << to;
            }
         }
      }

      return reach;
   }

   private static bool reaches(object? range, List<List<int>> sides, Dictionary<int, int> side_of, int from, int to,
                               string place)
   {
      if (range is "all")
      {
         return true;
      }

      if (range is not "adjacent")
      {
         throw new ManifestError($"{place}.range: {string.Join(" or ", FORMAT_RANGES)}");
      }

      if (sides.Count != PAIR || sides[0].Count != sides[1].Count)
      {
         throw new ManifestError($"{place}: adjacent range needs two sides of equal size");
      }

      List<int> own = sides[side_of[from]];
      List<int> other = sides[side_of[to]];
      int here = own.IndexOf(from);
      int there = other.IndexOf(to);

      // The sides face each other, so the other side is counted from its far end.
      return own == other ? Math.Abs(here - there) == 1 : Math.Abs(own.Count - 1 - here - there) <= 1;
   }
}
