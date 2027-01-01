using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>What is typed for trials of growth.</summary>
internal static class GrowthTexts
{
   /// <summary>Reads "role=number" and "role.stat=number", with spaces between.</summary>
   public static JsonObject assignments(string text)
   {
      JsonObject roles = [];

      foreach (string word in text.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries))
      {
         string[] parts = word.Split('=');

         if (parts.Length != 2 || Fields.typed(parts[1]) is not long value)
         {
            throw new DocumentError($"roles: ROLE=NUMBER or ROLE.STAT=NUMBER (got {JsonText.repr(word)})");
         }

         string[] role = parts[0].Split('.', 2);

         if (role.Length == 1)
         {
            roles[role[0]] = value;
         }
         else
         {
            roles.child_or_new(role[0])[role[1]] = value;
         }
      }

      return roles;
   }
}
