using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Text;

namespace Jade.Core.Projects;

/// <summary>What a project manifest says of the game's texts: the language, its code page and its fonts.</summary>
public static class GameTexts
{
   /// <summary>The language the game is built in, or null for the engine's own.</summary>
   /// <param name="project">The project manifest.</param>
   /// <exception cref="DocumentError">The manifest's "text" is broken.</exception>
   public static string? language(Document project) =>
      section(project).text("language") is { Length: > 0 } name ? name : null;

   /// <summary>The code page file of the game's language, or null for the engine's default page.</summary>
   /// <param name="project">The project manifest.</param>
   /// <exception cref="DocumentError">The language has none.</exception>
   public static string? page_path(Document project)
   {
      if (language(project) is not string name)
      {
         return null;
      }

      return section(project).child("code_pages")?.text(name) is { Length: > 0 } file
         ? PathText.real(Path.Combine(ProjectManifest.game_folder(project), file))
         : throw new DocumentError($"{Path.GetFileName(project.path)}: text.code_pages names no code page for the " +
                                   $"language {JsonText.repr(name)}");
   }

   /// <summary>The font files of the game's language.</summary>
   /// <param name="project">The project manifest, or null for the engine's default font.</param>
   public static IReadOnlyList<string> font_files(Document? project)
   {
      string name = project is null ? "" : language(project) ?? "";
      object? given = name.Length > 0 ? section(project!).child("fonts")?.get(name) : null;
      return given is null
         ? [CellFont.default_file]
         : (given as JsonArray ?? [given]).OfType<string>()
            .Select(file => PathText.real(Path.Combine(ProjectManifest.game_folder(project!), file))).ToList();
   }

   /// <summary>The game's code page.</summary>
   /// <param name="project">The project manifest, or null for the engine's default page.</param>
   /// <exception cref="DocumentError">It cannot be read.</exception>
   public static CodePage page(Document? project)
   {
      if (project is null || page_path(project) is not string path)
      {
         return CodePage.DEFAULT;
      }

      try
      {
         return CodePage.load(path);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>The code page of the game a file is in, or the default one.</summary>
   /// <param name="path">A file of the game.</param>
   public static CodePage page_for(string path)
   {
      try
      {
         return GameProject.find(path) is string project ? page(ProjectManifest.open(project)) : CodePage.DEFAULT;
      }
      catch (DocumentError)
      {
         return CodePage.DEFAULT;
      }
   }

   private static JsonObject section(Document project)
   {
      return project.data.get("text", new JsonObject()) as JsonObject ?? (project.data.get("text") is null ? [] :
         throw new DocumentError($"{Path.GetFileName(project.path)}: \"text\" must be an object"));
   }
}
