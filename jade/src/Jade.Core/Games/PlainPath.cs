using Jade.Core.Compilers;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Games;

/// <summary>Relative paths written with "/", as the manifests of templates and samples hold them.</summary>
internal static class PlainPath
{
   private const string PARENT = "..";

   /// <summary>The order of paths folder by folder: a folder's files stand together.</summary>
   public static IComparer<string> order { get; } = Comparer<string>.Create(
      (a, b) => PythonText.order.Compare(a.Replace('/', '\0'), b.Replace('/', '\0')));

   /// <summary>Whether a path starts at the root of a file system.</summary>
   public static bool is_absolute(string path) => path.StartsWith('/');

   /// <summary>Whether a path has a step up.</summary>
   public static bool goes_up(string path) => path.Split('/').Contains(PARENT);

   /// <summary>Whether a path is written the shortest way: no doubled "/", no "." steps, no "/" at the end.</summary>
   public static bool is_shortest(string path)
   {
      return path == "." || path.Split('/').All(step => step is not ("" or "."));
   }

   /// <summary>All files below a folder, relative and in order; folders with some names are left out.</summary>
   public static List<string> files_below(string folder, IReadOnlyCollection<string> skipped)
   {
      List<string> found = [];

      void add(string place, string prefix)
      {
         found.AddRange(Directory.EnumerateFiles(place).Select(file => prefix + Path.GetFileName(file)));

         foreach (string inner in Directory.EnumerateDirectories(place))
         {
            string name = Path.GetFileName(inner);

            // A folder that is a link could lead back up.
            if (!skipped.Contains(name) && new DirectoryInfo(inner).LinkTarget is null)
            {
               add(inner, $"{prefix}{name}/");
            }
         }
      }

      add(folder, "");
      return found.Order(order).ToList();
   }

   /// <summary>The object a manifest file holds.</summary>
   /// <exception cref="Documents.DocumentError">It cannot be read.</exception>
   public static object? read(string path)
   {
      try
      {
         return ManifestFiles.json(path);
      }
      catch (UnreadableFile e)
      {
         throw new Documents.DocumentError($"cannot read {path}: {e.Message}");
      }
   }

   /// <summary>The object a manifest file holds, or null when it cannot be read or holds something else.</summary>
   public static JsonObject? try_read(string path)
   {
      try
      {
         return ManifestFiles.json(path) as JsonObject;
      }
      catch (UnreadableFile)
      {
         return null;
      }
   }

   /// <summary>A file below a folder.</summary>
   public static string below(string folder, string relative)
   {
      return Path.GetFullPath(Path.Combine(folder, relative));
   }
}
