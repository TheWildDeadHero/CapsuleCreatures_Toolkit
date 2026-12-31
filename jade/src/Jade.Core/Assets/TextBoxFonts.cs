using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets;

/// <summary>Compiles a text box on its own and tells which fonts it names and may name.</summary>
public static class TextBoxFonts
{
   /// <summary>The kind of a text box asset.</summary>
   public const string KIND = "text_box";

   private const string FONT_SPACE = "font:";

   /// <summary>Compiles a text box.</summary>
   /// <exception cref="DocumentError">It does not compile.</exception>
   public static CompiledTextBox compile(JsonObject box, string folder)
   {
      string where = PythonValues.text_of(box.get("key"));

      try
      {
         JsonObject bare = Manifests.check_keys(Manifests.strip(box), TextBoxCompiler.KEYS, where);
         return TextBoxCompiler.compile(bare, new AssetInput(folder), where);
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>The fonts for a text's font controls, by number.</summary>
   public static SortedDictionary<int, string> control_fonts(JsonObject box)
   {
      SortedDictionary<int, string> fonts = [];

      foreach ((string number, object? font) in box.child("fonts") ?? [])
      {
         if (int.TryParse(number, out int parsed) && number.All(char.IsAsciiDigit))
         {
            fonts[parsed] = PythonValues.text_of(font);
         }
      }

      return fonts;
   }

   /// <summary>The keys of the fonts a text box names.</summary>
   public static IEnumerable<string> named(JsonObject box)
   {
      return control_fonts(box).Values.Prepend(PythonValues.text_of(box.get("font")));
   }

   /// <summary>The keys of the font assets a manifest has, those of included manifests too.</summary>
   public static List<string> known(Document manifest)
   {
      return manifest.assets("font").Select(a => PythonValues.text_of(a.get("key")))
                     .Concat(Tables.AssetTables.fonts(manifest).Select(f => f.label)
                                   .Where(label => label.StartsWith(FONT_SPACE))).Distinct().ToList();
   }
}
