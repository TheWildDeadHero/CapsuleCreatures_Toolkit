using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Battles;

/// <summary>Encodes a battle's texts with the game's code page, terms and field placeholders.</summary>
/// <param name="page">The code page.</param>
/// <param name="terms">The words of each concept, or null.</param>
/// <param name="field">The game's own placeholders, which the printer fills in, or null.</param>
internal sealed class BattleTexts(CodePage page, JsonObject? terms = null,
                                  IReadOnlyDictionary<string, int>? field = null)
{
   private readonly Dictionary<string, int> known = new(TextCodes.BATTLE_PLACEHOLDERS.Concat(field ?? NONE));

   /// <summary>The game's code page.</summary>
   public CodePage page { get; } = page;

   private static IReadOnlyDictionary<string, int> NONE => new Dictionary<string, int>();

   /// <summary>The codes of a text without terms.</summary>
   public List<int> text(object? value, string where, params IEnumerable<string> placeholders)
   {
      return page.encode(value, where,
                         new TextRules { placeholders = [.. placeholders], known = TextCodes.BATTLE_PLACEHOLDERS });
   }

   /// <summary>The codes of a text that may name concepts, and some placeholders.</summary>
   public List<int> term_text(object? value, string where, params IEnumerable<string> placeholders)
   {
      return page.encode(value, where, new TextRules
      {
         placeholders = [.. placeholders, .. (field ?? NONE).Keys], known = known, terms = terms,
      });
   }
}
