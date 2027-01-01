using Jade.App.Views;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml.Controls;
using Panel = Jade.Core.Panels.Panel;

namespace Jade.App.Panels;

/// <summary>Shows a panel, and again after each of its changes while it is in a window.</summary>
internal sealed partial class PanelView : UserControl
{
   private readonly Panel panel;
   private Shown? shown;
   private bool is_waiting;

   /// <summary>Creates the view.</summary>
   public PanelView(Panel panel)
   {
      this.panel = panel;
      show();

      // Off screen it lets go of the panel, which may live longer, and catches up when it is back.
      Loaded += (_, _) =>
      {
         panel.changed -= show_soon;
         panel.changed += show_soon;
         show_soon();
      };
      Unloaded += (_, _) => panel.changed -= show_soon;
   }

   /// <summary>Several changes in a row, as one action makes them, are shown once.</summary>
   private void show_soon()
   {
      if (!is_waiting)
      {
         is_waiting = DispatcherQueue.TryEnqueue(DispatcherQueuePriority.High, show);
      }
   }

   private void show()
   {
      is_waiting = false;
      ViewTimes.show(panel, show);
   }

   private void show(Node view)
   {
      // The system's own view has a list's buttons with the list.
      view = View.is_native ? PageArranger.attach_actions(view) : view;

      if (shown is not null && shown.can_show(view))
      {
         shown.update(view);
         return;
      }

      shown = Shown.make(view);
      Content = shown.element;
   }
}
