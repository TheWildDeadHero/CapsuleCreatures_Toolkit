using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Scripts;

namespace Jade.Core.Battles.Structure;

/// <summary>What the game's scripts name of the battle.</summary>
internal static class ScriptUses
{
   private const string SOURCES = "*.cscript";

   /// <summary>The lines of the game's scripts a pattern matches.</summary>
   public static List<string> find(BattleProject project, Regex pattern, bool skips_comments = false)
   {
      List<string> found = [];

      if (project.scripts_file is not string manifest)
      {
         return found;
      }

      string folder = Path.GetDirectoryName(manifest)!;

      foreach (string file in Directory.EnumerateFiles(folder, SOURCES, SearchOption.AllDirectories)
                  .Order(StringComparer.Ordinal))
      {
         try
         {
            string name = Path.GetRelativePath(folder, file).Replace('\\', '/');
            found.AddRange(lines_of(project, file).Index()
                               .Where(one => pattern.IsMatch(skips_comments ? one.Item.Split("//")[0] : one.Item))
                               .Select(one => $"{name}: line {one.Index + 1}"));
         }
         catch (Exception e) when (e is IOException or UnauthorizedAccessException)
         {
            // A file that can't be read is the scripts page's to report.
         }
      }

      return found;
   }

   /// <summary>Lets the scripts follow a new name.</summary>
   /// <returns>Where they did.</returns>
   public static List<string> follow(BattleProject project, string word, IReadOnlyList<string> kinds, string old,
                                     string name, IReadOnlyList<(string old, string name)>? identifiers = null,
                                     string? mark = null)
   {
      if (old == name || project.scripts_file is not string manifest)
      {
         return [];
      }

      ScriptFollowing done = ScriptProject.follow(manifest, project.workspace, new StatementName(word, kinds, mark),
                                                  old, name, identifiers);
      done.documents.ForEach(project.follow);
      return done.places.Select(place => $"scripts: {place}").ToList();
   }

   private static IEnumerable<string> lines_of(BattleProject project, string file)
   {
      return project.workspace.find(PathText.real(file)) is { is_text: true } open
         ? (open.data.text("text") ?? "").Split('\n') : File.ReadLines(file);
   }
}
