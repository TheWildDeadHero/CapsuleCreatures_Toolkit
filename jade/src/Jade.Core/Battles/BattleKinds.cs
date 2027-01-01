using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>A kind of named battle entries.</summary>
/// <param name="key">Its list in the manifests.</param>
/// <param name="singular">What one is called; also the word a game can rename.</param>
/// <param name="is_logic">Whether effect logic names them.</param>
internal sealed record BattleKind(string key, string singular, bool is_logic);

/// <summary>The kinds of battle entries, and what a new one starts with.</summary>
internal static class BattleKinds
{
   public const string TYPES = "types";
   public const string CATEGORIES = "categories";
   public const string MOVES = "moves";
   public const string SPECIES = "species";
   public const string PARTIES = "parties";
   public const string PRESENTERS = "presenters";
   public const string PASSIVES = "passives";
   public const string ITEMS = "items";
   public const string STATUSES = "statuses";
   public const string WEATHERS = "weathers";
   public const string TRAITS = "traits";
   public const string FORMATS = "formats";

   /// <summary>The base value a new stat or creature starts with.</summary>
   public const long NEW_BASE_STAT = 50;

   /// <summary>What a new move costs of a resource, or gives.</summary>
   public const long NEW_RESOURCE_BASE = 10;

   /// <summary>Every kind, in the order the editor lists them.</summary>
   public static readonly IReadOnlyList<BattleKind> ALL =
   [
      new(TYPES, "type", true), new(CATEGORIES, "category", true), new(MOVES, "move", true),
      new(SPECIES, "species", true), new(PARTIES, "party", false), new(PRESENTERS, "presenter", false),
      new(PASSIVES, "passive", true), new(ITEMS, "item", true), new(STATUSES, "status", true),
      new(WEATHERS, "weather", true), new(TRAITS, "trait", false), new(FORMATS, "format", false),
   ];

   private const string NEW_ENTRIES = """
      {
         "types": {"color": 0},
         "categories": {},
         "moves": {"type": null, "category": null, "power": 50},
         "species": {"types": [null], "base": null, "passives": [], "growth": null, "exp_yield": 50, "learnset": []},
         "parties": {"presenters": [], "reward": 0, "members": []},
         "presenters": {"intro": "{party} challenges you!"},
         "passives": {},
         "items": {},
         "statuses": {"texts": {"inflicted": "{user} was afflicted!", "cured": "{user} recovered.",
                                "already": "{user} is already afflicted!"}},
         "weathers": {"turns": 5, "texts": {"started": "The weather changed!", "continues": "The weather continues.",
                                            "ended": "The weather cleared."}},
         "traits": {},
         "formats": {"sides": [[0], [1]], "range": "all", "layout": [[64, 92], [176, 52]]}
      }
      """;

   private static readonly JsonObject new_entries = (JsonObject)JsonText.parse(NEW_ENTRIES)!;

   /// <summary>What a new entry of a kind starts with.</summary>
   public static JsonObject new_entry(string kind) => JsonValues.copy_object(new_entries.child(kind) ?? []);

   /// <summary>A kind.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static BattleKind of(string kind)
   {
      return ALL.FirstOrDefault(one => one.key == kind) ?? throw new DocumentError(
         $"unknown kind {JsonText.repr(kind)} (kinds: {string.Join(", ", ALL.Select(one => one.key))})");
   }

   /// <summary>What one entry of a kind is called.</summary>
   public static string singular(string kind) => ALL.FirstOrDefault(one => one.key == kind)?.singular ?? kind;
}

/// <summary>The battle files a game starts with: one type, one trait, neutral messages and rules.</summary>
internal static class BlankBattle
{
   private const string TEMPLATE = "blank";

   /// <summary>The battle manifest.</summary>
   public static JsonObject battle => made("battle.json");

   /// <summary>The structure manifest.</summary>
   public static JsonObject structure => made("structure.json");

   /// <summary>The ruleset.</summary>
   public static JsonObject ruleset => made("ruleset.json");

   private static JsonObject made(string file)
   {
      JsonObject template = read("template.json");
      JsonObject data = read(file);
      data[Given.EDITOR] = new JsonObject
      {
         ["template"] = new JsonObject { ["id"] = template.get("id"), ["version"] = template.get("version") },
      };
      return data;
   }

   private static JsonObject read(string file)
   {
      return (JsonObject)JsonText.parse(Games.BuiltInFiles.text($"{TEMPLATE}/{file}"))!;
   }
}
