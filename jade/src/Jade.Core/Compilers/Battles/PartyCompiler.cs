using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>What parties are checked against.</summary>
internal sealed class PartyScope
{
   /// <summary>The compiled species.</summary>
   public required IReadOnlyList<SpeciesInfo> species { get; init; }

   /// <summary>The moves.</summary>
   public required NameIndex moves { get; init; }

   /// <summary>The items.</summary>
   public required NameIndex items { get; init; }

   /// <summary>The traits.</summary>
   public required NameIndex traits { get; init; }

   /// <summary>The presenters.</summary>
   public required NameIndex presenters { get; init; }

   /// <summary>The rules.</summary>
   public required RulesInfo rules { get; init; }

   /// <summary>The record's layout.</summary>
   public required RecordLayout layout { get; init; }

   /// <summary>The passive slots.</summary>
   public required IReadOnlyList<PassiveSlot> slots { get; init; }

   /// <summary>The AI profiles.</summary>
   public required AiProfiles profiles { get; init; }
}

/// <summary>Checks the parties of opponents.</summary>
internal static class PartyCompiler
{
   /// <summary>Most items a party uses.</summary>
   public const int MAX_ITEMS = 4;

   /// <summary>Most presenters of a party.</summary>
   public const int MAX_PRESENTERS = 2;

   private static readonly HashSet<string> party_keys =
      ["name", "presenters", "reward", "rank", "escape", "ai", "members", "items"];

   private static readonly HashSet<string> member_keys =
      ["species", "level", "moves", "item", "passive", "genes", "trait"];

   /// <summary>Checks the parties.</summary>
   public static List<PartyInfo> compile(JsonArray entries, PartyScope scope, string where, BattleTexts texts)
   {
      return entries.Select((value, i) =>
      {
         string place = $"{where}: parties[{i}] ({shown((value as JsonObject)?.get("name"))})";
         return party(check_keys(value, party_keys, place), scope, place, texts);
      }).ToList();
   }

   private static PartyInfo party(JsonObject entry, PartyScope scope, string place, BattleTexts texts)
   {
      List<MemberInfo> members = list_of(entry, "members").Select((value, i) =>
      {
         string at = $"{place}.members[{i}]";
         return member(check_keys(value, member_keys, at), scope, at);
      }).ToList();

      if (members.Count > scope.layout.party_size)
      {
         throw new ManifestError($"{place}.members: at most {scope.layout.party_size} creatures (the layout's " +
                                 "party_size)");
      }

      int profile = scope.profiles.of_party(entry.get("ai"), place);

      if (entry.get("presenters", new JsonArray()) is not JsonArray { Count: <= MAX_PRESENTERS } presenters)
      {
         throw new ManifestError($"{place}.presenters: at most {MAX_PRESENTERS} presenter names");
      }

      if (presenters.Distinct().Count() != presenters.Count)
      {
         throw new ManifestError($"{place}.presenters: a presenter is listed twice");
      }

      List<int> shown_ids = presenters.Select(name => scope.presenters.of(name, $"{place}.presenters")).ToList();
      bool escape = flag(entry, "escape", true, place);

      if (entry.get("items", new JsonArray()) is not JsonArray { Count: <= MAX_ITEMS } used)
      {
         throw new ManifestError($"{place}.items: at most {MAX_ITEMS} item names");
      }

      List<int> items = used.Select(name => scope.items.of(name, $"{place}.items")).ToList();
      return new PartyInfo
      {
         name = texts.text(entry.get("name"), $"{place}.name"), members = members, profile = profile,
         presenters = [.. shown_ids, .. Enumerable.Repeat(NONE8, MAX_PRESENTERS - shown_ids.Count)],
         reward = integer(entry.get("reward", 0L), 0, U16_MAX, $"{place}.reward"),
         rank = integer(entry.get("rank", 1L), 0, scope.rules.rank_max, $"{place}.rank"),
         flags = escape ? 0 : PartyInfo.NO_ESCAPE,
         items = [.. items, .. Enumerable.Repeat(0, MAX_ITEMS - items.Count)], item_names = used,
      };
   }

   private static MemberInfo member(JsonObject entry, PartyScope scope, string at)
   {
      int slots = scope.layout.move_slots;

      if (entry.get("moves", new JsonArray()) is not JsonArray given || given.Count > slots)
      {
         throw new ManifestError($"{at}.moves: up to {slots} (the layout's move_slots)");
      }

      List<int> moves = given.Select(name => scope.moves.of(name, $"{at}.moves")).ToList();
      int species = position(scope.species.Select(one => one.name).ToList(), entry.get("species"));

      if (species < 0)
      {
         throw new ManifestError($"{at}: unknown species {quote(entry.get("species"))}");
      }

      return new MemberInfo(
         species, is_true(entry.get("item")) ? scope.items.of(entry["item"], $"{at}.item") : NONE16,
         [.. moves, .. Enumerable.Repeat(NONE16, LayoutCompiler.MAX_MOVE_SLOTS - moves.Count)],
         integer(entry.get("level"), 1, scope.rules.level_max, $"{at}.level"),
         SpeciesCompiler.slot_of(entry.get("passive", 0L), scope.slots, $"{at}.passive"),
         integer(entry.get("genes", 0L), 0, scope.layout.highest_value("stat_genes"), $"{at}.genes"),
         is_true(entry.get("trait")) ? scope.traits.of(entry["trait"], $"{at}.trait") : 0);
   }
}
