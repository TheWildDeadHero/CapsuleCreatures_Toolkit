using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages.Projects;
using Jade.Core.Plugins;
using Jade.Core.Worlds;

namespace Jade.Core.Pages.Plugins;

/// <summary>
/// What the game's plugins find wrong in its world and bestiary. Their checks are Python code: they are asked in the
/// background, and what they said last stands until the next answer.
/// </summary>
internal sealed class PluginChecks(ProjectPage page)
{
   private const string CELL = "cell";
   private const string INFO = "info";

   /// <summary>The attach points on a map, and where a map's name ends in a record's.</summary>
   private static readonly Dictionary<string, string?> map_ends = new()
   {
      ["map"] = null, ["layer"] = "/", [CELL] = "@",
   };

   private static readonly HashSet<string> world_points = ["project", "world"];

   private readonly Answer of_world = new();
   private readonly Answer of_bestiary = new();

   /// <summary>What is wrong on a map, or in the whole world.</summary>
   /// <param name="world">The open world.</param>
   /// <param name="map">The map.</param>
   /// <param name="answered">Called when there is a newer answer.</param>
   public IReadOnlyList<MapNotice> world_notices(World world, string map, Action answered)
   {
      List<PluginCall> calls = [];
      Contributions added = page.plugins.added;

      if (page.plugins.data?.connectors.Count > 0)
      {
         calls.Add(new PluginCall("check", []));
      }

      if (added.checks_worlds)
      {
         calls.Add(new PluginCall("validate", new JsonObject { ["world"] = world.file.path, ["map"] = map }));
      }

      ask(of_world, map, calls, answers => answers.SelectMany((answer, i) => read(answer, calls[i].name)).Where(
             notice => !notice.is_remark && (notice.map is null || notice.map == map)).ToList(), answered);
      return of_world.notices;
   }

   /// <summary>What is wrong in the bestiary, with the plugin that says so.</summary>
   /// <param name="world">The open world.</param>
   /// <param name="answered">Called when there is a newer answer.</param>
   public IReadOnlyList<MapNotice> bestiary_notices(World world, Action answered)
   {
      List<PluginCall> calls = !page.plugins.added.checks_bestiaries ? []
         : [new PluginCall("validate_bestiary", new JsonObject { ["world"] = world.file.path })];
      ask(of_bestiary, "", calls, answers => answers.SelectMany(answer => read(answer, calls[0].name)).ToList(),
          answered);
      return of_bestiary.notices;
   }

   /// <summary>Lets everyone who was told what is wrong ask again: the plugins were read.</summary>
   public void ask_again()
   {
      foreach (Answer answer in new[] { of_world, of_bestiary })
      {
         answer.key = null;
         answer.answered?.Invoke();
      }
   }

   private async void ask(Answer answer, string about, List<PluginCall> calls,
                          Func<List<PluginAnswer>, List<MapNotice>> read_all, Action answered)
   {
      answer.answered = answered;

      if (page.project is not Document project || calls.Count == 0)
      {
         answer.notices = [];
         answer.key = null;
         return;
      }

      string key = $"{about}|{string.Join('|', page.workspace.documents.Select(d => $"{d.path}:{d.revision}"))}";

      if (answer.game != project)
      {
         (answer.game, answer.notices, answer.key) = (project, [], null);
      }

      if (answer.is_asking || answer.key == key)
      {
         return;
      }

      answer.key = key;
      answer.is_asking = true;
      List<MapNotice> found;

      try
      {
         PluginRequest question = page.plugins.request(calls);
         found = read_all(await page.host.background(question.run));
      }
      catch (DocumentError e)
      {
         found = [new MapNotice(true, e.Message)];
      }
      finally
      {
         answer.is_asking = false;
      }

      if (answer.game == page.project)
      {
         answer.notices = found;
         answered();
      }
   }

   private static IEnumerable<MapNotice> read(PluginAnswer answer, string call)
   {
      if (answer.result is not JsonArray rows)
      {
         return [new MapNotice(true, answer.error!)];
      }

      return rows.OfType<JsonArray>().Select(row => call switch
      {
         "check" => connector_notice(row),
         "validate_bestiary" => notice((string)row[0]!, $"{row[1]} [{row[4]}]", null),
         _ => notice((string)row[0]!, (string)row[1]!, row[2] as string),
      }).OfType<MapNotice>();
   }

   /// <summary>A problem of a plugin's data, or null when the record is on no map.</summary>
   private static MapNotice? connector_notice(JsonArray row)
   {
      (string point, string name) = ((string)row[3]!, (string)row[4]!);

      if (map_ends.TryGetValue(point, out string? end))
      {
         return notice((string)row[0]!, (string)row[2]!, end is null ? name : name.Split(end)[0]);
      }

      return world_points.Contains(point) ? notice((string)row[0]!, (string)row[2]!, null) : null;
   }

   private static MapNotice notice(string level, string message, string? map)
   {
      return new MapNotice(level == "error", message, map) { is_remark = level == INFO };
   }

   /// <summary>What the plugins said last, and to what.</summary>
   private sealed class Answer
   {
      public Document? game { get; set; }

      public string? key { get; set; }

      /// <summary>Shows a newer answer.</summary>
      public Action? answered { get; set; }

      public bool is_asking { get; set; }

      public List<MapNotice> notices { get; set; } = [];
   }
}
