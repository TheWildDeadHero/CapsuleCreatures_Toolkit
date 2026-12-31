using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Compilers;

/// <summary>
/// The files with unsaved changes, as the editor has them, for compilers that read the files a manifest names: while
/// <see cref="reading"/> runs, they get these instead of what is on the disk.
/// </summary>
internal sealed class OpenFiles
{
   [ThreadStatic]
   private static OpenFiles? used;

   private readonly Dictionary<string, object> contents = [];

   /// <summary>Copies what is unsaved, so the work may be done on another thread.</summary>
   /// <param name="workspace">The game's documents.</param>
   public OpenFiles(Workspace workspace)
   {
      foreach (Document document in workspace.unsaved)
      {
         contents[document.path] = document.is_text ? document.data.text("text") ?? ""
            : JsonValues.copy_object(document.data);
      }
   }

   /// <summary>Runs work that reads these files.</summary>
   public T reading<T>(Func<T> work)
   {
      OpenFiles? before = used;
      used = this;

      try
      {
         return work();
      }
      finally
      {
         used = before;
      }
   }

   /// <summary>What the editor has of a file, or null when the disk has the same: a JSON object or a text.</summary>
   public static object? find(string path)
   {
      return used is { contents.Count: > 0 } open ? open.contents.GetValueOrDefault(Path.GetFullPath(path)) : null;
   }
}
