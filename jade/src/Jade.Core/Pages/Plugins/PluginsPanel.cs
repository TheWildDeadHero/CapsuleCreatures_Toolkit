using Jade.Core.Documents;
using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Jade.Core.Plugins;

namespace Jade.Core.Pages.Plugins;

/// <summary>
/// The game's plugins: what each adds, its commands and its windows. Commands and windows are Python code and run as
/// programs beside this one, on the saved game.
/// </summary>
internal sealed class PluginsPanel : PagePanel
{
   private const string MAP_EDITOR = "map-editor";
   private const double LIST_WIDTH = 260;

   private readonly ProjectPage page;
   private readonly OpenPlugins plugins;
   private readonly PluginPrograms programs;
   private string? folder;

   public PluginsPanel(ProjectPage page)
   {
      this.page = page;
      plugins = page.plugins;
      programs = page.programs;
      programs.changed += refresh;
   }

   public override string id => "plugins";

   public override string title => "Plugins";

   protected override IEnumerable<Panel> inner_panels => [programs];

   public override Node view()
   {
      if (!plugins.is_loaded)
      {
         load();
      }

      GamePlugin? shown = plugins.plugins.FirstOrDefault(plugin => plugin.folder == folder) ??
                          plugins.plugins.FirstOrDefault();
      List<ListEntry> entries = plugins.plugins.Select(plugin => new ListEntry(plugin.folder, name_of(plugin))
      {
         detail = problem_of(plugin) is null ? plugin.manifest?.version : "not loaded",
         style = problem_of(plugin) is null ? TextStyle.Normal : TextStyle.Error, tip = plugin.folder,
      }).ToList();
      return new Column(
         new Row(new Label(plugins.is_loaded ? $"{entries.Count} plugin(s) in the project's list"
                              : "Reading the plugins...") { weight = 1 },
                 new Button("Reload", () =>
                 {
                    plugins.reload();
                    refresh();
                 })
                 {
                    tip = "Read the plugins again (after their files changed)",
                 }),
         plugins.problem is null ? null : new Label(plugins.problem, TextStyle.Error) { selectable = true },
         new Split(true, new EntryList(entries, shown?.folder, chosen =>
                         {
                            folder = chosen;
                            refresh();
                         })
                         {
                            key = "plugins", width = LIST_WIDTH,
                         },
                   new Scroll(shown is null ? new Column() : details(shown)) { key = shown?.folder, weight = 1 })
         {
            weight = 1,
         },
         programs.log());
   }

   private async void load()
   {
      await plugins.load();
      refresh();
   }

   private static string name_of(GamePlugin plugin) => plugin.manifest?.title ?? Path.GetFileName(plugin.folder);

   private string? problem_of(GamePlugin plugin)
   {
      string? told = plugins.added.errors.FirstOrDefault(error => PathText.real(error.folder) == plugin.folder).problem;
      return plugin.problem ?? told;
   }

   private Column details(GamePlugin plugin)
   {
      string? problem = problem_of(plugin);
      PluginManifest? manifest = plugin.manifest;

      if (manifest is null)
      {
         return new Column(new Label(name_of(plugin), TextStyle.Heading),
                           new Label(problem!, TextStyle.Error) { selectable = true });
      }

      Contributions added = plugins.added;
      List<PluginWindow> windows = added.windows.Where(window => window.plugin == manifest.id).ToList();
      List<PluginCommand> commands = added.commands.Where(command => command.plugin == manifest.id).ToList();
      List<PluginExtra> extras = added.extras.Where(extra => extra.plugin == manifest.id).ToList();
      List<string> data = [.. added.formats.Where(f => f.plugin == manifest.id).Select(f => f.title),
                           .. added.previews.Where(p => p.plugin == manifest.id).Select(p => p.title)];
      return new Column(
      [
         new Label(manifest.title, TextStyle.Heading),
         new Label($"{manifest.id}, version {manifest.version}, plugin API {manifest.api}", TextStyle.Muted)
         {
            selectable = true,
         },
         new Label(plugin.folder, TextStyle.Muted) { selectable = true },
         problem is null ? null : new Label(problem, TextStyle.Error) { selectable = true },
         manifest.connector is null ? null
            : new Row(new Label("It puts data on the game's records.") { weight = 1 },
                      new Button("Plugin data", () => page.show_panel("plugin-data"))),
         data.Count == 0 ? null : new Label($"On the Plugin data tab: {string.Join(", ", data)}"),
         windows.Count == 0 ? null : new Group("Windows", new Column(windows.Select(window_button).ToArray())),
         commands.Count == 0 ? null : new Group("Commands", new Column(commands.Select(command_row).ToArray())),
         extras.Count == 0 ? null : new Group("In the Python editors", extras_view(extras)),
      ]);
   }

   private Row window_button(PluginWindow window)
   {
      return new Row(new Button($"Open {window.title}", () => programs.open(window))
                     {
                        tip = "The window runs in the Python editor, on the saved game",
                     },
                     new Label(window.suffixes.Count == 0 ? "" : $"opens {string.Join(", ", window.suffixes)}",
                               TextStyle.Muted));
   }

   private Row command_row(PluginCommand command)
   {
      return new Row(new Button($"{command.name}...", () => programs.run(command)) { key = command.name },
                     new Label(command.help) { weight = 1 });
   }

   private Column extras_view(List<PluginExtra> extras)
   {
      List<PluginExtra> of_bestiary = extras.Where(extra => extra.kind == PluginExtra.BESTIARY_TAB).ToList();
      List<PluginExtra> of_map = extras.Except(of_bestiary).ToList();
      return new Column(extras_row(of_map, "map editor", MAP_EDITOR, "maps"),
                        extras_row(of_bestiary, "bestiary editor", PluginPrograms.BESTIARY_EDITOR, PluginPrograms.BESTIARY));
   }

   private Row? extras_row(List<PluginExtra> extras, string name, string tool, string file)
   {
      if (extras.Count == 0)
      {
         return null;
      }

      string what = string.Join(", ", extras.Select(extra => $"{extra.kind.Replace('_', ' ')} {extra.title}".Trim()));
      return new Row(new Label(what) { weight = 1 },
                     new Button($"Open the Python {name}", () => programs.open_editor(name, tool, file)));
   }
}
