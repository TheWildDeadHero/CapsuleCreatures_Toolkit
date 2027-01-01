using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>How creatures are recruited.</summary>
internal sealed class RecruitInfo
{
   /// <summary>Checks an attempt needs.</summary>
   public required int checks { get; init; }

   /// <summary>The number of the species field that is the rate, or none.</summary>
   public required int rate_field { get; init; }

   /// <summary>The rates there can be.</summary>
   public required Bounds rate_range { get; init; }

   /// <summary>The bonus of no status and of every status.</summary>
   public required IReadOnlyList<int> status_bonus { get; init; }

   /// <summary>The rules for refusals, a bit each.</summary>
   public required int flags { get; init; }

   /// <summary>What a recruited creature keeps, a bit each.</summary>
   public required int keep { get; init; }

   /// <summary>The number of the role that takes the used item, or none.</summary>
   public required int item_role { get; init; }

   /// <summary>The number of each moment's message, or none.</summary>
   public required IReadOnlyList<int> messages { get; init; }

   /// <summary>The numbers of the messages after a failed attempt, by its passed checks.</summary>
   public required IReadOnlyList<int> break_free { get; init; }

   /// <summary>The names of all those messages.</summary>
   public required IReadOnlyList<string> message_names { get; init; }

   /// <summary>The bonuses there can be.</summary>
   public Bounds bonus_range => new(status_bonus.Min(), status_bonus.Max());
}

/// <summary>Checks the rules for recruiting.</summary>
internal static class RecruitCompiler
{
   /// <summary>The structure's key of the rules.</summary>
   public const string KEY = "recruit";

   /// <summary>Most checks of an attempt.</summary>
   public const int MAX_CHECKS = 8;

   /// <summary>The ruleset's pipeline of the odds.</summary>
   public const string PIPELINE = "recruit_odds";

   /// <summary>The word for no status.</summary>
   public const string NO_STATUS = "none";

   /// <summary>The moments, by number.</summary>
   public static readonly IReadOnlyList<string> MOMENTS =
      ["check", "recruited", BROKE_FREE, "refused", "blocked", "no_room", "to_party", "to_storage"];

   /// <summary>The moments with one message.</summary>
   public static readonly IReadOnlyList<string> MESSAGE_MOMENTS = MOMENTS.Where(name => name != BROKE_FREE).ToList();

   /// <summary>What a recruited creature can keep, by bit.</summary>
   public static readonly IReadOnlyList<string> KEEPS = ["hp", "status", "resources"];

   /// <summary>The rules for creatures that have an owner, by number.</summary>
   public static readonly IReadOnlyList<string> OWNED = ["refuse", "allow"];

   /// <summary>The refusals that can use up the item, with their bits.</summary>
   public static readonly OrderedDictionary<string, int> REFUSALS = new()
   {
      ["refused"] = 1, ["blocked"] = 2, ["no_room"] = 3,
   };

   private const string BROKE_FREE = "broke_free";
   private const string VALUE = "value";

   private static readonly HashSet<string> keys =
   [
      "checks", "rate", "status_bonus", "owned", "refusal_consumes", "keep", "item_role", "messages", "break_free",
      "allow_eggs",
   ];

   private static readonly HashSet<string> message_keys = [.. MESSAGE_MOMENTS];

   /// <summary>Checks the rules; null: nothing can be recruited.</summary>
   /// <param name="value">The section, or null.</param>
   /// <param name="statuses">The names of the statuses.</param>
   /// <param name="fields">The species fields.</param>
   /// <param name="layout">The record's layout.</param>
   /// <param name="item_count">The number of items.</param>
   /// <param name="messages">The battle's messages, by number.</param>
   /// <param name="pipelines">The names of the ruleset's pipelines.</param>
   /// <param name="where">The structure's file.</param>
   public static RecruitInfo? compile(object? value, IReadOnlyList<string> statuses, IReadOnlyList<SpeciesField> fields,
                                      RecordLayout layout, int item_count, IReadOnlyList<string?> messages,
                                      IReadOnlyCollection<string> pipelines, string where)
   {
      if (value is null)
      {
         return null;
      }

      string place = $"{where}: {KEY}";
      JsonObject given = check_keys(value, keys, place);

      if (!pipelines.Contains(PIPELINE))
      {
         throw new ManifestError($"{place}: the checks draw against the ruleset's {PIPELINE} pipeline; the ruleset " +
                                 "has none");
      }

      int checks = integer(given.get("checks"), 1, MAX_CHECKS, $"{place}.checks");
      int rate = rate_of(given.get("rate"), fields, place);
      List<int> bonus = bonus_of(given.get("status_bonus", new JsonObject()), statuses, place);
      int owned = position(OWNED, given.get("owned", OWNED[0]));

      if (owned < 0)
      {
         throw new ManifestError($"{place}.owned: one of {string.Join(", ", OWNED)}");
      }

      List<string> consumes = names_of(given.get("refusal_consumes", new JsonArray()), REFUSALS.Keys,
                                       $"{place}.refusal_consumes");
      List<string> keep = names_of(given.get("keep", new JsonArray(KEEPS)), KEEPS, $"{place}.keep");
      int role = role_of(given.get("item_role"), layout, item_count, place);
      JsonObject shown_messages = check_keys(given.get("messages", new JsonObject()), message_keys,
                                             $"{place}.messages");
      List<int> moments = MOMENTS.Select(moment => shown_messages.ContainsKey(moment)
         ? message_id(shown_messages[moment], messages, $"{place}.messages.{moment}")
         : NONE8).ToList();
      object? free = given.get("break_free", new JsonArray());

      if ((free is string one ? new JsonArray([one]) : free) is not JsonArray { Count: <= MAX_CHECKS } steps)
      {
         throw new ManifestError($"{place}.break_free: a message key or a list of at most {MAX_CHECKS}");
      }

      List<int> free_ids = steps.Select((name, i) => message_id(name, messages, $"{place}.break_free[{i}]")).ToList();
      return new RecruitInfo
      {
         checks = checks, rate_field = rate, status_bonus = bonus, item_role = role, messages = moments,
         rate_range = new Bounds(0, rate == NONE8 ? 0 : fields[rate].max),
         flags = owned | consumes.Sum(name => 1 << REFUSALS[name]),
         keep = keep.Sum(name => 1 << position(KEEPS, name)), break_free = free_ids,
         message_names = MOMENTS.Where(shown_messages.ContainsKey).Select(moment => shown_messages[moment])
            .Concat(steps).Cast<string>().ToList(),
      };
   }

   /// <summary>The placeholder the messages of recruiting may have beside the usual ones.</summary>
   public static Dictionary<string, HashSet<string>> message_arguments(RecruitInfo? recruit)
   {
      return (recruit?.message_names ?? []).Distinct().ToDictionary(name => name, _ => new HashSet<string> { VALUE });
   }

   /// <summary>The engine's table.</summary>
   public static List<string> write(RecruitInfo? recruit)
   {
      static string none(int count) => string.Join(", ", Enumerable.Repeat("0xFF", count));

      if (recruit is null)
      {
         return
         [
            "const RecruitData kRecruit = {nullptr, 0, 0xFF, 0, 0, 0xFF, 0, " +
            $"{{{none(MOMENTS.Count)}}}, {{{none(MAX_CHECKS)}}}}};",
         ];
      }

      IEnumerable<int> free = recruit.break_free.Concat(
         Enumerable.Repeat(NONE8, MAX_CHECKS - recruit.break_free.Count));
      return
      [
         "namespace", "{",
         $"const uint8_t kRecruitStatusBonus[] = {{{string.Join(", ", recruit.status_bonus)}}};", "} // namespace",
         $"const RecruitData kRecruit = {{kRecruitStatusBonus, {recruit.checks}, {recruit.rate_field}, " +
         $"0x{recruit.keep:X2}, {recruit.flags}, {recruit.item_role}, {recruit.break_free.Count}, " +
         $"{{{string.Join(", ", recruit.messages)}}}, {{{string.Join(", ", free)}}}}};",
         $"static_assert({MOMENTS.Count} == kRecruitMoments && {MAX_CHECKS} == kMaxBreakFreeMessages);",
      ];
   }

   /// <summary>The number of a message the battle has.</summary>
   public static int message_id(object? name, IReadOnlyList<string?> messages, string where)
   {
      int index = position(messages, name);
      return index >= 0
         ? index
         : throw new ManifestError($"{where}: {quote(name)} is not one of the battle's messages");
   }

   private static int rate_of(object? name, IReadOnlyList<SpeciesField> fields, string place)
   {
      List<string> names = fields.Select(field => field.name).ToList();
      return name is null ? NONE8
         : position(names, name) is >= 0 and int index ? index
         : throw new ManifestError($"{place}.rate: {quote(name)} is not a species field (species_fields: " +
                                   $"{listed(names)})");
   }

   private static List<int> bonus_of(object? value, IReadOnlyList<string> statuses, string place)
   {
      if (value is not JsonObject given)
      {
         throw new ManifestError($"{place}.status_bonus: an object of status name -> bonus");
      }

      if (given.Keys.FirstOrDefault(key => key != NO_STATUS && !statuses.Contains(key)) is string wrong)
      {
         throw new ManifestError($"{place}.status_bonus: {quote(wrong)} is not a status (or {quote(NO_STATUS)})");
      }

      long none = integer(given.get(NO_STATUS, 0L), 0, U8_MAX, $"{place}.status_bonus.none");
      return
      [
         (int)none,
         .. statuses.Select(name => integer(given.get(name, none), 0, U8_MAX, $"{place}.status_bonus.{name}")),
      ];
   }

   private static List<string> names_of(object? value, IReadOnlyList<string> allowed, string where)
   {
      return value is JsonArray names && names.All(name => position(allowed, name) >= 0) &&
         names.Distinct().Count() == names.Count
         ? names.Cast<string>().ToList()
         : throw new ManifestError($"{where}: a list of {string.Join(", ", allowed)} (each once)");
   }

   private static int role_of(object? name, RecordLayout layout, int item_count, string place)
   {
      if (name is null)
      {
         return NONE8;
      }

      if (name is not string text || layout.find(text) is not RoleShape shape)
      {
         throw new ManifestError($"{place}.item_role: {quote(name)} is not a role the layout stores");
      }

      return layout.highest_value(text) >= item_count
         ? shape.id
         : throw new ManifestError($"{place}.item_role: {quote(name)} holds values up to " +
                                   $"{layout.highest_value(text)}; the items need {item_count}");
   }
}
