using System.Text.Json;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A source file of the game's scripts.</summary>
/// <param name="name">Its path in the scripts manifest.</param>
/// <param name="path">The file.</param>
/// <param name="text">What it holds.</param>
public sealed record ScriptSource(string name, string path, string text)
{
   /// <summary>The sources a scripts manifest lists; those that can't be read are left out.</summary>
   /// <param name="manifest">The manifest, or null.</param>
   public static List<ScriptSource> of(string? manifest)
   {
      List<ScriptSource> found = [];

      try
      {
         JsonArray listed = manifest is not null && File.Exists(manifest)
            ? JsonText.load(manifest).array("sources") ?? []
            : [];

         foreach (string name in listed.OfType<string>())
         {
            string path = Path.GetFullPath(Path.Combine(Path.GetDirectoryName(manifest)!, name));

            if (File.Exists(path))
            {
               found.Add(new ScriptSource(name, path, File.ReadAllText(path)));
            }
         }
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         // The Scripts page reports what is wrong with them.
      }

      return found;
   }

   /// <summary>The line, from 1, of a character.</summary>
   public int line_of(int position) => text.AsSpan(0, position).Count('\n') + 1;
}
