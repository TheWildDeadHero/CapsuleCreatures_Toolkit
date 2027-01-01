using System.Text.Json;
using Jade.Core.Assets.Fonts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Projects;
using Jade.Core.Text;

namespace Jade.Core.Assets.Texts;

/// <summary>What a game's texts are written with: its code page, its placeholders and its fonts.</summary>
public sealed class GameText
{
   private const string PAGE_SUFFIX = ".codepage.json";
   private const string SCRIPTS_FILE = "scripts.json";
   private const int OWNER_LEVELS = 3;

   private readonly Dictionary<string, CompiledFont> compiled = [];

   /// <summary>Texts of a page, without a game.</summary>
   public GameText(CodePage page, FieldText? field = null, string? scripts = null)
   {
      (this.page, this.field, this.scripts) = (page, field, scripts);
   }

   /// <summary>The game's code page.</summary>
   public CodePage page { get; }

   /// <summary>Its placeholders, or null when it declares none.</summary>
   public FieldText? field { get; }

   /// <summary>The scripts manifest that declares them, or null.</summary>
   public string? scripts { get; }

   /// <summary>The fonts open in an editor: they count as they are there.</summary>
   public Dictionary<string, Document> open_fonts { get; } = [];

   /// <summary>Finds the settings for an asset manifest, a text table or a font.</summary>
   /// <exception cref="DocumentError">A file they are in is damaged.</exception>
   public static GameText for_manifest(string manifest)
   {
      try
      {
         CodePage page = find_page(manifest) is string file ? CodePage.load(file) : page_of_project(manifest);
         string? scripts = find_scripts(owner_of(manifest) ?? manifest);

         try
         {
            return new GameText(page, FieldText.load(scripts, page), scripts);
         }
         catch (ManifestError e)
         {
            throw new DocumentError($"{Path.GetFileName(scripts)}: {e.Message}");
         }
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>The code page and 8 x 8 font of the game a file belongs to.</summary>
   public static PageFont page_font(string manifest)
   {
      if (GameProject.find(manifest) is not string found)
      {
         return PageFont.ENGINE;
      }

      try
      {
         Document project = ProjectManifest.open(found);
         CodePage page = GameTexts.page(project);
         return new PageFont(page, CellFont.glyphs(page, GameTexts.font_files(project)));
      }
      catch (Exception e) when (e is DocumentError or ManifestError or IOException or UnauthorizedAccessException)
      {
         return PageFont.ENGINE;
      }
   }

   /// <summary>A compiled proportional font.</summary>
   public CompiledFont font(string path)
   {
      string full = PathText.real(path);

      if (open_fonts.TryGetValue(full, out Document? open))
      {
         return FontEdits.compile(open, page);
      }

      if (!compiled.TryGetValue(full, out CompiledFont? font))
      {
         try
         {
            compiled[full] = font = FontCompiler.compile(full, page);
         }
         catch (ManifestError e)
         {
            throw new DocumentError(e.Message);
         }
      }

      return font;
   }

   /// <summary>A text's codes, ending with the end code.</summary>
   public List<int> encode(string text, string where)
   {
      try
      {
         return TableTextCompiler.encode(text, where, page, field);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>What a preview shows for each placeholder: the game's word, or the placeholder's name.</summary>
   public Dictionary<int, IReadOnlyList<int>> placeholder_codes()
   {
      return field is null ? [] : field.names.ToDictionary(
         entry => entry.Value,
         entry => field.term_codes.TryGetValue(entry.Value, out IReadOnlyList<int>? term) ? term
            : TextPicture.stand_in(entry.Key, page));
   }

   /// <summary>The only code page beside a manifest outside a project, or null.</summary>
   private static string? find_page(string manifest)
   {
      if (GameProject.find(manifest) is not null)
      {
         return null;
      }

      return folders_above(manifest).Take(1 + 1)
                                    .Select(folder => Directory.GetFiles(folder, "*" + PAGE_SUFFIX))
                                    .FirstOrDefault(files => files.Length == 1)?[0];
   }

   private static CodePage page_of_project(string manifest)
   {
      return GameProject.find(manifest) is string found
         ? GameTexts.page(ProjectManifest.open(found)) : CodePage.DEFAULT;
   }

   private static IEnumerable<string> folders_above(string path)
   {
      for (string? folder = Path.GetDirectoryName(PathText.real(path)); folder is not null;
           folder = Path.GetDirectoryName(folder))
      {
         yield return folder;
      }
   }

   /// <summary>The asset manifest that lists a text table or font, itself for an asset manifest, or null.</summary>
   private static string? owner_of(string path)
   {
      string full = PathText.real(path);

      foreach (string candidate in folders_above(full).Take(OWNER_LEVELS)
                                                      .SelectMany(folder => sorted_files(folder, "*.json")))
      {
         string text = read(candidate);

         if (!text.Contains(AssetCompiler.SCHEMA) || parse(text) is not JsonObject data ||
             data.text("schema") != AssetCompiler.SCHEMA)
         {
            continue;
         }

         IEnumerable<string> listed = (data.array("text_tables") ?? []).OfType<string>().Concat(
            (data.array("assets") ?? []).objects().Where(a => a.text("kind") == "font").Select(a => a.text("font"))
                                        .OfType<string>());

         if (PathText.real(candidate) == full ||
             listed.Any(r => PathText.real(Path.Combine(Path.GetDirectoryName(candidate)!, r)) == full))
         {
            return PathText.real(candidate);
         }
      }

      return null;
   }

   /// <summary>The scripts manifest of the game: the project's, or one near that names the asset manifest.</summary>
   private static string? find_scripts(string manifest)
   {
      string full = PathText.real(manifest);

      if (GameProject.find(full) is string found && scripts_of_project(found) is string scripts)
      {
         return scripts;
      }

      return folders_above(full).Take(1 + 1).SelectMany(scripts_below).FirstOrDefault(
         file => parse(read(file)) is JsonObject data && data.text("assets") is string relative &&
                 PathText.real(Path.Combine(Path.GetDirectoryName(file)!, relative)) == full);
   }

   private static string? scripts_of_project(string project)
   {
      try
      {
         return ProjectManifest.files_of(ProjectManifest.open(project)).GetValueOrDefault("scripts") is string file &&
                File.Exists(file) ? file : null;
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException)
      {
         return null;
      }
   }

   /// <summary>The scripts manifests in a folder and up to two folders below it.</summary>
   private static IEnumerable<string> scripts_below(string folder)
   {
      List<string> level = [folder];

      for (int depth = 0; depth < OWNER_LEVELS; depth++)
      {
         foreach (string file in level.Select(f => Path.Combine(f, SCRIPTS_FILE)).Where(File.Exists))
         {
            yield return file;
         }

         level = level.SelectMany(folders_in).ToList();
      }
   }

   private static IEnumerable<string> folders_in(string folder)
   {
      try
      {
         return Directory.GetDirectories(folder).Order(StringComparer.Ordinal);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         return [];
      }
   }

   private static IEnumerable<string> sorted_files(string folder, string pattern)
   {
      try
      {
         return Directory.GetFiles(folder, pattern).Order(StringComparer.Ordinal);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         return [];
      }
   }

   private static string read(string file)
   {
      try
      {
         return File.ReadAllText(file);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         return "";
      }
   }

   private static object? parse(string text)
   {
      try
      {
         return JsonText.parse(text);
      }
      catch (JsonException)
      {
         return null;
      }
   }
}
