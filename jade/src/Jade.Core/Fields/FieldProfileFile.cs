using System.Text.Json;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Pages;

namespace Jade.Core.Fields;

/// <summary>The field profile a game names in its project manifest, and the engine's own.</summary>
public static class FieldProfileFile
{
   /// <summary>Key of the project manifest that names the profile.</summary>
   public const string KEY = "field";

   private const string NEW_FILE = "reference/field.json";
   private const string ENGINE_FILE = "src/overworld/field_default.json";

   /// <summary>What the build says against a profile, or null.</summary>
   public static string? problem(JsonObject profile) =>
      Worlds.Edits.problem(() => FieldProfile.check(profile, "profile"));

   /// <summary>The profile of a game that has none of its own.</summary>
   public static JsonObject engine_default()
   {
      string path = Path.Combine(EngineFolder.required, ENGINE_FILE);

      try
      {
         return JsonText.load(path);
      }
      catch (Exception e) when (is_unreadable(e))
      {
         throw new DocumentError($"cannot read the engine's default profile {path}: {WorldFiles.reason(e)}");
      }
   }

   /// <summary>Whether the project names a profile, good or not.</summary>
   public static bool is_named(Document project) => project.data.get(KEY) is not null;

   /// <summary>The file the project names, or null.</summary>
   public static string? path_of(Document project)
   {
      return project.data.get(KEY) switch
      {
         null => null,
         string { Length: > 0 } relative => PathText.real(Path.Combine(ProjectManifest.game_folder(project), relative)),
         _ => throw new DocumentError($"'{KEY}' must be a path relative to the game folder"),
      };
   }

   /// <summary>Opens the game's profile, or gives null when it has none.</summary>
   /// <param name="project">The project manifest.</param>
   /// <param name="workspace">The game's documents.</param>
   /// <param name="owner">Who holds it.</param>
   public static Document? open(Document project, Workspace workspace, object owner)
   {
      if (path_of(project) is not string path)
      {
         return null;
      }

      try
      {
         return workspace.open(path, FieldProfile.SCHEMA, owner);
      }
      catch (Exception e) when (is_unreadable(e))
      {
         string reason = e is DocumentError ? e.Message : WorldFiles.reason(e);
         throw new DocumentError($"cannot read {path}: {reason}");
      }
   }

   /// <summary>Writes the engine's profile as the game's own and names it in the project.</summary>
   /// <returns>The file.</returns>
   public static string create(Document project)
   {
      if (is_named(project))
      {
         throw new DocumentError(
            $"the project names a field profile already: {Rules.text_of(project.data.get(KEY))}");
      }

      JsonObject profile = engine_default();
      string path = PathText.real(Path.Combine(ProjectManifest.game_folder(project), NEW_FILE));

      if (File.Exists(path) || Directory.Exists(path))
      {
         throw new DocumentError($"{path} exists: name it in the project, or move it");
      }

      try
      {
         Directory.CreateDirectory(Path.GetDirectoryName(path)!);
         JsonText.save(path, profile);
      }
      catch (Exception e) when (is_unreadable(e))
      {
         throw new DocumentError($"cannot write {path}: {WorldFiles.reason(e)}");
      }

      project.edit("Name the field profile", () => project.data[KEY] = NEW_FILE);
      return path;
   }

   private static bool is_unreadable(Exception e)
   {
      return e is IOException or UnauthorizedAccessException or JsonException or DocumentError;
   }
}
