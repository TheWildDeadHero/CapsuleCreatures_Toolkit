using Jade.Core.Pages;
using Jade.Core.Pages.Native;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jade.App.Native;

/// <summary>The navigation at the left: every page with its parts, and the settings.</summary>
internal sealed class NavigationList
{
   private const double WIDTH = 260;

   private readonly Studio studio;
   private readonly Dictionary<Place, NavigationViewItem> items = [];
   private readonly Dictionary<string, NavigationViewItem> page_items = [];

   /// <summary>The group each part is in, for those in one.</summary>
   private readonly Dictionary<NavigationViewItem, NavigationViewItem> groups = [];

   private string? built_for;
   private Place? shown;

   /// <summary>Creates it.</summary>
   /// <param name="studio">The Studio.</param>
   /// <param name="show_settings">Shows the settings.</param>
   /// <param name="go_to">Goes to a place.</param>
   public NavigationList(Studio studio, Action show_settings, Action<Place> go_to)
   {
      this.studio = studio;
      view.ItemInvoked += (_, e) =>
      {
         if (e.IsSettingsInvoked)
         {
            show_settings();
         }
         else if (e.InvokedItemContainer?.Tag is Place place)
         {
            go_to(place);
         }
      };
   }

   /// <summary>The control.</summary>
   public NavigationView view { get; } = new()
   {
      // The title bar has these two buttons.
      IsBackButtonVisible = NavigationViewBackButtonVisible.Collapsed, IsPaneToggleButtonVisible = false,
      IsSettingsVisible = true, OpenPaneLength = WIDTH, PaneDisplayMode = NavigationViewPaneDisplayMode.Auto,
   };

   /// <summary>Shows the pages as they are now.</summary>
   /// <param name="is_settings">Whether the settings are in front.</param>
   public void refresh(bool is_settings)
   {
      string wanted = studio.is_at_start ? "" : string.Join('\n', studio.pages.Select(
         page => $"{page.title}:{string.Join('|', page.parts.Select(part => $"{part.id},{part.title},{part.group}"))}"));

      if (wanted != built_for)
      {
         built_for = wanted;
         shown = null;
         build();
      }

      foreach (StudioPage page in studio.pages.Where(page => page_items.ContainsKey(page.id)))
      {
         mark(page_items[page.id], page.dirty);
      }

      select(is_settings);
   }

   private void select(bool is_settings)
   {
      if (is_settings)
      {
         view.SelectedItem = view.SettingsItem;
         shown = null;
         return;
      }

      if (studio.is_at_start)
      {
         view.SelectedItem = view.MenuItems.FirstOrDefault();
         return;
      }

      // What the user folds afterwards stays folded.
      if (shown != studio.place && items.TryGetValue(studio.place, out NavigationViewItem? item))
      {
         shown = studio.place;
         page_items[studio.place.page].IsExpanded = true;

         if (groups.TryGetValue(item, out NavigationViewItem? group))
         {
            group.IsExpanded = true;
         }

         view.SelectedItem = item;
      }
   }

   private void build()
   {
      view.MenuItems.Clear();
      items.Clear();
      page_items.Clear();
      groups.Clear();

      if (studio.is_at_start)
      {
         view.MenuItems.Add(new NavigationViewItem
         {
            Content = "Start", Icon = Icons.icon(Icons.START), Tag = studio.place,
         });
         return;
      }

      foreach (StudioPage page in studio.pages)
      {
         IReadOnlyList<PagePart> parts = page.parts;
         NavigationViewItem made = new()
         {
            Content = page.title, Icon = Icons.icon(Icons.of_page(page.id)), Tag = new Place(page.id),
            SelectsOnInvoked = parts.Count == 0,
         };
         page_items[page.id] = made;
         items[new Place(page.id)] = made;

         foreach (IGrouping<string?, PagePart> group in parts.GroupBy(part => part.group))
         {
            add_group(page, made, group.Key, group);
         }

         view.MenuItems.Add(made);
      }
   }

   private void add_group(StudioPage page, NavigationViewItem above, string? title, IEnumerable<PagePart> parts)
   {
      NavigationViewItem? group = title is null ? null : new NavigationViewItem
      {
         Content = title, SelectsOnInvoked = false,
      };

      if (group is not null)
      {
         above.MenuItems.Add(group);
      }

      foreach (PagePart part in parts)
      {
         Place place = new(page.id, part.id);
         NavigationViewItem made = new() { Content = part.title, Tag = place };

         if (part.tip is not null)
         {
            ToolTipService.SetToolTip(made, part.tip);
         }

         if (group is not null)
         {
            groups[made] = group;
         }

         items[place] = made;
         (group ?? above).MenuItems.Add(made);
      }
   }

   /// <summary>Marks a page that has changes which are not saved with a dot.</summary>
   private static void mark(NavigationViewItem item, bool is_dirty)
   {
      if (is_dirty != item.InfoBadge is not null)
      {
         item.InfoBadge = is_dirty ? new InfoBadge() : null;
         ToolTipService.SetToolTip(item, is_dirty ? "Has unsaved changes" : null);
      }
   }
}
