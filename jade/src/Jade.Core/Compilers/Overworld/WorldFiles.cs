using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>
/// The files a world's compile reads: open documents stand in for the files on the disk. Every file read is noted.
/// </summary>
/// <param name="open">Manifests by full path that replace their file, or null.</param>
public sealed class WorldFiles(IReadOnlyDictionary<string, JsonObject>? open = null)
{
   private readonly Dictionary<string, object?> replaced = [];

   /// <summary>The files read, in order; a file may appear twice.</summary>
   public List<string> read { get; } = [];

   /// <summary>Lets a manifest stand for a file.</summary>
   public void replace(string path, JsonObject data) => replaced[Path.GetFullPath(path)] = data;

   /// <summary>A manifest without its editor-only parts.</summary>
   /// <param name="path">The file.</param>
   /// <param name="where">What it is, for a refusal.</param>
   /// <exception cref="ManifestError">It can't be read.</exception>
   public object? load(string path, string where)
   {
      string full = Path.GetFullPath(path);
      read.Add(full);

      if (replaced.TryGetValue(full, out object? given))
      {
         return given;
      }

      if (open is not null && open.TryGetValue(full, out JsonObject? data))
      {
         return Manifests.strip(data);
      }

      if (OpenFiles.find(full) is JsonObject unsaved)
      {
         return Manifests.strip(unsaved);
      }

      try
      {
         return Manifests.strip(JsonText.parse(File.ReadAllText(full)));
      }
      catch (JsonException e)
      {
         throw new ManifestError($"{where}: {full}: {e.Message}");
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new ManifestError($"{where}: cannot read {full}: {reason(e)}");
      }
   }

   /// <summary>Why a file could not be read, as the engine's tools say it.</summary>
   public static string reason(Exception error)
   {
      return error switch
      {
         FileNotFoundException or DirectoryNotFoundException => "No such file or directory",
         UnauthorizedAccessException => "Permission denied",
         _ => error.Message,
      };
   }

   /// <summary>The full path of a file a manifest names relative to its folder.</summary>
   public static string resolve(string folder, string relative) => PathText.real(Path.Combine(folder, relative));
}
