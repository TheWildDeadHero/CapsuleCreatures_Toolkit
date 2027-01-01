using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages.Projects;
using Jade.Core.Plugins;

namespace Jade.Core.Pages.Plugins;

/// <summary>
/// The open game's plugins. Their manifests are read at once; what their Python code declares is asked when a panel
/// first needs it.
/// </summary>
/// <param name="page">The page with the game's project manifest.</param>
internal sealed class OpenPlugins(ProjectPage page)
{
   private Document? read_for;
   private Task? loading;

   /// <summary>The plugins the game lists.</summary>
   public IReadOnlyList<GamePlugin> plugins { get; private set; } = [];

   /// <summary>Why the list or the plugins' code could not be read, or null.</summary>
   public string? problem { get; private set; }

   /// <summary>What the plugins add.</summary>
   public Contributions added { get; private set; } = Contributions.none;

   /// <summary>The plugins' data, or null before their connectors are known.</summary>
   public PluginData? data { get; private set; }

   /// <summary>Connectors that could not be read.</summary>
   public IReadOnlyList<string> broken_connectors { get; private set; } = [];

   /// <summary>Whether the plugins' code has been asked.</summary>
   public bool is_loaded { get; private set; }

   /// <summary>Whether a plugin of the game has a connector.</summary>
   public bool has_connector => plugins.Any(plugin => plugin.manifest?.connector is not null);

   /// <summary>The page with the plugins of the game a page belongs to, or null in a test of the page alone.</summary>
   public static ProjectPage? page_of(StudioPage page)
   {
      return page as ProjectPage ?? page.studio?.pages.OfType<ProjectPage>().FirstOrDefault();
   }

   /// <summary>The plugins of the game a page belongs to, or null in a test of the page alone.</summary>
   public static OpenPlugins? of(StudioPage page) => page_of(page)?.plugins;

   /// <summary>What did not load, with the plugin's folder; empty when everything did.</summary>
   public IReadOnlyList<string> failures =>
      [.. added.errors.Select(error => $"{error.folder}: {error.problem}"), .. new[] { problem }.OfType<string>()];

   /// <summary>A plugin's name for the user.</summary>
   public string title_of(string id)
   {
      return plugins.FirstOrDefault(plugin => plugin.manifest?.id == id)?.manifest!.title ?? id;
   }

   /// <summary>Reads the manifests of a game that was opened.</summary>
   public void look()
   {
      if (page.project == read_for)
      {
         return;
      }

      read_for = page.project;
      plugins = [];
      problem = null;
      added = Contributions.none;
      data = null;
      broken_connectors = [];
      is_loaded = false;
      loading = null;

      try
      {
         plugins = read_for is null ? [] : GamePlugin.all(read_for);
      }
      catch (DocumentError e)
      {
         problem = e.Message;
      }
   }

   /// <summary>Reads everything again.</summary>
   public void reload()
   {
      read_for = null;
      look();
   }

   /// <summary>Asks the plugins' code what they declare, once for a game.</summary>
   public Task load()
   {
      look();
      return loading ??= plugins.Count == 0 ? finish_empty() : ask();
   }

   /// <summary>A request to the plugins, with the game as it is in the editor.</summary>
   public PluginRequest request(params IReadOnlyList<PluginCall> calls)
   {
      return new PluginRequest(page.project!.path, page.workspace.unsaved, calls);
   }

   /// <summary>Follows a rename in the battle data into the plugins' blocks and what their own code knows, as part of
   /// the edit it is called in.</summary>
   /// <param name="list">The battle data's list, such as "moves".</param>
   /// <param name="old">The entry's name.</param>
   /// <param name="name">Its new name, or null to only look it up.</param>
   /// <param name="label">What the change is called.</param>
   /// <returns>Where the name was found.</returns>
   /// <exception cref="DocumentError">A plugin failed.</exception>
   public IReadOnlyList<string> follow_battle_rename(string list, string old, string? name, string label)
   {
      load_now();

      if (data is null)
      {
         return [];
      }

      List<string> places = [];
      EditGroup.run(label, () => places = follow_known(data, list, old, name, label));
      return places;
   }

   private List<string> follow_known(PluginData data, string list, string old, string? name, string label)
   {
      List<string> places = data.follow_battle_rename(list, old, name, label);

      if (!added.follows_renames)
      {
         return places;
      }

      PluginRequest question = request(new PluginCall("rename", new JsonObject
      {
         ["kind"] = list, ["old"] = old, ["new"] = name, ["label"] = label,
      }));
      JsonObject answer = (JsonObject)question.run()[0].required!;

      if (name is not null)
      {
         data.take(answer.child("changed")!, label);
      }

      return [.. places, .. answer.array("places")!.Cast<string>()];
   }

   /// <summary>Asks the plugins' code at once, for an edit that needs the answer.</summary>
   private void load_now()
   {
      look();

      if (is_loaded)
      {
         return;
      }

      if (plugins.Count == 0)
      {
         is_loaded = true;
         return;
      }

      take(page.project!, declarations().run());
      loading = Task.CompletedTask;
   }

   private Task finish_empty()
   {
      is_loaded = true;
      return Task.CompletedTask;
   }

   private async Task ask()
   {
      Document asked_for = page.project!;
      List<PluginAnswer> answers = await page.host.background(declarations().run);

      // Another game may have been opened meanwhile, or an edit needed the answer sooner.
      if (asked_for == read_for && !is_loaded)
      {
         take(asked_for, answers);
      }
   }

   private PluginRequest declarations()
   {
      List<GamePlugin> connecting = plugins.Where(p => p.problem is null && p.manifest!.connector is not null)
                                           .ToList();
      return request(new PluginCall("connectors", new JsonObject
      {
         ["folders"] = new JsonArray(connecting.Select(plugin => plugin.folder)),
      }), new PluginCall("contributions", []));
   }

   private void take(Document asked_for, List<PluginAnswer> answers)
   {
      List<string> problems = [];
      List<Connector> connectors = [];
      broken_connectors = [];

      if (answers[0].result is JsonArray described)
      {
         List<JsonObject> known = described.objects().ToList();
         connectors = known.Where(c => c.text("error") is null).Select(Connector.of).ToList();
         broken_connectors = known.Select(c => c.text("error")).OfType<string>().ToList();
      }
      else
      {
         problems.Add(answers[0].error!);
      }

      if (answers[1].result is JsonObject told)
      {
         added = new Contributions(told);
      }
      else
      {
         problems.Add(answers[1].error!);
      }

      data = new PluginData(asked_for, page.workspace, connectors, page);
      problem = problems.Count == 0 ? null : string.Join('\n', problems.Distinct());
      is_loaded = true;
   }
}
