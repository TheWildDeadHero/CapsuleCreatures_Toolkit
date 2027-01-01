using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Pages.Plugins;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The World page: the maps and what stands on them.</summary>
public sealed class WorldPage : TabbedPage
{
   /// <summary>Maps up to which the whole world is compiled at once; a larger one compiles in the background.</summary>
   private const int MAPS_CHECKED_AT_ONCE = 64;

   private readonly MapPanel map_panel;
   private readonly MapAdditions additions = new();
   private readonly IReadOnlyList<PagePanel> own_panels;
   private readonly PluginTabs plugin_tabs;

   /// <summary>Creates the page.</summary>
   public WorldPage()
   {
      map_panel = new MapPanel(this);
      plugin_tabs = new PluginTabs(this, PluginTabs.WORLD);
      own_panels =
      [
         map_panel, new TilesetPanel(this), new LevelsPanel(this), new ModesPanel(this), new MapFieldPanel(this),
         new BehaviorsPanel(this), new WorldDoorsPanel(this), new InteractionsPanel(this), new RegionsPanel(this),
         new EncountersPanel(this, additions), new EventsPanel(this, additions),
         new LocationsPanel(this, additions), new ObjectsPanel(this, additions),
         new OverrideSetsPanel(this, additions), new BestiaryPanel(this),
      ];
      additions.checks.Add(plugin_notices);
   }

   /// <inheritdoc/>
   public override string id => "world";

   /// <inheritdoc/>
   public override string title => "World";

   /// <inheritdoc/>
   public override string file_key => "maps";

   /// <inheritdoc/>
   public override IReadOnlyList<PagePanel> panels => [.. own_panels, .. plugin_tabs.panels];

   /// <summary>The map editor's state, or null while no world is open. Every tab follows its map.</summary>
   public MapSession? session { get; private set; }

   /// <inheritdoc/>
   public override IReadOnlyList<Document> documents => session?.world.open_documents ?? [];

   /// <summary>The world file is saved with a map or tileset, so it names it.</summary>
   internal override IReadOnlyList<Document> saved_now
   {
      get
      {
         return session?.world.file is { dirty: true } file && base.saved_now is { Count: > 0 } shown
            ? shown.Union(Document.unsaved_with(file).Where(document => document.dirty)).ToList()
            : session?.world.file is { dirty: true } alone ? [alone] : base.saved_now;
      }
   }

   /// <inheritdoc/>
   internal override IEnumerable<string> notes
   {
      get
      {
         return session is not MapSession open ? ["no world open"]
            : [
               $"world {open.world.file.path}: {open.world.map_names.Count} maps, " +
               $"{open.world.tileset_names.Count} tilesets",
               $"map {open.map_name}",
            ];
      }
   }

   /// <summary>Whether the world compiles; a large one is not compiled while it opens.</summary>
   internal override string? greeting
   {
      get
      {
         return session?.world is not World world ? null
            : world.map_names.Count > MAPS_CHECKED_AT_ONCE
               ? $"{world.map_names.Count} maps, {world.tileset_names.Count} tilesets: World > Validate compiles the " +
                 "whole world in the background"
            : world.compile_later()().error is string error ? $"compile error: {error}" : "world compiles";
      }
   }

   /// <inheritdoc/>
   protected override Document? undo_document => panel.undo_document ?? session?.undo_target;

   /// <inheritdoc/>
   public override IReadOnlyList<Menu> menus =>
   [
      new Menu("World",
      [
         new MenuEntry("New world...", () => attempt(new_world)),
            new MenuEntry("Open world...", () => attempt(open_world)),
         new MenuEntry("Import from another world...", () => attempt(import_world))
         {
            enabled = session is not null,
            tip = "Import maps and tilesets from another world, with the tilesets, sheet images and behaviors they " +
                  "need",
         },
         .. studio is not Studio game ? [] : new[]
         {
            new MenuEntry("Add world to game...", () => attempt(game.add_world)) { tip = Studio.ADD_WORLD_TIP },
         },
         new MenuEntry(), new MenuEntry("Validate", () => attempt(validate)) { enabled = session is not null },
      ]),
   ];

   private IReadOnlyList<MapNotice> plugin_notices(World world, string map)
   {
      return OpenPlugins.page_of(this)?.plugin_checks.world_notices(world, map, () => session?.check_again()) ?? [];
   }

   private async Task new_world()
   {
      if (await host.open_folder("Folder for the new world") is not string folder)
      {
         return;
      }

      string path = Path.Combine(folder, "world.json");
      World.create(path, Path.GetFileName(folder));
      await show_world(path);
   }

   private async Task open_world()
   {
      if (await host.open_file(new FileQuestion("Open world", ".json")) is string path)
      {
         await show_world(path);
      }
   }

   /// <summary>Opens a world alone, instead of the game.</summary>
   private async Task show_world(string path)
   {
      if (studio is not null)
      {
         await studio.open(path);
      }
      else
      {
         open(path);
      }
   }

   private async Task import_world()
   {
      if (session?.world is not World world ||
          await host.open_file(new FileQuestion("Import from world", ".json")) is not string path)
      {
         return;
      }

      World source = World.open(path);
      ImportForm form = new(world, source);

      if (!await host.show_form(form.title, form, "Import", () => form.plan is not null) ||
          form.plan is not ImportPlan plan)
      {
         return;
      }

      List<string> report = WorldImport.run(world, source, plan);

      if (plan.maps.Count > 0)
      {
         session.select_map(plan.maps[0].new_name);
      }

      session.undo_world_first();
      session.refresh();
      say($"{report[0]} (unsaved: Save all writes it)");

      if (report.Count > 1)
      {
         await host.tell("Import", string.Join('\n', report));
      }
   }

   /// <summary>Shows a map on the Map tab.</summary>
   public void show_map(string? name)
   {
      session?.select_map(name);
      show_panel(map_panel.id);
   }

   /// <summary>Compiles the whole world as the build does and says what is wrong.</summary>
   public async Task validate()
   {
      if (session?.world is not World world)
      {
         say("Validate: no world is open");
         return;
      }

      Func<Compiled<CompiledWorld>> compile = world.compile_later();
      bool is_large = world.map_names.Count > MAPS_CHECKED_AT_ONCE;

      if (is_large)
      {
         say("Compiling the whole world in the background...");
      }

      string? error = (is_large ? await host.background(compile) : compile()).error;

      // Another world may be open by now.
      if (session?.world == world)
      {
         say(error is null ? "The world compiles." : $"compile error: {error}");

         if (error is not null)
         {
            await host.tell("Validate", error);
         }
      }
   }

   /// <inheritdoc/>
   public override void save()
   {
      session?.world.save_all();
      base.save();
   }

   /// <inheritdoc/>
   public override void undo()
   {
      if (panel == map_panel)
      {
         session?.undo();
      }
      else
      {
         base.undo();
      }
   }

   /// <inheritdoc/>
   public override void redo()
   {
      if (panel == map_panel)
      {
         session?.redo();
      }
      else
      {
         base.redo();
      }
   }

   /// <inheritdoc/>
   protected override void open_file(string path)
   {
      session = new MapSession(World.open(path, workspace), additions);
      session.changed += refresh;
      session.status += say;
      session.world.followed += lines => say($"battle: {string.Join(", ", lines)}");
   }

   /// <inheritdoc/>
   protected override void close_file()
   {
      session?.world.close();
      session = null;
   }

   /// <inheritdoc/>
   protected override Node closed_view()
   {
      return new Column(
         new Label("No world is open", TextStyle.Heading),
         new Label("Open a world (its world.json) or make a new one; its maps, tilesets and the world's other panels " +
                   "show " +
                   "here then."),
         new Row(new Button("New world...", () => attempt(new_world)),
                 new Button("Open world...", () => attempt(open_world))));
   }
}

/// <summary>The Map tab.</summary>
/// <param name="page">The page it is on.</param>
public sealed class MapPanel(WorldPage page) : PagePanel
{
   /// <inheritdoc/>
   public override string id => "map";

   /// <inheritdoc/>
   public override string title => "Map";

   /// <inheritdoc/>
   public override Node view()
   {
      return page.session is MapSession session ? new MapEditor(session) { weight = 1 }
         : new Label("No world is open.");
   }

   /// <summary>The map editor follows its session's own events.</summary>
   public override void documents_changed()
   {
   }
}
