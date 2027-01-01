using System.Text;
using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Projects;

namespace Jade.Core.Games;

/// <summary>Finds the engine's sample projects and copies them into games of the user's own.</summary>
internal static partial class GameSamples
{
   private const string APPS = "apps";
   private const string JSON = ".json";
   private const int LONGEST_PATH = 260;

   private static readonly string manifest = $"{GameProject.REFERENCE_FOLDER}/{GameProject.FILE}";

   /// <summary>Folders never copied: what a build made, caches and version control.</summary>
   private static readonly IReadOnlyCollection<string> skipped = ["build", "__pycache__", ".git"];

   private static readonly IReadOnlyCollection<string> source_endings = [".c", ".cc", ".cpp", ".h", ".hpp", ".inc"];

   /// <summary>The engine's libraries any game can link.</summary>
   private static readonly IReadOnlyList<string> game_libraries = ["test_kit", "battle_kit"];

   /// <summary>All samples of the engine.</summary>
   /// <returns>The samples, and what is wrong with those left out.</returns>
   public static (List<GameSample> found, List<string> problems) discover()
   {
      List<GameSample> found = [];
      List<string> problems = [];

      try
      {
         foreach (string file in GameTemplates.manifests_in(Path.Combine(EngineFolder.required, APPS),
                                                            GameSample.FILE))
         {
            try
            {
               found.Add(GameSample.load(file));
            }
            catch (DocumentError e)
            {
               problems.Add(e.Message);
            }
         }
      }
      catch (DocumentError e)
      {
         problems.Add(e.Message);
      }

      return (found, problems);
   }

   // -- copying ---------------------------------------------------------------------------------------------------

   /// <summary>Copies a sample into a new folder, as a game that needs nothing outside it but the engine.</summary>
   /// <param name="sample">The sample.</param>
   /// <param name="folder">The folder; it does not exist or is empty.</param>
   /// <param name="name">The game's name, or null for the folder's.</param>
   /// <returns>The project manifest's path.</returns>
   public static string copy(GameSample sample, string folder, string? name = null)
   {
      string game = check_target(folder);
      List<string> files = PlainPath.files_below(sample.folder, skipped).Where(f => f != GameSample.FILE).ToList();

      foreach (string file in files)
      {
         string target = Path.Combine(game, file);
         Directory.CreateDirectory(Path.GetDirectoryName(target)!);
         File.WriteAllBytes(target, File.ReadAllBytes(Path.Combine(sample.folder, file)));
      }

      Dictionary<string, string> moved = [];

      foreach ((GameTemplate template, string to) in sample.shared)
      {
         List<string> copies = GameTemplates.apply(template, Path.Combine(game, to));

         foreach ((string file, string copied) in template.files().Zip(copies))
         {
            moved[PathText.real(Path.Combine(template.folder, file))] = copied;
         }
      }

      foreach (string file in files.Where(file => file.EndsWith(JSON)))
      {
         follow_moved(sample.folder, game, file, moved);
      }

      string project = PlainPath.below(game, manifest);
      rename(project, sample, name ?? Path.GetFileName(game));
      Builds.ExclusionManifest.keep_effect_items(project, game);
      List<string> problems = outside_paths(game);
      return problems.Count == 0 ? project : throw new DocumentError(
         $"the copy of {sample.id} in {game} still leads out of its folder: {string.Join("; ", problems)}");
   }

   /// <summary>Refuses a folder that belongs to the engine or this program, or holds something.</summary>
   private static string check_target(string folder)
   {
      string target = PathText.real(folder);
      string?[] own = [AppContext.BaseDirectory, EngineFolder.path];

      if (own.OfType<string>().Select(PathText.real).FirstOrDefault(
             place => PathText.inside(target, place) is not null) is string place)
      {
         throw new DocumentError($"{target} is inside {place}, the engine's or the Studio's own files: copy the " +
                                 "sample into a folder of your own (for example in your home folder)");
      }

      return NewGame.is_free(target) ? target : throw new DocumentError(
         $"{target} is not an empty folder: a sample is copied into a new folder");
   }

   /// <summary>The folder a manifest's paths count from: the game's for the project manifest, else its own.</summary>
   private static string base_of(string game, string file)
   {
      return file == manifest ? game : Path.GetDirectoryName(PlainPath.below(game, file))!;
   }

   /// <summary>Makes the paths in a copied manifest lead to the copies of shared files.</summary>
   private static void follow_moved(string sample, string game, string file, Dictionary<string, string> moved)
   {
      string path = PlainPath.below(game, file);
      object? data = PlainPath.read(path);
      JsonLayout? layout = JsonLayout.detect(File.ReadAllText(path), data);
      int count = 0;
      object? changed = with_texts(data, text =>
      {
         if (!GameSample.is_relative_path(text) ||
             !moved.TryGetValue(PathText.real(Path.Combine(base_of(sample, file), text)), out string? copied))
         {
            return text;
         }

         string relative = PathText.relative(copied, base_of(game, file));
         count += relative == text ? 0 : 1;
         return relative;
      });

      if (count > 0)
      {
         JsonText.save(path, changed, layout);
      }
   }

   /// <summary>A value with every text in it changed.</summary>
   private static object? with_texts(object? value, Func<string, string> change)
   {
      switch (value)
      {
         case JsonObject entries:
            JsonObject made = [];

            foreach ((string key, object? entry) in entries)
            {
               made[key] = with_texts(entry, change);
            }

            return made;

         case JsonArray list:
            return new JsonArray(list.Select(entry => with_texts(entry, change)));

         case string text:
            return change(text);

         default:
            return value;
      }
   }

   private static void rename(string project, GameSample sample, string name)
   {
      JsonObject data = PlainPath.read(project) as JsonObject ??
                        throw new DocumentError($"{project}: not a project manifest");
      JsonLayout? layout = JsonLayout.detect(File.ReadAllText(project), data);
      data["name"] = GameNames.build(name);

      if (data.child("rom") is JsonObject rom)
      {
         rom["title"] = GameNames.rom_title(name);
         rom["code"] = GameNames.ROM_CODE;
      }

      data.child_or_new("editor")["sample"] = new JsonObject { ["id"] = sample.id, ["version"] = sample.version };
      JsonText.save(project, data, layout);
   }

   // -- checking --------------------------------------------------------------------------------------------------

   /// <summary>What in a game leads out of its folder, so the game could not be moved or given away.</summary>
   public static List<string> outside_paths(string folder)
   {
      string game = PathText.real(folder);
      List<string> problems = [];

      foreach (string file in PlainPath.files_below(game, skipped))
      {
         string path = PlainPath.below(game, file);

         if (file.EndsWith(JSON))
         {
            try
            {
               problems.AddRange(outside_in(ManifestFiles.json(path), game, base_of(game, file))
                                    .Select(text => $"{file}: {text} leads out of the game folder"));
            }
            catch (UnreadableFile e)
            {
               problems.Add($"{file}: cannot read it ({e.Message})");
            }
         }
         else if (source_endings.Contains(Path.GetExtension(file)))
         {
            problems.AddRange(include().Matches(File.ReadAllText(path, Encoding.UTF8))
                                       .Select(match => match.Groups["file"].Value)
                                       .Where(named => leads_out(Path.GetDirectoryName(path)!, named, game))
                                       .Select(named => $"{file}: #include \"{named}\" leads out of the game folder"));
         }
      }

      JsonObject? project = PlainPath.try_read(PlainPath.below(game, manifest));

      if (project is null)
      {
         problems.Add($"{manifest}: missing or unreadable");
         return problems;
      }

      object? libraries = project.get("libraries", new JsonArray());
      problems.AddRange((libraries as JsonArray ?? [libraries])
                        .Where(library => library is not string name || !game_libraries.Contains(name))
                        .Select(library => $"{manifest}: library {JsonText.repr(library)} is not one the engine " +
                                           $"links for any game ({string.Join(", ", game_libraries)})"));
      return problems;
   }

   private static List<string> outside_in(object? data, string game, string place)
   {
      List<string> found = [];
      with_texts(data, text =>
      {
         bool is_outside = text.Length <= LONGEST_PATH && Manifests.is_absolute(text)
            ? Path.Exists(text)
            : GameSample.is_relative_path(text) && leads_out(place, text, game);

         if (is_outside)
         {
            found.Add(text);
         }

         return text;
      });
      return found;
   }

   private static bool leads_out(string folder, string path, string game)
   {
      return PlainPath.goes_up(path) && PathText.inside(Path.Combine(folder, path), game) is null;
   }

   [GeneratedRegex("""^\s*#\s*include\s+"(?<file>[^"]+)""" + "\"", RegexOptions.Multiline)]
   private static partial Regex include();
}
