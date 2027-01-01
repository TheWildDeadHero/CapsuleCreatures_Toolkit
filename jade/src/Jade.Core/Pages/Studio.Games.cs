using Jade.Core.Documents;
using Jade.Core.Games;
using Jade.Core.Games.Upgrades;
using Jade.Core.Json;
using Jade.Core.Pages.Games;
using Jade.Core.Pages.Plugins;
using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Jade.Core.Projects;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>New games, samples, the game's world, upgrades and the view of other files.</summary>
public sealed partial class Studio
{
   private const string ADD_WORLD = "Add world to game";
   private const string CREATE_WORLD = "Create a new world";
   private const string UPGRADE_GAME = "Upgrade game";
   private const string NEEDS_GAME = "Open or make a game first (Studio > Open project... or New game...)";
   private const string WORLD_PAGE = "world";

   private JsonFilePanel? data_view;

   /// <summary>Told when the user picks Quit; the window closes as if its own button was used.</summary>
   public event Action? quit_asked;

   /// <summary>Shows the project's code page.</summary>
   public void show_code_page()
   {
      (page_of(ProjectManifest.ITSELF) as TabbedPage)?.show_panel("codepage");
      show_page(ProjectManifest.ITSELF);
   }

   /// <summary>Opens the game again, as it is on disk now. Changes that are not saved are lost.</summary>
   internal async Task open_again()
   {
      if (project is not null)
      {
         await open(project.path, true);
      }
   }

   /// <summary>Reads the opened game's plugins, shows their tabs, and says how the page in front is.</summary>
   private async Task greet()
   {
      Document? opened = project;
      string loaded = "";

      if (OpenPlugins.page_of(page) is ProjectPage game)
      {
         OpenPlugins plugins = game.plugins;
         await plugins.load();

         // Another game may have been opened meanwhile; it greets for itself.
         if (opened != project)
         {
            return;
         }

         if (plugins.plugins.Count > 0)
         {
            game.plugin_checks.ask_again();
            page.documents_changed();
            refresh();
            loaded = await plugins_text(plugins);
         }
      }

      if ((page.greeting ?? "") + loaded is { Length: > 0 } text)
      {
         say(text.TrimStart(';', ' '));
      }
   }

   /// <summary>Which plugins are loaded, after telling which are not.</summary>
   private async Task<string> plugins_text(OpenPlugins plugins)
   {
      if (plugins.added.errors is { Count: > 0 } errors)
      {
         await host.tell("Plugins",
                         $"Some plugins were not loaded:\n\n{string.Join('\n', errors.Select(e => e.problem))}");
      }

      return plugins.failures.Count > 0
         ? $"; Some plugins were not loaded: {string.Join("; ", plugins.failures)}"
         : $"; plugins: {string.Join(", ", plugins.added.loaded)}";
   }

   // -- new games -------------------------------------------------------------------------------------------------

   /// <summary>Makes a new game and opens it on its start map.</summary>
   public async Task new_game()
   {
      if (await new NewGameForm(true, await plugin_templates()).ask(host) is string made && await open(made))
      {
         show_start_map();
      }
   }

   /// <summary>Copies a sample project of the engine and opens the copy.</summary>
   public async Task open_sample()
   {
      SampleForm form = new();

      if (await form.ask(host) is not string made || !await open(made))
      {
         return;
      }

      string game = Path.GetDirectoryName(Path.GetDirectoryName(made))!;
      string build_hint = $"build it with the Build button (or ./build gba-release --game {game})";
      string done = $"{SampleForm.TITLE}: copied {form.sample!.name} into {game}";

      if (page_of(WORLD_PAGE).file is not null)
      {
         show_start_map();
         say($"{done}; {build_hint}");
      }
      else
      {
         show_page(pages.Any(p => p.id == "battle") ? "battle" : page.id);
         say($"{done} (battle data in data/starter); {build_hint}");
      }
   }

   /// <summary>The battle data templates of the open game's plugins.</summary>
   internal async Task<IReadOnlyList<PluginTemplate>> plugin_templates()
   {
      if (project is null || pages.OfType<ProjectPage>().FirstOrDefault() is not ProjectPage known)
      {
         return [];
      }

      await known.plugins.load();
      return known.plugins.added.templates.Select(found => new PluginTemplate(found.plugin, found.folder)).ToList();
   }

   private void show_start_map()
   {
      if (page_of(WORLD_PAGE) is not WorldPage { session: { } session })
      {
         return;
      }

      World world = session.world;
      string? name = world.file.data.child("start")?.text("map");
      name = name is not null && world.map_names.Contains(name) ? name : world.map_names.FirstOrDefault();
      show_page(WORLD_PAGE);

      if (name is not null)
      {
         session.select_map(name);
         say($"New game: the world starts on the map {name}; paint it on the Map tab, add tiles on the Tileset tab");
      }
   }

   // -- the game's world ------------------------------------------------------------------------------------------

   /// <summary>What the World page shows while there is no world.</summary>
   private Column no_world_view()
   {
      if (project is null)
      {
         return new Column(
            new Label("No game is open", TextStyle.Heading),
            new Label("Open a game's project manifest (its reference/project.json) or make a new game; its world " +
                      "shows here."),
            new Row(new Button("Open project...", () => attempt(choose_game)) { primary = true },
                    new Button("New game...", () => attempt(new_game))));
      }

      return new Column(
         new Label("This game has no world yet", TextStyle.Heading),
         new Label("A world holds the game's maps and tilesets. Create a new, empty one in the game (data/" +
                   "world.json), or add an existing world: the engine's map sandbox or another world file, " +
                   "imported into the game when it is outside it."),
         new Row(new Button(CREATE_WORLD, () => attempt(create_world)) { primary = true },
                 new Button("Add an existing world...", () => attempt(add_world))));
   }

   /// <summary>Gives the game a new, empty world.</summary>
   public async Task create_world()
   {
      if (project is null)
      {
         await host.tell(CREATE_WORLD, NEEDS_GAME);
         return;
      }

      // The game opens again afterwards, so every page's changes are saved or dropped first.
      if (!await settle_changes())
      {
         return;
      }

      string game = project.path;
      List<string> lines;

      try
      {
         lines = GameWorlds.create(ProjectManifest.open(game));
      }
      catch (Exception e) when (is_file_problem(e))
      {
         await host.tell(CREATE_WORLD, e.Message);
         return;
      }

      await open(game, true);
      show_page(WORLD_PAGE);
      say($"{CREATE_WORLD}: {lines[0]}; next: Tileset tab > New tileset..., then Map tab > New map... (the game " +
          "builds once its world has a map)");
   }

   /// <summary>Asks for a world and adds it to the game.</summary>
   public async Task add_world()
   {
      if (project is null)
      {
         await host.tell(ADD_WORLD, NEEDS_GAME);
         return;
      }

      if (await ask_world() is not string source || !await settle_changes())
      {
         return;
      }

      string game = project.path;
      List<string>? lines;

      try
      {
         Document manifest = ProjectManifest.open(game);
         AddWorldPlan add = GameWorlds.plan(manifest, source);

         if (add.action == AddWorldAction.Linked)
         {
            show_page(WORLD_PAGE);
            say($"The game names this world already ({add.relative})");
            return;
         }

         lines = await add_as_planned(manifest, add);
      }
      catch (Exception e) when (is_file_problem(e))
      {
         await host.tell(ADD_WORLD, e.Message);
         return;
      }

      if (lines is null)
      {
         return;
      }

      await open(game, true);
      show_page(WORLD_PAGE);
      say($"{ADD_WORLD}: {lines[^1]}");
      await host.tell(ADD_WORLD, string.Join('\n', lines));
   }

   private async Task<string?> ask_world()
   {
      List<string> choices = GameWorlds.sandbox is null ? ["World file..."] : ["Map sandbox", "World file..."];
      int? chosen = await host.ask_choice(
         ADD_WORLD, "Which world should the game use? The map sandbox is the engine's sample world (it comes with " +
                    "the Studio). A world from outside the game folder is imported into the game first.", choices);
      return chosen is null ? null
         : chosen < choices.Count - 1 ? GameWorlds.sandbox
         : await host.open_file(new FileQuestion(ADD_WORLD, ".json")
         {
            folder = ProjectManifest.game_folder(project!),
         });
   }

   /// <returns>What was done, or null when the user went back.</returns>
   private async Task<List<string>?> add_as_planned(Document manifest, AddWorldPlan add)
   {
      if (add.action == AddWorldAction.Link)
      {
         bool goes_on = add.replaces is null || await host.confirm(
            ADD_WORLD, $"The game names {add.replaces} now. Use {add.relative} instead?", "Use it");
         return goes_on ? GameWorlds.run(manifest, add) : null;
      }

      string into = add.creates ? "a new world" : "the game's world";
      ImportForm form = new(GameWorlds.target_of(manifest, add), World.open(add.source))
      {
         introduction = $"This world is not in the game yet. Its maps are imported into {into} ({add.relative}) " +
                        "first, then the game names it.",
         takes_every_map = true,
      };
      return await host.show_form($"{ADD_WORLD}: import into {add.relative}", form, "Import",
                                  () => form.plan is not null)
         ? GameWorlds.run(manifest, add, form.chosen_maps, form.chosen_tilesets) : null;
   }

   // -- upgrades --------------------------------------------------------------------------------------------------

   /// <summary>Offers to upgrade a game made with an older release before any of its files is opened.</summary>
   /// <param name="path">The project manifest.</param>
   /// <param name="is_settled">Whether unsaved changes have been asked about.</param>
   /// <returns>Whether it was upgraded (then changes are settled too); null: do not open it.</returns>
   private async Task<bool?> offer_upgrade(string path, bool is_settled)
   {
      GameUpgrade found = await host.background(() => GameUpgrade.plan(path));

      if (found.refused.Count > 0)
      {
         await host.tell(UPGRADE_GAME, "This game has files that cannot be upgraded to this release; nothing was " +
                                       $"changed:\n\n{GameUpgrade.shown(found.refused)}");
         return null;
      }

      if (found.files.Count == 0)
      {
         return false;
      }

      if ((!is_settled && !await settle_changes()) ||
          !await host.confirm(UPGRADE_GAME, found.describe(), "Upgrade"))
      {
         return null;
      }

      try
      {
         string? backup = found.apply();
         say($"{UPGRADE_GAME}: {found.files.Count} file(s) upgraded" +
             (backup is null ? "" : $"; originals in {backup}"));
         return true;
      }
      catch (Exception e) when (is_file_problem(e))
      {
         await host.tell(UPGRADE_GAME, $"The upgrade failed: {e.Message}");
         return null;
      }
   }

   // -- other files and the program itself ------------------------------------------------------------------------

   /// <summary>Shows a JSON file the editor has no page for.</summary>
   public async Task view_data_file()
   {
      JsonFilePanel shown = data_view ?? new JsonFilePanel(close_data_view) { host = host };

      if (await shown.choose(host))
      {
         data_view = shown;
      }
   }

   /// <summary>Shows a file that a page was asked to open and that is something else.</summary>
   internal async Task show_other_file(string path, string what)
   {
      JsonFilePanel shown = new(close_data_view) { host = host };

      if (await shown.show(path, host))
      {
         data_view = shown;
         refresh();
         say($"{Path.GetFileName(path)} is no {what}: shown read-only in the data view");
      }
   }

   private void close_data_view()
   {
      data_view = null;
      refresh();
   }

   private void record(bool on)
   {
      if (on)
      {
         recorder.start(host);
         say("Recording performance: use the editor, then uncheck Help > Record performance");
      }
      else
      {
         attempt(async () =>
         {
            string path = save_recording();
            say($"Performance report saved: {path}");
            await host.tell("Performance report", $"Saved to\n{path}");
         });
      }

      refresh();
   }

   private string save_recording() => recorder.stop(Path.Combine(settings.folder, "profiles"));

   private IEnumerable<string> recorder_notes()
   {
      yield return $"studio: page in front {page.id}; game {project?.path ?? "none"}";

      foreach (StudioPage part in pages)
      {
         yield return $"page {part.id}: {part.file ?? "nothing open"}";

         foreach (string line in part.notes)
         {
            yield return $"  {line}";
         }
      }
   }
}
