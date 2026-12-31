using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Pages;

/// <summary>What the Studio remembers for the user between starts, in a JSON file.</summary>
/// <param name="path">The file, or null to remember nothing (tests).</param>
public sealed class UserSettings(string? path = null)
{
   private const int RECENT_LIMIT = 10;
   private const string RECENT = "recent_files";

   private readonly JsonObject values = load(path);

   /// <summary>The settings of the user who runs the program.</summary>
   public static UserSettings of_user => new(Path.Combine(
      Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "CapsuleCreatures", "studio.json"));

   /// <summary>The folder of the user's settings, for what else the program writes for them.</summary>
   internal string folder => Path.GetDirectoryName(Path.GetFullPath(path ?? Path.Combine(Path.GetTempPath(), "x")))!;

   /// <summary>Games opened last, the newest first; those that are gone are left out.</summary>
   public IReadOnlyList<string> recent_files =>
      values.array(RECENT)?.OfType<string>().Where(File.Exists).ToList() ?? [];

   /// <summary>Puts a file at the top of the recent ones.</summary>
   public void remember_file(string file)
   {
      string full = Path.GetFullPath(file);
      set(RECENT, new JsonArray(recent_files.Where(f => f != full).Prepend(full).Take(RECENT_LIMIT)));
   }

   /// <summary>A remembered value, or null.</summary>
   public object? get(string key) => values.get(key);

   /// <summary>Remembers a value.</summary>
   public void set(string key, object? value)
   {
      values[key] = value;

      if (path is null)
      {
         return;
      }

      try
      {
         Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
         JsonText.save(path, values);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         // Remembering is a convenience: a full or locked disk must not stop the user's work.
      }
   }

   private static JsonObject load(string? file)
   {
      try
      {
         return file is not null && File.Exists(file) ? JsonText.load(file) : [];
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException or DocumentError)
      {
         return [];
      }
   }
}
