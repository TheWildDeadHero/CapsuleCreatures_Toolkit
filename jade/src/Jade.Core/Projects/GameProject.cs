using Jade.Core.Documents;
using Jade.Core.Pages;

namespace Jade.Core.Projects;

/// <summary>Finds the game a file belongs to.</summary>
public static class GameProject
{
   /// <summary>The folder of a game that holds its project manifest.</summary>
   public const string REFERENCE_FOLDER = "reference";

   /// <summary>The file name of a project manifest.</summary>
   public const string FILE = "project.json";

   /// <summary>The project manifest of the game a path is in, or null.</summary>
   /// <param name="path">A file or folder of the game, or the manifest itself.</param>
   public static string? find(string path)
   {
      string full = PathText.real(path);

      if (File.Exists(full) && Path.GetFileName(full) == FILE &&
          Path.GetFileName(Path.GetDirectoryName(full)) == REFERENCE_FOLDER)
      {
         return full;
      }

      for (string? folder = full; folder is not null; folder = Path.GetDirectoryName(folder))
      {
         string candidate = Path.Combine(folder, REFERENCE_FOLDER, FILE);

         if (File.Exists(candidate))
         {
            return candidate;
         }
      }

      return null;
   }

   /// <summary>Opens the project manifest of the game a path is in.</summary>
   /// <param name="path">A file or folder of the game, or the manifest itself.</param>
   /// <exception cref="DocumentError">There is none, or it cannot be read.</exception>
   public static Document open(string path)
   {
      return ProjectManifest.open(find(path) ?? throw new DocumentError(
         $"{path}: no {REFERENCE_FOLDER}/{FILE} in it or above it"));
   }

   /// <summary>A file of the game that names another one of its files, if that exists.</summary>
   /// <param name="path">The file known.</param>
   /// <param name="key">The project manifest's key of the known file.</param>
   /// <param name="wanted">The key of the file looked for.</param>
   /// <returns>The other file, or null when the game does not name both.</returns>
   public static string? sibling(string path, string key, string wanted)
   {
      try
      {
         if (find(path) is not string project)
         {
            return null;
         }

         OrderedDictionary<string, string> files = ProjectManifest.files_of(ProjectManifest.open(project));
         bool is_same = files.TryGetValue(key, out string? known) && known == PathText.real(path);
         return is_same && files.TryGetValue(wanted, out string? other) && File.Exists(other) ? other : null;
      }
      catch (DocumentError)
      {
         return null;
      }
   }
}
