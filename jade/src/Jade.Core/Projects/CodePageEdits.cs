using System.Globalization;
using System.Text;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Text;

namespace Jade.Core.Projects;

/// <summary>Changes to a game's code page. Each runs inside an edit of the page's document.</summary>
internal static class CodePageEdits
{
   /// <summary>The largest code that can have a character; those above are controls.</summary>
   public const int LAST_CODE = TextCodes.MAX_GLYPH;

   private const string FOLDER = "data/text";
   private const string SUFFIX = ".codepage.json";
   private const string ENGINE_PAGE = "assets/text/ascii.codepage.json";

   /// <summary>A code as code pages write it.</summary>
   public static string key_of(int code) => $"0x{code:X2}";

   /// <summary>Checks a page's data.</summary>
   /// <exception cref="DocumentError">The page breaks a rule.</exception>
   public static CodePage check(JsonObject data)
   {
      try
      {
         return new CodePage(data, data.get("id", "code page") as string ?? JsonText.repr(data.get("id")));
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>Gives a code a character.</summary>
   public static void set_code(Document page, int code, string character)
   {
      check_code(code);
      take_out(page.data, code);
      JsonObject single = page.data.child_or_new("map");
      single[key_of(code)] = character.Normalize(NormalizationForm.FormC);
      JsonObject sorted = [];

      foreach ((string key, object? value) in single.OrderBy(entry => code_of(entry.Key) ?? 0))
      {
         sorted[key] = value;
      }

      page.data["map"] = sorted;
      check(page.data);
   }

   /// <summary>Leaves a code without a character.</summary>
   public static void unset_code(Document page, int code)
   {
      check_code(code);

      if (!take_out(page.data, code))
      {
         throw new DocumentError($"code {key_of(code)} has no character");
      }

      check(page.data);
   }

   /// <summary>Writes a text with the codes of another one.</summary>
   /// <param name="page">The page.</param>
   /// <param name="text">The text.</param>
   /// <param name="target">What it is written as, or null to forget it.</param>
   public static void set_alias(Document page, string text, string? target)
   {
      string normal = text.Normalize(NormalizationForm.FormC);
      JsonObject aliases = page.data.child_or_new("aliases");

      if (target is not null)
      {
         aliases[normal] = target.Normalize(NormalizationForm.FormC);
      }
      else if (!aliases.Remove(normal))
      {
         throw new DocumentError($"{JsonText.repr(normal)} has no alias");
      }

      check(page.data);
   }

   /// <summary>Gives a game its own copy of the engine's page. Runs inside an edit of the project.</summary>
   public static void give_own(Document project)
   {
      JsonObject data = JsonText.load(Path.Combine(EngineFolder.required, ENGINE_PAGE));
      string language = check(data).id;

      if (project.data.get("text", new JsonObject()) is not JsonObject text)
      {
         throw new DocumentError("the project's \"text\" must be an object");
      }

      project.data["text"] = text;
      JsonObject pages = text.child_or_new("code_pages");

      if (pages.ContainsKey(language))
      {
         throw new DocumentError($"the project already has a code page for {JsonText.repr(language)} " +
                                 $"({pages.text(language)}); replace it to import another");
      }

      string file = $"{FOLDER}/{language}{SUFFIX}";
      string path = Path.Combine(ProjectManifest.game_folder(project), file);
      Directory.CreateDirectory(Path.GetDirectoryName(path)!);
      data["id"] = language;
      JsonText.save(path, data);
      pages[language] = file;
      text["language"] = language;
   }

   /// <summary>Why the game's fonts do not fit a page, or null.</summary>
   public static string? font_problem(Document project, CodePage page)
   {
      try
      {
         HashSet<string> characters = [];

         foreach (string file in GameTexts.font_files(project))
         {
            List<string> more = CellFont.parse(file).Keys.ToList();
            List<string> twice = more.Where(characters.Contains).Select(label).ToList();

            if (twice.Count > 0)
            {
               return $"{Path.GetFileName(file)} defines characters the font already has: {string.Join(", ", twice)}";
            }

            characters.UnionWith(more);
         }

         List<string> missing = page.glyph_codes().Where(code => !characters.Contains(page.characters[code]))
                                    .Select(code => $"0x{code:X2} ({label(page.characters[code])})").ToList();
         return missing.Count == 0 ? null
            : $"missing glyphs for code page {JsonText.repr(page.id)}: {string.Join(", ", missing)}";
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException)
      {
         return e.Message;
      }
   }

   private static void check_code(int code)
   {
      if (code is < 0 or > LAST_CODE)
      {
         throw new DocumentError($"codes go from 0x00 to 0x{LAST_CODE:X2}");
      }
   }

   private static int? code_of(object? key)
   {
      return key switch
      {
         long number => (int)number,
         string text => (int?)PythonText.parse_integer(text),
         _ => null,
      };
   }

   /// <summary>Takes a code's character out of the page; a range around it is split.</summary>
   private static bool take_out(JsonObject data, int code)
   {
      if (data.child("map") is JsonObject single &&
         single.Keys.FirstOrDefault(key => code_of(key) == code) is string own)
      {
         single.Remove(own);
         return true;
      }

      JsonArray ranges = data.array("ranges") ?? [];

      for (int i = 0; i < ranges.Count; i++)
      {
         if (ranges[i] is not JsonObject range || code_of(range.get("first")) is not int first ||
             range.text("chars") is not string text)
         {
            continue;
         }

         List<Rune> characters = text.EnumerateRunes().ToList();
         int place = code - first;

         if (place < 0 || place >= characters.Count)
         {
            continue;
         }

         ranges.RemoveAt(i);
         ranges.InsertRange(i, new[] { (first, characters.Take(place)), (code + 1, characters.Skip(place + 1)) }
                               .Where(part => part.Item2.Any()).Select(part => new JsonObject
                               {
                                  ["first"] = key_of(part.Item1), ["chars"] = string.Concat(part.Item2),
                               }));
         return true;
      }

      return false;
   }

   private static string label(string character)
   {
      return character switch
      {
         "\\" => "backslash",
         [>= ' ' and <= '~'] => character,
         _ => string.Join(' ', character.EnumerateRunes().Select(
                             c => "U+" + c.Value.ToString("X4", CultureInfo.InvariantCulture))),
      };
   }
}
