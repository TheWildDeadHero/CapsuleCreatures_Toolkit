using System.Text;
using Jade.Core.Json;

namespace Jade.Core.Compilers;

/// <summary>A file a manifest names cannot be read.</summary>
/// <param name="path">The file.</param>
/// <param name="reason">Why, in the words of the engine's tools.</param>
/// <param name="number">The system's number of the reason, or 0 for a file that is no text or JSON.</param>
public sealed class UnreadableFile(string path, string reason, int number) :
   IOException(number == 0 ? reason : $"[Errno {number}] {reason}: {JsonText.repr(path)}")
{
   /// <summary>Why, without the file.</summary>
   public string reason { get; } = reason;

   /// <summary>Whether the system refused the file; else what it holds is wrong.</summary>
   public bool is_refused { get; } = number != 0;
}

/// <summary>Reads the files manifests name, as the engine's tools do; unsaved ones as <see cref="OpenFiles"/> has
/// them.</summary>
public static class ManifestFiles
{
   private const int NO_FILE = 2;
   private const int NO_PERMISSION = 13;
   private const int IS_FOLDER = 21;
   private const int INPUT_ERROR = 5;

   private static readonly UTF8Encoding strict = new(false, true);

   /// <summary>A path below a folder as the tools write it: without "." steps, with ".." ones.</summary>
   public static string join(string folder, string path)
   {
      string joined = Path.IsPathRooted(path) || folder.Length == 0 ? path : $"{folder}/{path}";
      string unified = OperatingSystem.IsWindows() ? joined.Replace('\\', '/') : joined;
      string start = unified.StartsWith('/') ? "/" : "";
      string steps = string.Join('/', unified.Split('/').Where(step => step is not ("" or ".")));
      string found = steps.Length > 0 || start.Length > 0 ? start + steps : ".";
      return OperatingSystem.IsWindows() ? found.Replace('/', '\\') : found;
   }

   /// <summary>The text of a file, with plain line breaks.</summary>
   /// <exception cref="UnreadableFile">It cannot be read.</exception>
   public static string text(string path)
   {
      if (OpenFiles.find(path) is string open)
      {
         return open;
      }

      byte[] data;

      try
      {
         data = Directory.Exists(path) ? throw new UnreadableFile(path, "Is a directory", IS_FOLDER)
            : File.ReadAllBytes(path);
      }
      catch (Exception e) when (e is FileNotFoundException or DirectoryNotFoundException)
      {
         throw new UnreadableFile(path, "No such file or directory", NO_FILE);
      }
      catch (UnauthorizedAccessException)
      {
         throw new UnreadableFile(path, "Permission denied", NO_PERMISSION);
      }
      catch (IOException e) when (e is not UnreadableFile)
      {
         throw new UnreadableFile(path, e.Message, INPUT_ERROR);
      }

      try
      {
         return strict.GetString(data).Replace("\r\n", "\n").Replace('\r', '\n');
      }
      catch (DecoderFallbackException e)
      {
         int offset = (int)Math.Max(e.Index, 0);
         throw new UnreadableFile(path, $"not UTF-8 text (byte 0x{data[offset]:X2} at offset {offset})", 0);
      }
   }

   /// <summary>What a JSON file holds.</summary>
   /// <exception cref="UnreadableFile">It cannot be read, or is no JSON.</exception>
   public static object? json(string path)
   {
      if (OpenFiles.find(path) is JsonObject open)
      {
         return open;
      }

      try
      {
         return JsonText.parse(text(path));
      }
      catch (System.Text.Json.JsonException e)
      {
         throw new UnreadableFile(path, e.Message, 0);
      }
   }
}
