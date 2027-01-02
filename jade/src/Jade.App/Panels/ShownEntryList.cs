using Jade.App.Controls;
using Jade.App.Native;
using Jade.App.Views;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.ApplicationModel.DataTransfer;

namespace Jade.App.Panels;

/// <summary>A list or a tree of entries.</summary>
internal sealed class ShownEntryList : Shown
{
   private readonly TreeView tree = new()
   {
      SelectionMode = TreeViewSelectionMode.Single, CanReorderItems = false, AllowDrop = true,
   };

   private readonly Dictionary<string, TreeViewNode> nodes = [];

   /// <summary>The branches the user closed (or opened, when the tree starts closed).</summary>
   private readonly HashSet<string> turned = [];

   private readonly ActionBar? actions;
   private readonly FrameworkElement outer;
   private string? dragged;

   /// <summary>Creates it.</summary>
   public ShownEntryList()
   {
      actions = View.is_native ? new ActionBar(tree) : null;
      outer = actions is null ? tree : Build.rows((actions, GridLength.Auto), (tree, Build.share()));
      tree.ItemInvoked += (_, e) => user_did(() =>
      {
         if (e.InvokedItem is TreeViewNode { Content: EntryRow row } && row.entry.selectable)
         {
            list.select(row.entry.id);
         }
      });
      tree.DoubleTapped += (_, e) => activate(row_of(e.OriginalSource));
      tree.KeyDown += (_, e) =>
      {
         if (e.Key == Windows.System.VirtualKey.Enter)
         {
            activate(tree.SelectedNode?.Content as EntryRow);
         }
      };
      tree.Expanding += (_, e) => turn(e.Node, true);
      tree.Collapsed += (_, e) => turn(e.Node, false);
      tree.ContextRequested += open_menu;
      tree.DragItemsStarting += (_, e) => dragged = (e.Items.FirstOrDefault() as TreeViewNode)?.Content is EntryRow row
         ? row.entry.id
         : null;
      tree.DragOver += (_, e) =>
      {
         if (dragged is null)
         {
            Drops.accept(e, list.receive is not null);
            return;
         }

         e.AcceptedOperation = DataPackageOperation.Move;
         e.Handled = true;
      };
      tree.Drop += drop;
   }

   /// <inheritdoc/>
   public override FrameworkElement element => outer;

   private EntryList list => (EntryList)node;

   /// <inheritdoc/>
   protected override double extra_height => actions is not null && list.actions.Count > 0 ? ActionBar.HEIGHT : 0;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      actions?.show(list.actions, list.enabled);
      tree.IsEnabled = list.enabled;
      tree.CanDragItems = list.move is not null || list.drop_into is not null;
      bool is_same = before is EntryList old && same_shape(old.entries, list.entries);

      if (is_same)
      {
         refresh(list.entries);
      }
      else
      {
         tree.RootNodes.Clear();
         nodes.Clear();
         fill(tree.RootNodes, list.entries);
      }

      tree.SelectedNode = list.selected is not null ? nodes.GetValueOrDefault(list.selected) : null;
   }

   private static bool same_shape(IReadOnlyList<ListEntry> a, IReadOnlyList<ListEntry> b)
   {
      return a.Count == b.Count && a.Zip(b).All(pair => pair.First.id == pair.Second.id &&
                                                        same_shape(pair.First.entries, pair.Second.entries));
   }

   private void fill(IList<TreeViewNode> target, IReadOnlyList<ListEntry> entries)
   {
      foreach (ListEntry entry in entries)
      {
         TreeViewNode made = new()
         {
            Content = new EntryRow(entry, (id, ticked) => list.tick?.Invoke(id, ticked)),
            IsExpanded = list.starts_expanded != turned.Contains(entry.id),
         };
         nodes[entry.id] = made;
         fill(made.Children, entry.entries);
         target.Add(made);
      }
   }

   private void refresh(IReadOnlyList<ListEntry> entries)
   {
      foreach (ListEntry entry in entries)
      {
         ((EntryRow)nodes[entry.id].Content).show(entry);
         refresh(entry.entries);
      }
   }

   private void turn(TreeViewNode turned_node, bool is_open)
   {
      if (filling || turned_node.Content is not EntryRow row)
      {
         return;
      }

      if (is_open == list.starts_expanded)
      {
         turned.Remove(row.entry.id);
      }
      else
      {
         turned.Add(row.entry.id);
      }
   }

   private void activate(EntryRow? row)
   {
      if (row is not null && row.entry.selectable)
      {
         list.activate?.Invoke(row.entry.id);
      }
   }

   private void open_menu(UIElement sender, ContextRequestedEventArgs e)
   {
      EntryRow? row = row_of(e.OriginalSource);
      bool has_actions = list.actions.Count > 0;

      if (!has_actions && list.menu is null)
      {
         return;
      }

      // The list's actions work on the picked entry, so the one under the pointer is picked first.
      if (has_actions && row is { entry.selectable: true } && row.entry.id != list.selected)
      {
         list.select(row.entry.id);
      }

      bool has_point = e.TryGetPosition(tree, out Windows.Foundation.Point point);
      string? id = row?.entry.id;
      e.Handled = true;
      Menus.show(tree, has_point ? point : null, has_actions, () => list.menu?.Invoke(id) ?? [], actions);
   }

   private async void drop(object sender, DragEventArgs e)
   {
      if (dragged is null && await Drops.text_of(e) is string carried)
      {
         list.receive?.Invoke(carried);
         return;
      }

      const double EDGE = 0.3;
      EntryRow? row = row_of(e.OriginalSource);
      e.Handled = true;

      if (dragged is not string id || row?.entry.id == id)
      {
         return;
      }

      dragged = null;

      // The upper part of an entry means "before it"; the rest, where the list allows it, "into it".
      bool is_before = row is not null && e.GetPosition(row).Y < row.ActualHeight * EDGE;

      if (list.drop_into is not null && (!is_before || list.move is null))
      {
         list.drop_into(id, row?.entry.id);
      }
      else
      {
         list.move?.Invoke(id, row?.entry.id);
      }
   }

   private static EntryRow? row_of(object? source)
   {
      for (DependencyObject? at = source as DependencyObject; at is not null;
           at = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetParent(at))
      {
         switch (at)
         {
            case EntryRow row:
               return row;

            case TreeViewItem item:
               return item.Content as EntryRow ?? (item.Content as TreeViewNode)?.Content as EntryRow;
         }
      }

      return null;
   }
}

/// <summary>What an entry shows.</summary>
internal sealed partial class EntryRow : UserControl
{
   private readonly Action<string, bool> tick;

   /// <summary>Creates it.</summary>
   public EntryRow(ListEntry entry, Action<string, bool> tick)
   {
      this.tick = tick;
      this.entry = entry;
      fill();
   }

   /// <summary>The entry shown.</summary>
   public ListEntry entry { get; private set; }

   /// <summary>Shows a newer entry with the same id.</summary>
   public void show(ListEntry newer)
   {
      bool is_same = entry with { entries = newer.entries } == newer;
      entry = newer;

      if (!is_same)
      {
         fill();
      }
   }

   private void fill()
   {
      StackPanel row = Build.row();

      if (entry.ticked is bool ticked)
      {
         // Without a label the box would still keep room for one.
         CheckBox box = new() { IsChecked = ticked, MinWidth = 0 };
         box.Click += (_, _) => tick(entry.id, box.IsChecked == true);
         row.Children.Add(box);
      }

      if (entry.picture is not null)
      {
         row.Children.Add(Pictures.image(entry.picture));
      }

      TextBlock text = new() { Text = entry.text, VerticalAlignment = VerticalAlignment.Center };
      Looks.apply(text, entry.style);
      row.Children.Add(text);

      if (entry.detail is not null)
      {
         TextBlock detail = new() { Text = entry.detail, VerticalAlignment = VerticalAlignment.Center };
         Looks.apply(detail, TextStyle.Muted);
         row.Children.Add(detail);
      }

      ToolTipService.SetToolTip(this, entry.tip);
      Content = row;
   }
}
