using Jade.Core.Bestiaries;
using Jade.Core.Pages.Plugins;
using Jade.Core.Panels;
using Jade.Core.Plugins;

namespace Jade.Core.Pages;

/// <summary>A tab a plugin adds to the bestiary: it is Python code and opens in the Python bestiary editor.</summary>
/// <param name="panel">The panel it is on.</param>
/// <param name="extra">What the plugin adds.</param>
/// <param name="programs">Starts the Python editor.</param>
internal sealed class BestiaryPluginTab(BestiaryPanel panel, PluginExtra extra, PluginPrograms programs)
   : BestiaryTab(panel, $"{extra.plugin}/{extra.title}", extra.title)
{
   private const string EDITOR = "bestiary editor";

   public override Node view(Bestiary bestiary)
   {
      return new Column(
         new Label($"This tab belongs to the plugin {extra.plugin}. It is in the Python {EDITOR}, which works on the " +
                   "saved game."),
         new Row(new Button($"Open the Python {EDITOR}",
                            () => programs.open_editor(EDITOR, PluginPrograms.BESTIARY_EDITOR,
                                                       PluginPrograms.BESTIARY))),
         programs.log());
   }
}
