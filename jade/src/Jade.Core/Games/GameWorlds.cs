using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Worlds;

namespace Jade.Core.Games;

/// <summary>What adding a world to a game does.</summary>
internal enum AddWorldAction
{
   /// <summary>Nothing: the game names it already.</summary>
   Linked,

   /// <summary>The game names it from now on; it is in the game's folder.</summary>
   Link,

   /// <summary>Its maps are imported into the game's own world first; it is outside the game.</summary>
   Import,
}

/// <summary>How a world is added to a game.</summary>
/// <param name="action">What it takes.</param>
/// <param name="source">The world file chosen.</param>
/// <param name="target">The world file the game will name.</param>
/// <param name="relative">Its path from the game's folder.</param>
/// <param name="replaces">What the game names now, or null.</param>
/// <param name="creates">Whether an import makes a new world file.</param>
internal sealed record AddWorldPlan(AddWorldAction action, string source, string target, string relative,
                                    string? replaces, bool creates);

/// <summary>Gives a game its world: a new one, one in its folder, or maps of one outside it.</summary>
internal static class GameWorlds
{
   private const string KEY = "maps";
   private const string NEW_FILE = "data/world";
   private const string JSON = ".json";
   private const int LAST_COPY = 99;

   /// <summary>The engine's sample world, or null when there is none.</summary>
   public static string? sandbox
   {
      get
      {
         string? path = EngineFolder.path is string engine
            ? Path.Combine(engine, "apps", "sandbox_map", "data", "world.json")
            : null;
         return File.Exists(path) ? path : null;
      }
   }

   /// <summary>Works out how a world is added.</summary>
   /// <param name="project">The game's project manifest.</param>
   /// <param name="source">The world file.</param>
   /// <exception cref="DocumentError">It is no world.</exception>
   public static AddWorldPlan plan(Document project, string source)
   {
      string game = PathText.real(ProjectManifest.game_folder(project));
      string from = PathText.real(source);

      if (problem_of(from) is string problem)
      {
         throw new DocumentError($"{from}: not a world file ({problem})");
      }

      string? current = ProjectManifest.files_of(project).GetValueOrDefault(KEY);
      string? named = project.data.text(KEY);

      if (PathText.inside(from, game) is string inside)
      {
         return current == from
            ? new AddWorldPlan(AddWorldAction.Linked, from, from, inside, null, false)
            : new AddWorldPlan(AddWorldAction.Link, from, from, inside, named, false);
      }

      bool is_usable = current is not null && PathText.inside(current, game) is not null &&
                       (!Path.Exists(current) || problem_of(current) is null);
      string target = is_usable ? current! : new_file(game, true);
      return new AddWorldPlan(AddWorldAction.Import, from, target, PathText.relative(target, game),
                              current is not null && current != target ? named : null, !Path.Exists(target));
   }

   /// <summary>The world an import goes into: the game's, or a new one that is not saved yet.</summary>
   public static World target_of(Document project, AddWorldPlan add)
   {
      return add.creates ? started(project, add.target) : World.open(add.target);
   }

   /// <summary>Makes a new world in a game and names it in the project manifest; both are saved.</summary>
   /// <param name="project">The game's project manifest.</param>
   /// <param name="with_start">Whether it gets a tileset and a map to start with.</param>
   /// <returns>What was done, a line for each.</returns>
   /// <exception cref="DocumentError">The game has a world.</exception>
   public static List<string> create(Document project, bool with_start = false)
   {
      string game = PathText.real(ProjectManifest.game_folder(project));
      string? current = ProjectManifest.files_of(project).GetValueOrDefault(KEY);

      if (Path.Exists(current))
      {
         throw new DocumentError($"the game has a world already ({project.data.text(KEY)})");
      }

      string target = current is not null && PathText.inside(current, game) is not null ? current
         : new_file(game, false);
      string relative = PathText.relative(target, game);
      World world = started(project, target);
      List<string> lines = with_start
         ? [$"new world {relative}", .. StarterWorld.fill(world)]
         : [$"new empty world {relative} (no tileset or map yet)"];
      finish(project, world, relative, lines);
      lines.Add($"{KEY}: {relative}");
      return lines;
   }

   /// <summary>Adds a world to a game; the project manifest and the world are saved.</summary>
   /// <param name="project">The game's project manifest.</param>
   /// <param name="add">How, from <see cref="plan"/>.</param>
   /// <param name="maps">The maps imported; null: all.</param>
   /// <param name="tilesets">Tilesets imported besides those of the maps.</param>
   /// <returns>What was done, a line for each.</returns>
   public static List<string> run(Document project, AddWorldPlan add, IReadOnlyList<string>? maps = null,
                                  IReadOnlyList<string>? tilesets = null)
   {
      if (add.action == AddWorldAction.Linked)
      {
         return [$"the game names this world already ({add.relative})"];
      }

      List<string> lines = [];
      World world = target_of(project, add);

      if (add.action == AddWorldAction.Import)
      {
         World source = World.open(add.source);
         IReadOnlyList<string> chosen = maps ?? source.map_names;

         if (chosen.Count == 0 && (tilesets ?? []).Count == 0)
         {
            throw new DocumentError($"{add.source}: nothing to import (the world has no maps)");
         }

         lines.AddRange(WorldImport.run(world, source, chosen, tilesets ?? []));
      }

      finish(project, world, add.relative, lines);
      lines.Add($"{KEY}: {add.relative}{(add.replaces is null ? "" : $" (was {add.replaces})")}");
      return lines;
   }

   private static void finish(Document project, World world, string relative, List<string> lines)
   {
      if (follow_battle(project, world) is string note)
      {
         lines.Add(note);
      }

      world.save_all();
      link(project, relative);
      project.save();
   }

   /// <summary>Makes a world name the game's battle data, unless it names some in the game already.</summary>
   private static string? follow_battle(Document project, World world)
   {
      if (ProjectManifest.files_of(project).GetValueOrDefault("battle") is not string battle || !File.Exists(battle))
      {
         return null;
      }

      if (world.file.data.text("battle") is string named &&
          PathText.inside(PlainPath.below(world.file.folder, named), ProjectManifest.game_folder(project)) is not null)
      {
         return null;
      }

      string relative = PathText.relative(battle, world.file.folder);
      world.file.edit("Battle data", () => world.file.data["battle"] = relative);
      return $"battle data: {relative} (the game's)";
   }

   /// <summary>Names a world in the project manifest, before the other data files.</summary>
   private static void link(Document project, string relative)
   {
      if (project.data.text(KEY) == relative)
      {
         return;
      }

      project.edit("Add world to game", () =>
      {
         JsonObject data = project.data;

         if (data.ContainsKey(KEY))
         {
            data[KEY] = relative;
            return;
         }

         int first = data.Keys.ToList().FindIndex(key => ProjectManifest.game_files.Any(file => file.key == key));
         data.Insert(first < 0 ? data.Count : first, KEY, relative);
      });
   }

   private static World started(Document project, string path)
   {
      Document file = Document.create(path, MapFormat.WORLD_SCHEMA);
      file.data["id"] = project.data.text("name") is { Length: > 0 } name ? name
         : Path.GetFileName(ProjectManifest.game_folder(project));
      Workspace documents = new();
      documents.adopt(file, documents);
      return World.open(path, documents);
   }

   private static string new_file(string game, bool may_be_a_world)
   {
      string first = PlainPath.below(game, NEW_FILE + JSON);

      if (!Path.Exists(first) || (may_be_a_world && problem_of(first) is null))
      {
         return first;
      }

      const int FIRST_COPY = 2;
      return Enumerable.Range(FIRST_COPY, LAST_COPY - FIRST_COPY + 1)
                       .Select(number => PlainPath.below(game, $"{NEW_FILE}_{number}{JSON}"))
                       .FirstOrDefault(path => !Path.Exists(path)) ??
             throw new DocumentError($"no free name for a new world beside {first}");
   }

   /// <summary>Why a file does not open as a world, or null when it does.</summary>
   private static string? problem_of(string path)
   {
      try
      {
         World.open(path);
         return null;
      }
      catch (Exception e) when (e is DocumentError or ManifestError or IOException or UnauthorizedAccessException or
                                     JsonException)
      {
         return e.Message;
      }
   }
}
