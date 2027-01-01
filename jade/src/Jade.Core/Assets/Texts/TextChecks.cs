using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Texts;

/// <summary>Checks texts that are shown in 8 x 8 cells, and sets text assets.</summary>
public static class TextChecks
{
   /// <summary>Cells across the screen.</summary>
   public const int SCREEN_COLUMNS = 30;

   /// <summary>What a message that is an error starts with.</summary>
   public const string ERROR = "error:";

   /// <summary>What is wrong with a text: characters the page lacks, lines too long, too many lines.</summary>
   /// <param name="text">The text.</param>
   /// <param name="columns">Cells a line has.</param>
   /// <param name="rows">Lines there are, or null when that doesn't matter.</param>
   /// <param name="page">The code page, or null for the engine's.</param>
   public static List<string> check(string text, int columns = SCREEN_COLUMNS, int? rows = null, CodePage? page = null)
   {
      page ??= CodePage.DEFAULT;
      List<string> found = [];
      List<string> missing = PageText.unmapped(page, text).Order(PythonText.order).ToList();

      if (missing.Count > 0)
      {
         found.Add($"{ERROR} not in the code page {JsonText.repr(page.id)}: " +
                   string.Join(' ', missing.Select(c => JsonText.repr(c))));
      }

      string[] lines = text.Split('\n');

      for (int i = 0; i < lines.Length; i++)
      {
         if (PageText.cells(page, lines[i]).Count is int width && width > columns)
         {
            found.Add($"line {i + 1} is {width} characters; {columns} fit");
         }
      }

      if (lines.Length > rows)
      {
         found.Add($"{lines.Length} lines; {rows} fit");
      }

      return found;
   }

   /// <summary>Sets a text asset's text; a new key makes a new asset.</summary>
   public static void set_text(Document manifest, string key, string text)
   {
      if (manifest.find_asset(key) is not JsonObject asset)
      {
         manifest.add_asset(new JsonObject { ["key"] = key, ["kind"] = "text", ["text"] = text });
         return;
      }

      if (asset.text("kind") != "text")
      {
         throw new DocumentError($"{JsonText.repr(key)} is a {Compilers.PythonValues.text_of(asset.get("kind"))}, not a text");
      }

      asset["text"] = text;
   }
}
