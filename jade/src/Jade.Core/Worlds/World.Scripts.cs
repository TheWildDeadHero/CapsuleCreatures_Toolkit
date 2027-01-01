using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>The scripts the world's events, objects and rules name.</content>
public sealed partial class World
{
   private (string key, ScriptReading reading)? names_read;

   /// <summary>The scripts manifest of the game, when the world itself names none.</summary>
   public string? game_scripts => NearbyFiles.project_of(file.path) is not null
      ? NearbyFiles.named(file.path, "scripts")
      : null;

   /// <summary>The scripts manifest the world uses: its own, else the game's; null without one.</summary>
   public string? scripts_path => file.data.text("scripts") is { Length: > 0 } relative
      ? Documents.PathText.real(resolve(relative))
      : game_scripts;

   /// <summary>The names scripts, maps and rules can use, or why they can't be read. They are those of the saved
   /// scripts, read again when a file changed.
   /// </summary>
   public Compiled<ScriptNames> names()
   {
      if (scripts_path is not string path)
      {
         return new Compiled<ScriptNames>(null, "the world names no scripts manifest");
      }

      ScriptReading reading = read_names(path);
      return new Compiled<ScriptNames>(reading.names, reading.problem);
   }

   private ScriptReading read_names(string path)
   {
      IEnumerable<long> times = map_names.Select(name => path_of("maps", name)).Append(file.path)
                                         .Select(name => File.GetLastWriteTimeUtc(name).Ticks);
      string key = $"{path}|{string.Join(',', script_times(path))}|{string.Join(',', times)}";

      if (names_read is not { } hit || hit.key != key)
      {
         names_read = hit = (key, ScriptNames.read(path));
      }

      return hit.reading;
   }

   /// <summary>Names the scripts manifest in the world; null leaves it to the game.</summary>
   public static void set_scripts(JsonObject world, string folder, string? path)
   {
      if (path is null)
      {
         world.Remove("scripts");
      }
      else
      {
         world["scripts"] = Path.IsPathRooted(path) ? Documents.PathText.relative(path, folder)
                                                    : path.Replace('\\', '/');
      }
   }
}
