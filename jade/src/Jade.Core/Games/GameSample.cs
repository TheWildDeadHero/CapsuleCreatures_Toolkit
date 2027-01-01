using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Projects;

namespace Jade.Core.Games;

/// <summary>A folder of the engine a sample shares; a copy of the sample gets its own.</summary>
/// <param name="template">What the folder holds.</param>
/// <param name="to">Where it goes in the copy.</param>
internal sealed record SharedFolder(GameTemplate template, string to);

/// <summary>A sample project of the engine: an app with a sample.json.</summary>
/// <param name="id">Its id, the app's folder name.</param>
/// <param name="name">Its name for the user.</param>
/// <param name="description">One line on what it shows.</param>
/// <param name="version">Its version.</param>
/// <param name="folder">The app's folder.</param>
/// <param name="shared">The folders the engine shares with it.</param>
internal sealed partial record GameSample(string id, string name, string description, long version, string folder,
                                          IReadOnlyList<SharedFolder> shared)
{
   /// <summary>A sample's manifest schema.</summary>
   public const string SCHEMA = "capsule.sample/1";

   /// <summary>The name of a sample's manifest.</summary>
   public const string FILE = "sample.json";

   private const int LONGEST_PATH = 260;

   private static readonly IReadOnlyList<string> keys =
      ["schema", "id", "name", "description", "version", "shared", "editor"];

   /// <summary>Loads a sample.</summary>
   /// <param name="path">Its folder or its manifest.</param>
   /// <exception cref="DocumentError">It is no sample.</exception>
   public static GameSample load(string path)
   {
      string file = Directory.Exists(path) ? Path.Combine(path, FILE) : path;
      string folder = PathText.real(Path.GetDirectoryName(Path.GetFullPath(file))!);
      ManifestCheck check = ManifestCheck.of(PlainPath.read(file), file, SCHEMA, "sample", keys);
      JsonObject data = check.data;
      string here = Path.GetFileName(folder);

      if (data.text("id") is not string id || !sample_id().IsMatch(id) || id != here)
      {
         throw new DocumentError($"{file}: id is the app folder's name ({here}), got " +
                                 $"{JsonText.repr(data.get("id"))}");
      }

      string name = check.name();

      if (data.get("description", "") is not string description || description.Contains('\n'))
      {
         throw new DocumentError($"{file}: description is one line of text");
      }

      long version = check.version();

      if (!File.Exists(Path.Combine(folder, GameProject.REFERENCE_FOLDER, GameProject.FILE)))
      {
         throw new DocumentError($"{file}: the sample's folder has no {GameProject.REFERENCE_FOLDER}/" +
                                 $"{GameProject.FILE}");
      }

      if (data.get("shared", new JsonArray()) is not JsonArray given)
      {
         throw new DocumentError($"{file}: shared is a list of {{\"from\", \"to\"}} entries");
      }

      return new GameSample(id, name, description.Trim(), version, folder,
                            given.Select((entry, i) => shared_of(entry, folder, $"{file}: shared[{i}]")).ToList());
   }

   /// <summary>Whether a text of a manifest can be a relative path.</summary>
   public static bool is_relative_path(string text)
   {
      return text.Length is > 0 and <= LONGEST_PATH && text.AsSpan().IndexOfAny("\\\n:") < 0 &&
             !PlainPath.is_absolute(text);
   }

   private static SharedFolder shared_of(object? value, string folder, string where)
   {
      if (value is not JsonObject { Count: 2 } entry || !entry.ContainsKey("from") || !entry.ContainsKey("to"))
      {
         throw new DocumentError($"{where}: a shared entry is {{\"from\": FOLDER, \"to\": FOLDER}}");
      }

      if (entry.text("from") is not string from || !is_relative_path(from))
      {
         throw new DocumentError($"{where}: from is a relative folder written with \"/\" (got " +
                                 $"{JsonText.repr(entry.get("from"))})");
      }

      if (entry.text("to") is not string to || !is_relative_path(to) || PlainPath.goes_up(to) ||
          !PlainPath.is_shortest(to))
      {
         throw new DocumentError($"{where}: to is a plain relative folder inside the copy (got " +
                                 $"{JsonText.repr(entry.get("to"))})");
      }

      return Path.Exists(Path.Combine(folder, to))
         ? throw new DocumentError($"{where}: to {JsonText.repr(to)} is taken by the sample's own files")
         : new SharedFolder(GameTemplate.load(PathText.real(Path.Combine(folder, from)), TemplateOrigin.Engine), to);
   }

   [GeneratedRegex(@"\A[a-z][a-z0-9_]*\z")]
   private static partial Regex sample_id();
}
