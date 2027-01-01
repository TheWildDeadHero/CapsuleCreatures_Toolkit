using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Content;

/// <summary>The members of a party and the presenters that show it.</summary>
internal static class PartyEdits
{
   public const string MEMBERS = "members";
   public const string PRESENTERS = "presenters";
   public const string SPECIES = "species";
   public const string LEVEL = "level";

   /// <summary>Adds a creature to a party.</summary>
   /// <returns>Its place.</returns>
   public static int add(BattleProject project, string party, string species, long level)
   {
      if (!project.names(BattleKinds.SPECIES).Contains(species))
      {
         throw new DocumentError($"no species {JsonText.repr(species)}");
      }

      JsonArray members = BattleEntries.entry(project, BattleKinds.PARTIES, party).array_or_new(MEMBERS);

      if (members.Count >= Record.party_size(project))
      {
         throw new DocumentError(
            $"a party has at most {Record.party_size(project)} members (the record layout's party_size)");
      }

      LevelRules.check(project, level);
      members.Add(new JsonObject { [SPECIES] = species, [LEVEL] = level });
      return members.Count - 1;
   }

   /// <summary>Takes a creature out of a party.</summary>
   public static void remove(BattleProject project, string party, int index)
   {
      JsonArray? members = BattleEntries.entry(project, BattleKinds.PARTIES, party).array(MEMBERS);

      if (members is null || index < 0 || index >= members.Count)
      {
         throw new DocumentError($"{party} has no member {index}");
      }

      members.RemoveAt(index);
   }

   /// <summary>Shows a party with one more presenter.</summary>
   public static void attach(BattleProject project, string party, string presenter)
   {
      BattleEntries.entry(project, BattleKinds.PRESENTERS, presenter);
      JsonArray shown = BattleEntries.entry(project, BattleKinds.PARTIES, party).array_or_new(PRESENTERS);

      if (shown.Contains(presenter))
      {
         throw new DocumentError($"{party} already shows {presenter}");
      }

      if (shown.Count >= PartyCompiler.MAX_PRESENTERS)
      {
         throw new DocumentError($"a party shows at most {PartyCompiler.MAX_PRESENTERS} presenters");
      }

      shown.Add(presenter);
   }

   /// <summary>No longer shows a party with a presenter.</summary>
   public static void detach(BattleProject project, string party, string presenter)
   {
      if (BattleEntries.entry(project, BattleKinds.PARTIES, party).array(PRESENTERS)?.Remove(presenter) != true)
      {
         throw new DocumentError($"{party} does not show {presenter}");
      }
   }
}
