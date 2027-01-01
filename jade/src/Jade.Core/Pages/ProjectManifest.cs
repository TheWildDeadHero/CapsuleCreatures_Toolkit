using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Pages;

/// <summary>A game's project manifest (reference/project.json): the files it names.</summary>
public static class ProjectManifest
{
   /// <summary>Project manifest schema.</summary>
   public const string SCHEMA = "capsule.project/1";

   /// <summary>The <see cref="StudioPage.file_key"/> of the page that edits the manifest itself.</summary>
   public const string ITSELF = "project";

   /// <summary>The data files a manifest may name: the key and what it is.</summary>
   public static IReadOnlyList<(string key, string what)> game_files { get; } =
   [
      ("maps", "world (capsule.world/1)"), ("assets", "asset manifest (capsule.assets/1)"),
      ("scripts", "scripts manifest (capsule.scripts/1)"), ("battle", "battle data (capsule.battle/1)"),
      ("audio", "audio manifest (capsule.audio/1)"), ("bestiary", "bestiary (capsule.bestiary/1)"),
   ];

   /// <summary>Opens a project manifest.</summary>
   public static Document open(string path, Workspace? workspace = null, object? owner = null)
   {
      try
      {
         return workspace is null ? Document.open(path, SCHEMA) : workspace.open(path, SCHEMA, owner ?? workspace);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new DocumentError($"cannot read {path}: {e.Message}");
      }
   }

   /// <summary>The game's folder, the one its reference/ folder is in: the manifest's paths count from it.</summary>
   public static string game_folder(Document project)
   {
      return Path.GetDirectoryName(project.folder) ??
             throw new DocumentError("a project manifest belongs in the game's reference folder");
   }

   /// <summary>The full paths of the data files the manifest names; a file may be missing.</summary>
   /// <exception cref="DocumentError">A key holds something other than a relative path.</exception>
   public static OrderedDictionary<string, string> files_of(Document project)
   {
      OrderedDictionary<string, string> files = [];

      foreach ((string key, _) in game_files)
      {
         switch (project.data.get(key))
         {
            case null:
               break;

            case string { Length: > 0 } relative:
               files[key] = PathText.real(Path.Combine(game_folder(project), relative));
               break;

            default:
               throw new DocumentError(
                  $"{Path.GetFileName(project.path)}: {JsonText.repr(key)} must be a path relative to the game folder");
         }
      }

      return files;
   }
}
