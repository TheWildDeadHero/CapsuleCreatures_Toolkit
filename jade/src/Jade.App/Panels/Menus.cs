using Jade.App.Native;
using Jade.Core.Panels;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Jade.App.Panels;

/// <summary>Opens the menus of lists and tables.</summary>
internal static class Menus
{
   /// <summary>Opens the menu of an entry: the list's actions, and what the panel offers for it.</summary>
   /// <param name="owner">The list.</param>
   /// <param name="point">Where, or null beside the list.</param>
   /// <param name="waits">Whether another entry may just have been picked: then the list catches up first.</param>
   /// <param name="own">Gives the panel's own entries.</param>
   /// <param name="actions">The list's actions, or null.</param>
   public static void show(FrameworkElement owner, Point? point, bool waits, Func<IReadOnlyList<MenuEntry>> own,
                           ActionBar? actions)
   {
      void open()
      {
         IReadOnlyList<MenuEntry> first = actions?.entries() ?? [];
         IReadOnlyList<MenuEntry> second = own();

         // What the panel's menu has too is offered once.
         List<MenuEntry> all =
         [
            .. second,
            .. first.Count > 0 && second.Count > 0 ? new[] { new MenuEntry() } : [],
            .. first.Where(entry => second.All(other => other.label != entry.label)),
         ];

         if (all.Count == 0)
         {
            return;
         }

         MenuFlyout menu = Looks.menu(all);

         if (point is Point place)
         {
            menu.ShowAt(owner, place);
         }
         else
         {
            menu.ShowAt(owner);
         }
      }

      // Panels are shown again with a higher priority than this.
      if (!waits || !owner.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Normal, open))
      {
         open();
      }
   }
}
