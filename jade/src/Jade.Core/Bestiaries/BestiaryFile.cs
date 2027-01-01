using System.Text.RegularExpressions;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Projects;
using Jade.Core.Worlds;

namespace Jade.Core.Bestiaries;

/// <summary>Finds a game's bestiary file and makes a new one.</summary>
public static partial class BestiaryFile
{
   /// <summary>Key of the project manifest that names the bestiary.</summary>
   public const string KEY = "bestiary";

   /// <summary>The habitat function of a new bestiary.</summary>
   public const string HABITAT_NAME = "habitat";

   private const string NEW_FILE = "data/bestiary.json";
   private const string NEW_DEX = "national";
   private const string NEW_ENTRY = "entry";
   private const int FIRST_SUFFIX = 2;

   /// <summary>The file a project names, or null.</summary>
   /// <exception cref="DocumentError">The project's key is no relative path.</exception>
   public static string? path_of(Document project)
   {
      return project.data.get(KEY) switch
      {
         null => null,
         string { Length: > 0 } relative => PathText.real(Path.Combine(ProjectManifest.game_folder(project), relative)),
         _ => throw new DocumentError(
            $"{Path.GetFileName(project.path)}: '{KEY}' must be a path relative to the game folder"),
      };
   }

   /// <summary>A key for a species that no other entry has.</summary>
   /// <param name="species">The species.</param>
   /// <param name="taken">The keys there are.</param>
   public static string key_for(string species, IReadOnlyCollection<string> taken)
   {
      string key = other_characters().Replace(species.ToLowerInvariant(), "_").Trim('_');
      key = key.Length == 0 ? NEW_ENTRY : char.IsAsciiDigit(key[0]) ? $"{NEW_ENTRY}_{key}" : key;
      return !taken.Contains(key) ? key : Enumerable.Range(FIRST_SUFFIX, taken.Count + 1)
                                                    .Select(n => $"{key}_{n}").First(k => !taken.Contains(k));
   }

   /// <summary>
   /// Makes a game's bestiary, written with the next save: an entry per species, one dex of all of them, and the
   /// habitat function in a game with a world. One undo step.
   /// </summary>
   /// <param name="project_path">The project manifest, or a file of its game.</param>
   /// <param name="world">The game's open world, or null to open it.</param>
   /// <param name="fill">Whether every species gets an entry.</param>
   public static Bestiary create(string project_path, World? world = null, bool fill = true)
   {
      (Document project, world) = Bestiary.open_game(project_path, world);

      if (project.data.get(KEY) is object named)
      {
         throw new DocumentError($"{Path.GetFileName(project.path)} names a bestiary already " +
                                 $"({Compilers.Overworld.Rules.text_of(named)})");
      }

      string path = PathText.real(Path.Combine(ProjectManifest.game_folder(project), NEW_FILE));

      if (File.Exists(path) || Directory.Exists(path) || world?.is_taken(path) == true)
      {
         throw new DocumentError($"{NEW_FILE} exists already");
      }

      JsonObject data = new()
      {
         ["schema"] = BestiaryFormat.SCHEMA,
         ["entries"] = new JsonArray(),
         ["dexes"] = new JsonArray([new JsonObject { ["name"] = NEW_DEX, ["entries"] = BestiaryFormat.ALL }]),
         ["parameters"] = new JsonArray(),
         ["areas"] = new JsonArray(),
         ["functions"] = new JsonArray(world is null ? [] : [new JsonObject
         {
            ["name"] = HABITAT_NAME, ["kind"] = BestiaryFormat.HABITAT,
         }]),
         ["values"] = new JsonObject(),
      };
      Bestiary? made = null;
      EditGroup.run("New bestiary", () =>
      {
         project.edit("New bestiary", () => project.data[KEY] = NEW_FILE);
         Document document = world?.start_undoable(path, BestiaryFormat.SCHEMA, data) ??
                             new Document(data, path, BestiaryFormat.SCHEMA);
         document.mark_unsaved();
         made = new Bestiary(project, document, world);
         fill_new(data.array("entries")!, fill ? made.species_names() : []);

         if (made.compile().error is string error)
         {
            throw new DocumentError(error);
         }
      });
      return made!;
   }

   private static void fill_new(JsonArray entries, IReadOnlyList<string> species)
   {
      List<string> taken = [];

      foreach (string name in species)
      {
         taken.Add(key_for(name, taken));
         entries.Add(new JsonObject { ["key"] = taken[^1], ["species"] = name });
      }

      if (entries.Count == 0)
      {
         entries.Add(new JsonObject { ["key"] = $"{NEW_ENTRY}_1" });
      }
   }

   [GeneratedRegex("[^0-9a-z]+")]
   private static partial Regex other_characters();
}
