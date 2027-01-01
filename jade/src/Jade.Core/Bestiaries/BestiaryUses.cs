using System.Text.Json;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Projects;

namespace Jade.Core.Bestiaries;

/// <summary>
/// Where a bestiary names species and moves of the battle data, so it follows their renames there and keeps used ones
/// from being removed.
/// </summary>
public static class BestiaryUses
{
   private const string SPECIES = BestiaryFormat.SPECIES;

   /// <summary>The bestiary of the game some battle data belongs to, or null.</summary>
   /// <param name="battle_path">The battle manifest.</param>
   /// <param name="open">The game's open documents: they count, not what is on the disk.</param>
   public static string? file_for(string battle_path, Workspace open)
   {
      string battle = PathText.real(battle_path);

      try
      {
         if (GameProject.find(battle) is not string found)
         {
            return null;
         }

         Document project = open.find(found) ?? ProjectManifest.open(found);
         OrderedDictionary<string, string> files = ProjectManifest.files_of(project);
         string? used = files.GetValueOrDefault("battle") ??
                        (files.TryGetValue("maps", out string? world) ? battle_of(world, open) : null);
         return used == battle && BestiaryFile.path_of(project) is string path &&
                (open.find(path) is not null || File.Exists(path)) ? path : null;
      }
      catch (DocumentError)
      {
         return null;
      }
   }

   /// <summary>The research tasks that count a move.</summary>
   /// <param name="data">The bestiary.</param>
   /// <param name="where">Its file name, for the lines.</param>
   /// <param name="move">The move.</param>
   /// <param name="new_name">Its new name, or null to only look.</param>
   /// <returns>A line per use.</returns>
   public static List<string> of_move(JsonObject data, string where, string move, string? new_name = null)
   {
      List<string> found = [];

      foreach (JsonObject task in tasks(data).Where(task => task.text("move") == move))
      {
         found.Add($"{where}: research task {Rules.text_of(task.get("name"))}");
         task["move"] = new_name ?? move;
      }

      return found;
   }

   /// <summary>The entries, defaults and values that name a species.</summary>
   /// <param name="data">The bestiary.</param>
   /// <param name="where">Its file name, for the lines.</param>
   /// <param name="species">The species.</param>
   /// <param name="new_name">Its new name, or null to only look.</param>
   /// <returns>A line per use.</returns>
   public static List<string> of_species(JsonObject data, string where, string species, string? new_name = null)
   {
      List<string> found = [];

      void look(JsonObject from, string key, string line)
      {
         object? value = from.get(key);

         if (!species.Equals(value) && (value as JsonArray)?.Contains(species) != true)
         {
            return;
         }

         found.Add($"{where}: {line}");

         if (new_name is not null)
         {
            from[key] = value is JsonArray list
               ? new JsonArray(list.Select(item => species.Equals(item) ? new_name : item))
               : new_name;
         }
      }

      foreach (JsonObject entry in data.array("entries")?.objects().Where(e => species.Equals(e.get(SPECIES))) ?? [])
      {
         look(entry, SPECIES, $"entry {Rules.text_of(entry.get("key"))}");
      }

      List<string> naming = BestiaryEdits.parameters_of(data, SPECIES);

      foreach (JsonObject parameter in data.array("parameters")?.objects().Where(
                  p => naming.Contains(p.text("name") ?? "")) ?? [])
      {
         look(parameter, "default", $"parameter {parameter.text("name")} default");
      }

      foreach ((string key, object? given) in data.child("values") ?? [])
      {
         if (given is JsonObject own)
         {
            naming.ForEach(parameter => look(own, parameter, $"{key} {parameter}"));
         }
      }

      return found;
   }

   /// <summary>The research tasks of a bestiary.</summary>
   internal static List<JsonObject> tasks(JsonObject data)
   {
      return data.array("functions")?.objects().Where(function => function.text("kind") == BestiaryFormat.RESEARCH)
                 .SelectMany(function => function.array("tasks")?.objects() ?? []).ToList() ?? [];
   }

   private static string? battle_of(string world, Workspace open)
   {
      try
      {
         return (open.find(world)?.data ?? JsonText.load(world)).text("battle") is string relative
            ? PathText.real(Path.Combine(Path.GetDirectoryName(world)!, relative))
            : null;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         return null;
      }
   }
}
