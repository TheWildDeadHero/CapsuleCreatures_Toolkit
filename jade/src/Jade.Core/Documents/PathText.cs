using Jade.Core.Compilers;

namespace Jade.Core.Documents;

/// <summary>Paths as manifests write them: relative, with "/" between the parts, the same on every system.</summary>
public static class PathText
{
   private const string PARENT = "..";

   /// <summary>A path with "/" between its parts.</summary>
   public static string unified(string path) => path.Replace('\\', '/');

   /// <summary>The path from a folder to a file.</summary>
   /// <exception cref="DocumentError">The file is on another drive, so there is none.</exception>
   public static string relative(string target, string folder)
   {
      string path = unified(Path.GetRelativePath(real(folder), real(target)));
      return Manifests.is_absolute(path)
         ? throw new DocumentError($"{target} is on another drive than {folder}: a manifest path is relative, so " +
                                   "keep the file on the folder's drive")
         : path;
   }

   /// <summary>A path's place inside a folder ("." for the folder itself), or null when it is outside.</summary>
   public static string? inside(string path, string folder)
   {
      string found = unified(Path.GetRelativePath(real(folder), real(path)));
      return found == PARENT || found.StartsWith(PARENT + "/") || Manifests.is_absolute(found) ? null : found;
   }

   /// <summary>A path as lists show it: relative when it is inside a folder, else whole.</summary>
   public static string shown(string path, string folder) => inside(path, folder) ?? unified(real(path));

   /// <summary>A path without links, so two spellings of one place compare equal.</summary>
   public static string real(string path)
   {
      string full = Path.TrimEndingDirectorySeparator(Path.GetFullPath(path));
      string? parent = Path.GetDirectoryName(full);

      if (parent is null)
      {
         return full;
      }

      string joined = Path.Combine(real(parent), Path.GetFileName(full));

      try
      {
         FileSystemInfo entry = Directory.Exists(joined) ? new DirectoryInfo(joined) : new FileInfo(joined);
         return entry.ResolveLinkTarget(true)?.FullName ?? joined;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         return joined;
      }
   }
}
