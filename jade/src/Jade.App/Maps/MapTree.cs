using Jade.App.Controls;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace Jade.App.Maps;

/// <summary>
/// The world's maps in their groups, with a filter. A right click offers new maps and groups, renaming, removing and
/// moving a map to another group.
/// </summary>
internal sealed partial class MapTree : UserControl
{
   private readonly TextBox filter = new() { PlaceholderText = "Filter maps" };
   private readonly TreeView tree = new() { SelectionMode = TreeViewSelectionMode.Single, CanDragItems = false };
   private readonly Dictionary<TreeViewNode, MapNode> nodes = [];
   private readonly HashSet<string> collapsed = [];
   private readonly Dialogs dialogs;
   private MapSession? session;
   private bool filling;

   /// <summary>The groups, maps and filter the tree was built for.</summary>
   private string? built_for;

   /// <summary>Creates the tree.</summary>
   public MapTree()
   {
      dialogs = new Dialogs(this);
      Button new_map = Build.button("New map...", "A blank map, in the group chosen in the list",
                                    () => _ = add_map(chosen_group()));
      Button new_group = Build.button("New group...", "A map group, inside the group chosen in the list",
                                      () => _ = add_group(chosen_group()));
      Content = Build.rows((Build.heading("Maps"), GridLength.Auto), (filter, GridLength.Auto),
                           (tree, Build.share()), (Build.row(new_map, new_group), GridLength.Auto));

      filter.TextChanged += (_, _) => fill();
      tree.SelectionChanged += (_, _) => choose();
      tree.Collapsed += (_, e) => remember(e.Node, true);
      tree.Expanding += (_, e) => remember(e.Node, false);
      tree.RightTapped += show_menu;
   }

   /// <summary>Shows a session's maps, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      fill();
   }

   private static string key_of(IReadOnlyList<string> path) => string.Join('/', path);

   private void fill()
   {
      IReadOnlyList<string> maps = session?.world.map_names ?? [];
      string wanted = $"{filter.Text}|{JsonText.format_flat(session?.world.file.data.get("map_groups"))}|" +
                      string.Join('|', maps);
      filling = true;

      // The tree is built again only when it differs: every edit comes through here, also from its own events.
      if (wanted != built_for)
      {
         built_for = wanted;
         build();
      }

      tree.SelectedNode = nodes.FirstOrDefault(n => !n.Value.is_group && n.Value.name == session?.map_name).Key;
      filling = false;
   }

   private void build()
   {
      tree.RootNodes.Clear();
      nodes.Clear();

      if (session is not null)
      {
         foreach (MapNode node in MapGroups.tree(session.world.file.data, session.world.map_names))
         {
            if (make_node(node) is TreeViewNode made)
            {
               tree.RootNodes.Add(made);
            }
         }
      }
   }

   /// <summary>A node with its content, or null when the filter hides it.</summary>
   private TreeViewNode? make_node(MapNode node)
   {
      string wanted = filter.Text.Trim();
      TreeViewNode made = new() { Content = node.name };

      if (!node.is_group)
      {
         if (!node.name.Contains(wanted, StringComparison.CurrentCultureIgnoreCase))
         {
            return null;
         }
      }
      else
      {
         foreach (TreeViewNode child in node.children.Select(make_node).OfType<TreeViewNode>())
         {
            made.Children.Add(child);
         }

         if (wanted.Length > 0 && made.Children.Count == 0)
         {
            return null;
         }

         // While filtering, every group left is open.
         made.IsExpanded = wanted.Length > 0 || !collapsed.Contains(key_of(node.path!));
      }

      nodes[made] = node;
      return made;
   }

   private void remember(TreeViewNode node, bool is_collapsed)
   {
      if (filling || filter.Text.Trim().Length > 0 || !nodes.TryGetValue(node, out MapNode? group) || !group.is_group)
      {
         return;
      }

      if (is_collapsed)
      {
         collapsed.Add(key_of(group.path!));
      }
      else
      {
         collapsed.Remove(key_of(group.path!));
      }
   }

   private void choose()
   {
      if (!filling && tree.SelectedNode is TreeViewNode node && nodes.TryGetValue(node, out MapNode? chosen) &&
          !chosen.is_group && chosen.name != session?.map_name)
      {
         session?.select_map(chosen.name);
      }
   }

   /// <summary>The group a node is or is in (empty: the top level).</summary>
   private IReadOnlyList<string> group_of(TreeViewNode? node)
   {
      while (node is not null)
      {
         if (nodes.TryGetValue(node, out MapNode? found) && found.path is not null)
         {
            return found.path;
         }

         node = node.Parent;
      }

      return [];
   }

   private IReadOnlyList<string> chosen_group() => group_of(tree.SelectedNode);

   // -- menu ------------------------------------------------------------------------------------------------------

   private void show_menu(object sender, RightTappedRoutedEventArgs e)
   {
      if (session is null)
      {
         return;
      }

      TreeViewItem? item = item_at(e.OriginalSource as DependencyObject);
      TreeViewNode? node = item is null ? null : tree.NodeFromContainer(item);
      MapNode? clicked = node is null ? null : nodes.GetValueOrDefault(node);
      IReadOnlyList<string> group = group_of(node);
      string place = group.Count > 0 ? $" in {group[^1]}" : "";
      MenuFlyout menu = new();
      add_item(menu.Items, $"New map{place}...", () => _ = add_map(group));
      add_item(menu.Items, $"New group{place}...", () => _ = add_group(group));

      if (clicked is { is_group: true })
      {
         menu.Items.Add(new MenuFlyoutSeparator());
         add_item(menu.Items, "Rename group...", () => _ = rename_group(group));
         add_item(menu.Items, "Remove group (keeps its maps)",
                  () => session.edit_groups("Remove group", world => MapGroups.remove(world, group)));
      }
      else if (clicked is not null)
      {
         menu.Items.Add(new MenuFlyoutSeparator());
         menu.Items.Add(move_menu(clicked.name, group));
      }

      menu.ShowAt(tree, e.GetPosition(tree));
   }

   private MenuFlyoutSubItem move_menu(string map, IReadOnlyList<string> current)
   {
      MenuFlyoutSubItem targets = new() { Text = "Move to" };
      List<IReadOnlyList<string>> groups =
         [[], .. nodes.Values.Where(n => n.is_group).Select(n => n.path!).OrderBy(key_of)];

      foreach (IReadOnlyList<string> target in groups.Where(g => !g.SequenceEqual(current)))
      {
         add_item(targets.Items, target.Count == 0 ? "No group" : string.Join(" / ", target),
                  () => session?.edit_groups("Move map", world => MapGroups.move_map(world, map, target)));
      }

      return targets;
   }

   private static void add_item(IList<MenuFlyoutItemBase> items, string label, Action click)
   {
      MenuFlyoutItem item = new() { Text = label };
      item.Click += (_, _) => click();
      items.Add(item);
   }

   private static TreeViewItem? item_at(DependencyObject? element)
   {
      while (element is not null and not TreeViewItem)
      {
         element = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetParent(element);
      }

      return element as TreeViewItem;
   }

   private async Task add_map(IReadOnlyList<string> group)
   {
      if (session is null || await dialogs.ask_name("New map", "Name") is not string name)
      {
         return;
      }

      IReadOnlyList<string> offered = session.world.tileset_names;
      List<string>? tilesets = offered.Count == 0
         ? []
         : await dialogs.ask_names("New map", "Tilesets this map draws from:", offered, offered.Take(1).ToList());

      if (tilesets is not null)
      {
         session.add_map(name, tilesets, group);
      }
   }

   private async Task add_group(IReadOnlyList<string> parent)
   {
      if (session is not null && await dialogs.ask_name("New group", "Group name") is string name)
      {
         session.edit_groups("New group", world => MapGroups.add(world, parent, name));
      }
   }

   private async Task rename_group(IReadOnlyList<string> path)
   {
      if (session is not null && await dialogs.ask_name("Rename group", "Group name", path[^1]) is string name &&
          name != path[^1])
      {
         session.edit_groups("Rename group", world => MapGroups.rename(world, path, name));
      }
   }
}
