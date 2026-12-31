using Jade.Core.Compilers;
using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>What the game's scripts declare.</summary>
internal sealed record DeclaredNames(List<string> scripts, List<string> flags, List<string> variables);

/// <summary>The names other parts of the game give the battle: scripts, flags, places of the world.</summary>
internal static class GameNames
{
   private const string WORLD = "maps";
   private const string DEFAULT_BEHAVIOR = "normal";

   private static readonly DeclaredNames nothing = new([], [], []);

   /// <summary>What the game's scripts declare themselves, without what the compiler makes for the battle.</summary>
   public static DeclaredNames of_scripts(BattleProject project)
   {
      return names_of(project, false) ?? nothing;
   }

   /// <summary>What expressions of the battle can read, the names the compiler makes included; null when nothing can
   /// tell.</summary>
   public static DeclaredNames? of_expressions(BattleProject project) => names_of(project, true);

   private static DeclaredNames? names_of(BattleProject project, bool with_made)
   {
      if (project.scripts_file is not string manifest)
      {
         return null;
      }

      try
      {
         ScriptCompiler program = new OpenFiles(project.workspace).reading(() => ScriptBuild.load(manifest)).program;
         List<string> names(OrderedDictionary<string, ScriptNode> declared)
         {
            return declared.Where(one => with_made || !program.is_made(one.Value)).Select(one => one.Key)
                           .ToList();
         }

         return new DeclaredNames(names(program.scripts), names(program.flag_order), names(program.variables));
      }
      catch (UnreadableFile)
      {
         return null;   // The Scripts page reports it.
      }
   }

   /// <summary>What a field action can aim at, by the kind of target.</summary>
   public static Dictionary<string, List<string>> of_world(BattleProject project)
   {
      JsonObject world = [];

      try
      {
         if (project.game_file(WORLD) is string path && saved_or_open(project, path) is JsonObject given)
         {
            world = given;
         }
      }
      catch (Exception e) when (e is DocumentError or IOException or FormatException)
      {
         // The World page reports a manifest that can't be read.
      }

      return new Dictionary<string, List<string>>
      {
         ["behavior"] = world.Count == 0 ? []
            : world.ContainsKey("behaviors") ? world.names("behaviors") : [DEFAULT_BEHAVIOR],
         ["object"] = world.texts("object_kinds"), ["tag"] = world.texts("map_tags"),
      };
   }

   private static JsonObject? saved_or_open(BattleProject project, string path)
   {
      return project.workspace.find(PathText.real(path))?.data ?? JsonText.load(path);
   }
}
