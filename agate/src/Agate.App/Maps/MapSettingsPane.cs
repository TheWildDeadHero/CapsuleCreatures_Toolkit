using Agate.App.Controls;
using Agate.Painting;
using Jade.Core.Editing;

namespace Agate.App.Maps;

/// <summary>A tab with the map's layers and what is painted on the current one, and a tab with the border and the map's
/// settings.</summary>
internal sealed class MapSettingsPane : Window
{
   private readonly TabbedWindows tabs;
   private readonly LayerPane layers;
   private readonly BorderPane border;

   /// <summary>Creates the pane.</summary>
   public MapSettingsPane(Element parent, Tips tips) : base(parent)
   {
      // The pages come first: a window made earlier lies in front of the tabs.
      layers = new LayerPane(this, tips);
      border = new BorderPane(this, tips);
      tabs = new TabbedWindows(this, ("Layers", layers), ("Border and map", border));
   }

   /// <summary>Shows a session, or nothing.</summary>
   public void show(MapSession? session)
   {
      layers.show(session);
      border.show(session);
   }

   /// <summary>Shows what is painted next.</summary>
   public void show_pick() => layers.show_field();

   /// <inheritdoc/>
   protected override void arrange(int w, int h) => tabs.place(new PixelRect(0, 0, w, h));
}
