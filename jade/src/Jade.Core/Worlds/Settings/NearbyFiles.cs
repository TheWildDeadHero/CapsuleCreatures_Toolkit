using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>Other files of the game a file belongs to.</summary>
public static class NearbyFiles
{
   private const string PROJECT = "reference/project.json";

   /// <summary>How many folders above a world its game's manifest may be.</summary>
   private const int SEARCH_DEPTH = 3;

   /// <summary>The project manifest whose world is this file, with its game folder, or null.</summary>
   public static (string manifest, string folder)? project_of(string world_path)
   {
      string world = PathText.real(world_path);

      foreach (string folder in folders_above(world).Take(SEARCH_DEPTH + 1))
      {
         string candidate = Path.Combine(folder, PROJECT);

         if (read(candidate) is JsonObject data && data.text("schema") == GameFile.PROJECT_SCHEMA &&
             data.text("maps") is string relative && PathText.real(Path.Combine(folder, relative)) == world)
         {
            return (candidate, folder);
         }
      }

      return null;
   }

   /// <summary>
   /// The file of a kind that belongs to a file: the one the game names, else those of that name in the file's folder,
   /// the folder above and the folders in these.
   /// </summary>
   /// <param name="start">The file.</param>
   /// <param name="key">What the project manifest calls the kind.</param>
   /// <param name="name">What such files are usually called.</param>
   public static List<string> find(string start, string key, string name)
   {
      if (named(start, key) is string path && File.Exists(path))
      {
         return [path];
      }

      List<string> found = [];

      foreach (string folder in folders_above(PathText.real(start)).Take(2).Where(Directory.Exists))
      {
         IEnumerable<string> inside = Directory.EnumerateDirectories(folder).Select(f => Path.Combine(f, name))
                                               .Order(StringComparer.Ordinal);
         found.AddRange(inside.Prepend(Path.Combine(folder, name)).Where(File.Exists));
      }

      return found.Distinct().ToList();
   }

   /// <summary>The file the nearest project manifest names, or null.</summary>
   public static string? named(string start, string key)
   {
      foreach (string folder in folders_above(PathText.real(start)))
      {
         string candidate = Path.Combine(folder, PROJECT);

         if (File.Exists(candidate))
         {
            return read(candidate)?.text(key) is { Length: > 0 } relative
               ? PathText.real(Path.Combine(folder, relative))
               : null;
         }
      }

      return null;
   }

   private static IEnumerable<string> folders_above(string file)
   {
      for (string? folder = Path.GetDirectoryName(file); folder is not null; folder = Path.GetDirectoryName(folder))
      {
         yield return folder;
      }
   }

   private static JsonObject? read(string path)
   {
      try
      {
         return File.Exists(path) ? JsonText.load(path) : null;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         return null;
      }
   }
}
