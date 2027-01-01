using Jade.Core.Bestiaries;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages.Plugins;
using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Jade.Core.Plugins;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>
/// The Bestiary tab: the game's entries, dexes, parameters, areas, habitats, reveal rules, held items and research.
/// </summary>
public sealed class BestiaryPanel : WorldPanel
{
   private const int PROBLEMS_SHOWN = 8;

   private readonly IReadOnlyList<BestiaryTab> own_tabs;
   private BestiaryTab shown_tab;
   private Bestiary? bestiary;
   private string? why_none;
   private Document? last_changed;

   /// <summary>Creates the tab.</summary>
   /// <param name="page">The page it is on.</param>
   public BestiaryPanel(WorldPage page) : base(page)
   {
      own_tabs =
      [
         new BestiaryEntriesTab(this), new BestiaryDexesTab(this), new BestiaryParametersTab(this),
         new BestiaryAreasTab(this), new BestiaryHabitatTab(this), new BestiaryRevealTab(this),
         new BestiaryHeldItemsTab(this), new BestiaryResearchTab(this),
      ];
      shown_tab = own_tabs[0];
   }

   private OpenPlugins? plugins => OpenPlugins.of(page);

   /// <summary>The bestiary shown, or null.</summary>
   internal Bestiary? current => bestiary;

   /// <inheritdoc/>
   public override string id => "bestiary";

   /// <inheritdoc/>
   public override string title => "Bestiary";

   /// <summary>The project manifest right after New bestiary, else the bestiary.</summary>
   public override Document? undo_document =>
      world is World open && last_changed is Document last && open.open_documents.Contains(last) &&
      (last.undo_label ?? last.redo_label) is not null
         ? last
         : bestiary?.document;

   /// <inheritdoc/>
   public override Node view()
   {
      return world is null ? new Label("No world is open: the bestiary belongs to the game the world is in.")
         : base.view();
   }

   /// <inheritdoc/>
   public override void stop() => shown_tab.stop();

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      resolve(open);
      List<BestiaryTab> tabs = [.. own_tabs, .. plugin_tabs()];

      if (tabs.All(tab => tab.id != shown_tab.id))
      {
         shown_tab = tabs[0];
      }

      if (bestiary is not Bestiary found)
      {
         return new Column(new Label(why_none ?? "") { key = "heading" }, new Row(new_button(open)));
      }

      return new Column(
         new Label(heading(found)) { key = "heading" },
         new Row([function_button(found, BestiaryFormat.HABITAT, "Add habitat function",
                                  "The areas each entry's species appears in, from the world's encounter tables"),
                  function_button(found, BestiaryFormat.HELD_ITEMS, "Add held items function",
                                  "Each entry's unowned held items, from its species in the battle data"),
                  .. plugins?.added.importers.Select(import_button) ?? []]),
         new Tabs(tabs.Select(tab => new Tab(tab.id, tab.title)).ToList(), shown_tab.id, show_tab,
                  shown_tab.view(found))
         {
            key = "bestiary tabs", weight = 1,
         },
         problems(found, open));
   }

   /// <summary>Changes the bestiary as one undo step.</summary>
   /// <param name="label">The step's name.</param>
   /// <param name="edit">The change.</param>
   /// <returns>Whether it went through.</returns>
   internal bool change(string label, Action<Bestiary> edit)
   {
      if (bestiary is not Bestiary found)
      {
         explain_missing(label);
         return false;
      }

      last_changed = found.document;
      return attempt(() => edit(found));
   }

   /// <summary>Runs something that asks first.</summary>
   internal void start(Func<Task> action) => attempt(action);

   /// <summary>Shows a line in the status bar.</summary>
   internal void tell(string message) => say(message);

   /// <summary>Says why a button does nothing now.</summary>
   /// <param name="action">What it would do.</param>
   /// <param name="missing">What has to be chosen first.</param>
   internal void explain_missing(string action, string missing = "bestiary")
   {
      if (world is not null && bestiary is null)
      {
         say($"{action}: {why_none ?? "the game names no bestiary"}");
      }
      else
      {
         explain(action, missing);
      }
   }

   private void show_tab(string id)
   {
      shown_tab.stop();
      shown_tab = own_tabs.Concat(plugin_tabs()).First(tab => tab.id == id);
      refresh();
   }

   private void resolve(World open)
   {
      try
      {
         if (bestiary is Bestiary before && before.world == open &&
             open.open_documents.Contains(before.project) && open.open_documents.Contains(before.document) &&
             BestiaryFile.path_of(before.project) == before.document.path)
         {
            return;
         }

         bestiary = Bestiary.for_world(open);
         why_none = bestiary is null ? "the game names no bestiary (New bestiary... makes one)" : null;
      }
      catch (Exception e) when (e is DocumentError or Compilers.ManifestError or IOException or
                                     UnauthorizedAccessException or System.Text.Json.JsonException)
      {
         (bestiary, why_none) = (null, e.Message);
      }
   }

   private static string heading(Bestiary found)
   {
      string battle = found.battle_path is string path ? Path.GetFileName(path) : "(no battle data)";
      return $"{found.file_name}: {found.entries.Count} entries, {found.dexes.Count} dexes, " +
             $"{found.parameters.Count} parameters, {found.areas.Count} areas; species from {battle}";
   }

   private Button? function_button(Bestiary found, string kind, string label, string tip)
   {
      return found.function(kind) is not null
         ? null
         : new Button(label, () => change(label, b => b.add_function(kind, kind))) { tip = tip };
   }

   private IEnumerable<BestiaryTab> plugin_tabs()
   {
      if (OpenPlugins.page_of(page) is not ProjectPage game)
      {
         return [];
      }

      return game.plugins.added.extras.Where(extra => extra.kind == PluginExtra.BESTIARY_TAB)
                 .Select(extra => new BestiaryPluginTab(this, extra, game.programs));
   }

   private Button import_button(BestiaryImporter importer)
   {
      return new Button(importer.title, () => start(() => import(importer)))
      {
         key = importer.id, tip = importer.description,
      };
   }

   /// <summary>Lets a plugin fill the bestiary from a file, as one undo step.</summary>
   private async Task import(BestiaryImporter importer)
   {
      if (world is not World open || bestiary is not Bestiary found || plugins is not OpenPlugins asked ||
          await host.open_file(new FileQuestion(importer.title, importer.endings)) is not string file)
      {
         return;
      }

      PluginRequest question = asked.request(new PluginCall("import_bestiary", new JsonObject
      {
         ["world"] = open.file.path, ["importer"] = importer.id, ["file"] = file, ["options"] = new JsonArray(),
      }));
      int before = found.document.revision;
      JsonObject answer = (JsonObject)(await host.background(question.run))[0].required!;

      if (found != bestiary || found.document.revision != before)
      {
         throw new DocumentError($"{importer.title}: the bestiary changed meanwhile; nothing was imported");
      }

      last_changed = found.document;
      EditGroup.run(importer.title, () => asked.data!.take(answer.child("changed")!, importer.title));

      if (answer.array("places")!.OfType<string>().ToList() is { Count: > 0 } report)
      {
         refresh();
         say(string.Join("; ", report));
      }
   }

   private Column problems(Bestiary found, World open)
   {
      List<MapNotice> notices =
      [
         .. found.notices(),
         .. OpenPlugins.page_of(page)?.plugin_checks.bestiary_notices(open, refresh) ?? [],
      ];

      if (notices.Count == 0)
      {
         return new Column(new Label("The bestiary compiles.") { key = "problems" });
      }

      IEnumerable<Label> lines = notices.Take(PROBLEMS_SHOWN).Select(
         n => new Label($"{n.level}: {n.message}",
                        n.is_error ? TextStyle.Error : TextStyle.Warning));
      int more = notices.Count - PROBLEMS_SHOWN;
      return new Column([.. lines, more > 0 ? new Label($"... and {more} more") : null]) { key = "problems" };
   }

   private Button new_button(World open)
   {
      return new Button("New bestiary...", () => create(open))
      {
         tip = "A bestiary for this game: an entry per species, one dex, the habitat function",
         enabled = NearbyFiles.project_of(open.file.path) is not null,
      };
   }

   private void create(World open)
   {
      if (NearbyFiles.project_of(open.file.path)?.manifest is not string project)
      {
         say("New bestiary: the world is in no game (no reference/project.json names it)");
         return;
      }

      if (attempt(() =>
      {
         bestiary = BestiaryFile.create(project, open);
         last_changed = bestiary.project;
      }))
      {
         say($"New bestiary {bestiary!.file_name} (unsaved: Save all writes it and project.json)");
      }
   }
}
