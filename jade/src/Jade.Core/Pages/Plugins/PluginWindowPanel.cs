using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Jade.Core.Plugins;

namespace Jade.Core.Pages.Plugins;

/// <summary>
/// The tab of a panel a plugin adds to a page. The panel is Python code, so the tab opens it in a window of the Python
/// editor.
/// </summary>
internal sealed class PluginWindowPanel : PagePanel
{
   private readonly PluginWindow window;
   private readonly ProjectPage game;

   public PluginWindowPanel(PluginWindow window, ProjectPage game)
   {
      this.window = window;
      this.game = game;
      game.programs.changed += refresh;
   }

   public override string id => window.id;

   public override string title => window.title;

   protected override IEnumerable<Panel> inner_panels => [game.programs];

   public override Node view()
   {
      return new Column(
         new Label(window.title, TextStyle.Heading),
         new Label($"This panel belongs to the plugin {game.plugins.title_of(window.plugin)}. It opens in the " +
                   "Python editor, on the saved game."),
         new Row(new Button($"Open {window.title}", () => game.programs.open(window)) { primary = true }),
         game.programs.log());
   }
}

/// <summary>The tabs the game's plugins add to a page.</summary>
/// <param name="page">The page.</param>
/// <param name="hosts">What the plugins call the page.</param>
internal sealed class PluginTabs(StudioPage page, params IReadOnlyList<string> hosts)
{
   /// <summary>The names of the World page.</summary>
   public static readonly IReadOnlyList<string> WORLD = ["studio", "map-editor"];

   /// <summary>The name of the Assets page.</summary>
   public const string ASSETS = "scene-editor";

   /// <summary>The name of the Battle page.</summary>
   public const string BATTLE = "battle-editor";

   /// <summary>The name of the Project page.</summary>
   public const string PROJECT = "project-settings";

   private readonly Dictionary<PluginWindow, PluginWindowPanel> made = [];

   /// <summary>The tabs, once the plugins are read.</summary>
   public IReadOnlyList<PagePanel> panels
   {
      get
      {
         return OpenPlugins.of(page) is not OpenPlugins plugins ? []
            : plugins.added.windows.Where(window => window.hosts.Intersect(hosts).Any()).Select(panel_of).ToList();
      }
   }

   private PluginWindowPanel panel_of(PluginWindow window)
   {
      if (!made.TryGetValue(window, out PluginWindowPanel? panel))
      {
         made[window] = panel = new PluginWindowPanel(window, OpenPlugins.page_of(page)!);
      }

      return panel;
   }
}
