using Jade.App.Maps;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;

namespace Jade.App.Panels;

/// <summary>A panel inside another one, shown and updated on its own.</summary>
internal sealed class ShownPanel(Core.Panels.Panel panel) : Shown
{
   private readonly PanelView view = new(panel);

   /// <inheritdoc/>
   public override FrameworkElement element => view;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && other is Embedded embedded && embedded.panel == panel;
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      // The panel says itself when it changed.
   }
}

/// <summary>The map editor.</summary>
internal sealed class ShownMapEditor : Shown
{
   private readonly MapView view = new();

   /// <inheritdoc/>
   public override FrameworkElement element => view;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      if (node is MapEditor editor && (before as MapEditor)?.session != editor.session)
      {
         view.open(editor.session);
      }
   }
}
