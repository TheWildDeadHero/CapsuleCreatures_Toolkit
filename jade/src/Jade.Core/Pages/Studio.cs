using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages.Builds;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>
/// The Studio without its window: the open game, the pages and the menus. The application shows <see cref="view"/>
/// below a menu bar of <see cref="menus"/>, and a line for <see cref="Panel.status"/>.
/// </summary>
public sealed partial class Studio : Panel
{
   /// <summary>The program's name.</summary>
   public const string NAME = "CapsuleCreatures Studio";

   /// <summary>What Add world to game does.</summary>
   internal const string ADD_WORLD_TIP = "Name a world in the open game (the map sandbox's or a world file); a world " +
                                         "from outside the game is imported into it first";

   /// <summary>Ends a command's text when a question follows.</summary>
   private const string MORE = "...";

   private const double LIST_WIDTH = 150;
   private const double LOG_HEIGHT = 220;

   private readonly Recorder recorder;
   private bool is_start_skipped;

   /// <summary>Creates the Studio.</summary>
   /// <param name="settings">What it remembers for the user.</param>
   /// <param name="pages">Its pages, or null for all of them.</param>
   public Studio(UserSettings settings, IReadOnlyList<StudioPage>? pages = null)
   {
      this.settings = settings;
      this.pages = pages ?? StudioPages.create();
      page = this.pages[0];
      workspace = new Workspace();
      use(workspace);
      recorder = new Recorder(recorder_notes);
      build = new BuildPanel(settings, () => project, save_all);
      build.status += say;
      build.changed += refresh;

      foreach (StudioPage part in this.pages)
      {
         part.studio = this;
         part.status += say;
         part.changed += refresh;
      }
   }

   /// <summary>Builds the open game and starts it.</summary>
   internal BuildPanel build { get; }

   /// <summary>The pages, in the order of the list.</summary>
   public IReadOnlyList<StudioPage> pages { get; }

   /// <summary>What is remembered for the user.</summary>
   public UserSettings settings { get; }

   /// <summary>The page in front.</summary>
   public StudioPage page { get; private set; }

   /// <summary>The open game's documents.</summary>
   public Workspace workspace { get; private set; }

   /// <summary>The open game's project manifest, or null.</summary>
   public Document? project { get; private set; }

   /// <summary>Whether a document has unsaved changes.</summary>
   public bool dirty => workspace.unsaved.Count > 0;

   /// <inheritdoc/>
   public override string id => "studio";

   /// <summary>The window's title.</summary>
   public override string title
   {
      get
      {
         return $"{(game_name is null ? "" : $"{game_name} - ")}{page.title}{(dirty ? " *" : "")} - {NAME}";
      }
   }

   /// <summary>The open game's name, or its folder's where it has none.</summary>
   private string? game_name => project?.data.text("name") ??
      (project is null ? null : Path.GetFileName(ProjectManifest.game_folder(project)));

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [.. pages, build];

   /// <summary>The menu bar: the Studio's own menus around those of the page in front.</summary>
   public IReadOnlyList<Menu> menus => [studio_menu(), edit_menu(), .. page.menus, build.menu(), help_menu()];

   private bool shows_start => !is_start_skipped && pages.All(p => p.file is null);

   /// <summary>A page by its id.</summary>
   public StudioPage page_of(string page_id) => pages.First(p => p.id == page_id);

   /// <summary>Brings a page to the front.</summary>
   public void show_page(string page_id)
   {
      data_view = null;

      if (page.id != page_id)
      {
         page.stop();
         page = page_of(page_id);
         page.documents_changed();
      }

      refresh();
   }

   /// <inheritdoc/>
   public override void stop()
   {
      page.stop();
      build.stop_build();

      if (recorder.is_recording)
      {
         attempt(() => { save_recording(); });
      }
   }

   /// <inheritdoc/>
   public override Node view()
   {
      if (shows_start)
      {
         return start_view();
      }

      List<ListEntry> entries = pages.Select(p => new ListEntry(p.id, p.title + (p.dirty ? " *" : ""))
      {
         tip = p.file is null ? "nothing open" : shown_path(p.file),
      }).ToList();
      Node shown = new Split(true, new EntryList(entries, page.id, show_page) { key = "pages", width = LIST_WIDTH },
                             front_view())
      {
         key = "page", weight = 1,
      };
      return new Column(build.buttons(), build.is_shown
                           ? new Split(false, shown, new Embedded(build) { key = "log", height = LOG_HEIGHT })
                           {
                              key = "with_log", weight = 1,
                           }
                           : shown);
   }

   private Node front_view()
   {
      return data_view is not null ? new Embedded(data_view) { key = data_view.id, weight = 1 }
         : page.id == WORLD_PAGE && page.file is null ? no_world_view() with { key = "no_world", weight = 1 }
         : new Embedded(page) { key = page.id, weight = 1 };
   }

   // -- files -----------------------------------------------------------------------------------------------------

   /// <summary>Opens a game (its project.json) or a world alone (world.json), after asking about unsaved changes.
   /// </summary>
   /// <returns>Whether it is open.</returns>
   public Task<bool> open(string path) => open(path, false);

   /// <param name="path">The game or world.</param>
   /// <param name="is_settled">Whether unsaved changes have been asked about.</param>
   private async Task<bool> open(string path, bool is_settled)
   {
      if (is_game(path))
      {
         if (await offer_upgrade(path, is_settled) is not bool is_upgraded)
         {
            return false;
         }

         is_settled |= is_upgraded;
      }

      if (!is_settled && !await settle_changes())
      {
         return false;
      }

      Document? manifest = null;
      OrderedDictionary<string, string> files = [];

      try
      {
         // A world.json is opened alone, on the World page.
         if (GameFile.is_world(path))
         {
            files["maps"] = Path.GetFullPath(path);
         }
         else
         {
            manifest = ProjectManifest.open(path);
            files = ProjectManifest.files_of(manifest);
            files[ProjectManifest.ITSELF] = manifest.path;
         }
      }
      catch (Exception e) when (is_file_problem(e))
      {
         await host.tell("Open project", $"{path}: {e.Message}");
         return false;
      }

      data_view = null;
      List<string> problems = open_pages(manifest, files);
      trail.clear();
      settings.remember_file(path);
      page = pages.FirstOrDefault(p => p.file is not null) ?? pages[0];
      refresh();

      if (problems.Count > 0)
      {
         await host.tell("Open project", $"Some of the game's files are not open:\n\n{string.Join('\n', problems)}");
      }

      await greet();
      return true;
   }

   /// <summary>Asks for a game and opens it.</summary>
   public async Task choose_game()
   {
      if (await host.open_file(new FileQuestion("Open project", ".json")) is string path)
      {
         await open(path);
      }
   }

   /// <summary>Saves the document in front, and those that share an undo step with it.</summary>
   public void save_current()
   {
      List<Document> wanted = page.saved_now.OrderBy(names_others).ToList();

      if (wanted.Count > 0 && attempt(() => wanted.ForEach(document => document.save())))
      {
         say($"Saved {string.Join(", ", wanted.Select(document => Path.GetFileName(document.path)))}");
      }
   }

   /// <summary>Whether a document names others: it is saved last, so it never names a file that is not there.
   /// </summary>
   private static bool names_others(Document document)
   {
      return document.schema is MapFormat.WORLD_SCHEMA or ProjectManifest.SCHEMA;
   }

   /// <summary>Saves every document with changes.</summary>
   /// <returns>Whether everything was written.</returns>
   public bool save_all()
   {
      bool is_saved = attempt(() => workspace.save_all(names_others));

      if (is_saved)
      {
         say("Saved");
      }

      return is_saved;
   }

   /// <summary>Asks about unsaved changes, if there are any.</summary>
   /// <returns>Whether to go on.</returns>
   public async Task<bool> settle_changes()
   {
      if (!dirty)
      {
         return true;
      }

      string names = string.Join('\n', workspace.unsaved.Select(shown_path));
      return await host.ask_to_save($"These files have unsaved changes:\n\n{names}") switch
      {
         true => save_all(),
         false => true,
         null => false,
      };
   }

   private string shown_path(Document document) => shown_path(document.path);

   private string shown_path(string path)
   {
      return project is null ? path : PathText.shown(path, ProjectManifest.game_folder(project));
   }

   /// <summary>Whether a file is a project manifest that can be read; else opening it says what is wrong.</summary>
   private static bool is_game(string path)
   {
      try
      {
         return JsonText.load(path).text("schema") == ProjectManifest.SCHEMA;
      }
      catch (Exception e) when (is_file_problem(e))
      {
         return false;
      }
   }

   private static bool is_file_problem(Exception e)
   {
      return e is DocumentError or ManifestError or JsonException or IOException or UnauthorizedAccessException;
   }

   /// <summary>Opens each file on its page; a page without one is closed, so nothing of the last game stays.</summary>
   /// <returns>What could not be opened.</returns>
   private List<string> open_pages(Document? manifest, OrderedDictionary<string, string> files)
   {
      List<string> problems = [];

      foreach (StudioPage part in pages)
      {
         part.close();
      }

      use(new Workspace());
      project = manifest is null ? null : workspace.adopt(manifest, this);

      foreach (StudioPage part in pages)
      {
         if (!files.TryGetValue(part.file_key, out string? path))
         {
            continue;
         }

         if (!File.Exists(path))
         {
            problems.Add($"{part.title}: {path} does not exist");
            continue;
         }

         try
         {
            part.open(path);
         }
         catch (Exception e) when (is_file_problem(e))
         {
            problems.Add($"{part.title}: {path} did not open ({e.Message})");
         }
      }

      return problems;
   }

   private void use(Workspace documents)
   {
      workspace = documents;
      documents.changed += () =>
      {
         // Documents of a game that was closed meanwhile no longer matter.
         if (documents == workspace)
         {
            page.documents_changed();
            refresh();
         }
      };

      foreach (StudioPage part in pages)
      {
         part.workspace = documents;
      }
   }

   // -- menus and the start page ----------------------------------------------------------------------------------

   private Menu studio_menu()
   {
      return new Menu("Studio",
      [
         .. game_entries(), new MenuEntry(), .. page_entries(), new MenuEntry(),
         .. settings_asked is null ? [] : new[] { settings_entry, new MenuEntry() },
         new MenuEntry("Quit", () => quit_asked?.Invoke()),
      ]);
   }

   private MenuEntry save_entry => new("Save", save_current)
   {
      shortcut = "Ctrl+S", enabled = page.saved_now.Count > 0, tip = "Save the file you are editing",
   };

   private IEnumerable<MenuEntry> page_entries()
   {
      return pages.Select((p, i) => new MenuEntry($"Go to {p.title}", () => show_page(p.id))
      {
         shortcut = $"Ctrl+{i + 1}",
      });
   }

   /// <summary>What opens, makes and saves games.</summary>
   private IReadOnlyList<MenuEntry> game_entries()
   {
      return
      [
         new MenuEntry("Open project...", () => attempt(choose_game)) { shortcut = "Ctrl+O" },
         new MenuEntry("New game...", () => attempt(new_game))
         {
            tip = "A new game folder from a battle data template (Blank, Starter, ...)",
         },
         new MenuEntry("Open a sample...", () => attempt(open_sample))
         {
            tip = "Copy one of the engine's sample projects (Starter Battle, Map Sandbox) into a new folder and " +
                  "open it as your own game",
         },
         new MenuEntry("Add world to game...", () => attempt(add_world))
         {
            tip = ADD_WORLD_TIP,
         },
         new MenuEntry("Open data file (read-only)...", () => attempt(view_data_file))
         {
            tip = "Show a JSON file as a tree without editing it (e.g. world/scripts/story.json, ui/menus.json)",
         },
         new MenuEntry("Recent projects")
         {
            entries = settings.recent_files.Select(
               path => new MenuEntry(path, () => attempt(() => (Task)open(path)))).ToList(),
            enabled = settings.recent_files.Count > 0,
         },
         save_entry,
         new MenuEntry("Save all", () => save_all())
         {
            shortcut = "Ctrl+Shift+S", enabled = dirty, tip = "Save every changed file of the game",
         },
      ];
   }

   private Menu help_menu()
   {
      return new Menu("Help",
      [
         new MenuEntry("Record performance", () => record(!recorder.is_recording))
         {
            ticked = recorder.is_recording,
            tip = "Records where the editor spends its time; uncheck to save the report",
         },
      ]);
   }

   private Menu edit_menu()
   {
      string? undo = page.undo_label;
      string? redo = page.redo_label;
      return new Menu("Edit",
      [
         new MenuEntry(undo is null ? "Undo" : $"Undo {undo}", page.undo)
         {
            shortcut = "Ctrl+Z", enabled = undo is not null,
         },
         new MenuEntry(redo is null ? "Redo" : $"Redo {redo}", page.redo)
         {
            shortcut = "Ctrl+Y", enabled = redo is not null,
         },
      ]);
   }

   private Node start_view()
   {
      List<ListEntry> recent = settings.recent_files.Select(path => new ListEntry(path, path)).ToList();
      return new Column(
         new Label(NAME, TextStyle.Heading),
         new Label("Open a game's project manifest (its reference/project.json) to edit its world, assets, scripts, " +
                   "battle data, build settings and code page in one window."),
         new Row(new Button("Open project...", () => attempt(choose_game)) { primary = true },
                 new Button("New game...", () => attempt(new_game)),
                 new Button("Open a sample...", () => attempt(open_sample))),
         new Label("Recent projects", TextStyle.Heading),
         new EntryList(recent, null, path => attempt(() => (Task)open(path))) { key = "recent", weight = 1 },
         new Row(new Button("Continue without a project", () =>
         {
            is_start_skipped = true;
            refresh();
         })));
   }
}
