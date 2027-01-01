using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;

namespace Jade.Core.Battles.Bench;

/// <summary>The random generators the bench can be built with: the engine's own and the reference
/// repository's.</summary>
internal static class Generators
{
   private const string VARIABLE = "CAPSULE_REFERENCE";
   private const string TEMPLATES = "templates";
   private const string FOLDER = "compat";
   private const string FILE = "generators.json";
   private const string SCHEMA = "capsule.generators/1";
   private const string LIST = "generators";
   private const string SOURCE = "source";

   private static readonly string[] keys = [Given.NAME, SOURCE, "description"];
   private static readonly string[] repositories =
      ["CapsuleCreatures_PocketProject-work/rules", "CapsuleCreatures_PocketProject/rules"];

   /// <summary>The generators by name with their source files; the engine's own has none.</summary>
   /// <exception cref="DocumentError">The reference repository's list is broken.</exception>
   public static OrderedDictionary<string, string?> all()
   {
      OrderedDictionary<string, string?> found = new() { [ScenarioWords.DEFAULT_GENERATOR] = null };

      if (reference_folder() is string folder && Path.Combine(folder, FOLDER, FILE) is string path && File.Exists(path))
      {
         foreach ((string name, string source) in read(path))
         {
            found[name] = source;
         }
      }

      return found;
   }

   /// <summary>The source file of a generator, or null for the engine's own.</summary>
   /// <exception cref="DocumentError">There is no such generator.</exception>
   public static string? source_of(string name)
   {
      if (name == ScenarioWords.DEFAULT_GENERATOR)
      {
         return null;
      }

      OrderedDictionary<string, string?> found = all();
      return found.TryGetValue(name, out string? source) ? source : throw new DocumentError(
         $"unknown generator {Checks.quote(name)} (available: {string.Join(", ", found.Keys)}; the reference repo " +
         $"declares its generators in {FOLDER}/{FILE})");
   }

   /// <summary>Reads a list of generators.</summary>
   /// <exception cref="DocumentError">It is broken.</exception>
   public static OrderedDictionary<string, string> read(string path)
   {
      JsonObject data;

      try
      {
         data = JsonText.load(path);
      }
      catch (Exception error) when (error is IOException or DocumentError or System.Text.Json.JsonException)
      {
         throw new DocumentError($"{path}: cannot read ({error.Message})");
      }

      if (data.text("schema") != SCHEMA || data.get(LIST, new JsonArray()) is not JsonArray listed ||
          data.Keys.Any(key => key is not ("schema" or LIST)))
      {
         throw new DocumentError($"{path}: a {SCHEMA} manifest {{schema, generators}}");
      }

      OrderedDictionary<string, string> found = [];

      foreach ((int i, object? one) in listed.Index())
      {
         string where = $"{FILE}: {LIST}[{i}]";

         if (one is not JsonObject entry || !entry.ContainsKey(Given.NAME) || !entry.ContainsKey(SOURCE) ||
             entry.Keys.Any(key => !keys.Contains(key)))
         {
            throw new DocumentError($"{where}: {{name, source, description}}");
         }

         if (entry.text(Given.NAME) is not string name || !Checks.is_identifier(name) ||
             name == ScenarioWords.DEFAULT_GENERATOR || found.ContainsKey(name))
         {
            throw new DocumentError($"{where}.name: a new lower-case identifier (not " +
                                    $"'{ScenarioWords.DEFAULT_GENERATOR}'), got {Checks.quote(entry[Given.NAME])}");
         }

         string source = Path.GetFullPath(Path.Combine(Path.GetDirectoryName(path)!, Checks.shown(entry[SOURCE])));
         found[name] = File.Exists(source) ? source
            : throw new DocumentError($"{where}.source: {Checks.shown(entry[SOURCE])} does not exist");
      }

      return found;
   }

   private static string? reference_folder()
   {
      List<string> candidates = [];

      if (Environment.GetEnvironmentVariable(VARIABLE) is { Length: > 0 } named)
      {
         candidates.Add(named);
      }

      if (EngineFolder.path is string engine && Path.GetDirectoryName(engine) is string beside)
      {
         candidates.AddRange(repositories.Select(name => Path.Combine(beside, name)));
      }

      return candidates.Find(folder => Directory.Exists(Path.Combine(folder, TEMPLATES)));
   }
}
