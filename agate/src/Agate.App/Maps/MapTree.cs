using Agate.App.Controls;
using Agate.Painting;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Agate.App.Maps;

/// <summary>
/// The world's maps in their groups, with a filter. Maps and groups are dragged to another place; a right click offers
/// new maps and groups, renaming, removing and moving a map to another group. A world with a worlds tree lists its maps
/// by its worlds, regions and subregions instead: a map goes into another subregion there, or beside a map in one.
/// </summary>
internal sealed class MapTree : Window
{
   private readonly Label heading;
   private readonly TextBox filter;
   private readonly TreeList tree;
   private readonly Button new_map;
   private readonly Button new_group;
   private readonly Dictionary<nint, (MapNode map, nint parent)> nodes = [];
   private readonly HashSet<string> collapsed = [];
   private MapSession? session;

   /// <summary>The groups, maps and filter the tree was built for.</summary>
   private string? built_for;

   /// <summary>Creates the tree.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="tips">The tips of the map editor.</param>
   /// <param name="has_title">Whether what is around it has a title, so that it needs none itself.</param>
   public MapTree(Element parent, Tips tips, bool has_title) : base(parent)
   {
      heading = new Label(this, "Maps (type to filter)");
      heading.show(!has_title);
      filter = new TextBox(this) { hint = has_title ? "Type to filter" : "" };
      tree = new TreeList(this)
      {
         can_drag = true,
         can_hold = node => nodes.TryGetValue(node, out (MapNode map, nint parent) found) && !found.map.is_map,
         can_move = node => nodes.TryGetValue(node, out (MapNode map, nint parent) held) && held.map.level is null,
         find_drop = drop_place,
      };
      new_map = new Button(this, "New map...", () => add_map(chosen_group(), subregion_of(tree.selected)));
      new_group = new Button(this, "New group...", () => add_group(chosen_group()));
      tips.add(tree, "Maps in their groups or subregions. Drag a map onto one to move it there; right click for more.");
      tips.add(filter, "Shows only the maps with this in their name");
      tips.add(new_map, "A blank map, in the group or subregion chosen in the list");
      tips.add(new_group, "A map group, inside the group chosen in the list");

      filter.changed += fill;
      tree.chosen += choose;
      tree.opened += remember;
      tree.right_clicked += show_menu;
      tree.dropped += drop;
   }

   /// <summary>Shows a session's maps, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      fill();
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new(0, 0, w, h);

      if (heading.is_visible)
      {
         heading.place(Metrics.take_top(ref space, Metrics.LINE));
      }

      filter.place(Metrics.take_top(ref space));
      PixelRect buttons = Metrics.take_bottom(ref space);
      new_map.place(Metrics.take_left(ref buttons, (w - Metrics.SPACING) / 2));
      new_group.place(buttons);
      tree.place(space);
   }

   private static string key_of(IReadOnlyList<string> path) => string.Join('/', path);

   /// <summary>What a group or level is remembered by; a level's title can't be a group's path and kind.</summary>
   private static string key_of(MapNode node) => node.path is null ? $"/{node.title}" : key_of(node.path);

   private void fill()
   {
      IReadOnlyList<string> maps = session?.world.map_names ?? [];
      string wanted = $"{filter.text}|{JsonText.format_flat(session?.world.file.data.get(MapGroups.KEY))}|" +
                      $"{JsonText.format_flat(session?.world.file.data.get(WorldTree.KEY))}|" +
                      string.Join('|', maps);

      // The tree is built again only when it differs: every edit comes through here, also from its own events.
      if (wanted != built_for)
      {
         built_for = wanted;
         build();
      }

      nint shown = nodes.FirstOrDefault(n => n.Value.map.is_map && n.Value.map.name == session?.map_name).Key;

      // A chosen group stays chosen: New map... and New group... go by it.
      if (!nodes.TryGetValue(tree.selected, out (MapNode map, nint parent) chosen) || chosen.map.is_map)
      {
         tree.selected = shown;
      }
   }

   private void build()
   {
      tree.clear();
      nodes.Clear();

      if (session is null)
      {
         return;
      }

      foreach (MapNode node in WorldRegions.map_list(session.world.file.data, session.world.map_names)
                                           .Where(is_wanted))
      {
         add_node(node, TreeList.TOP);
      }
   }

   private bool is_wanted(MapNode node)
   {
      string wanted = filter.text.Trim();
      return node.is_map ? node.name.Contains(wanted, StringComparison.CurrentCultureIgnoreCase)
                         : wanted.Length == 0 || node.children.Any(is_wanted);
   }

   private void add_node(MapNode node, nint parent)
   {
      nint made = tree.add(parent, node.title);
      nodes[made] = (node, parent);

      foreach (MapNode child in node.children.Where(is_wanted))
      {
         add_node(child, made);
      }

      // While filtering, every group and level left is open.
      if (!node.is_map && (filter.text.Trim().Length > 0 || !collapsed.Contains(key_of(node))))
      {
         tree.open(made);
      }
   }

   private void remember(nint node, bool is_open)
   {
      if (filter.text.Trim().Length > 0 || !nodes.TryGetValue(node, out (MapNode map, nint parent) group) ||
          group.map.is_map)
      {
         return;
      }

      if (is_open)
      {
         collapsed.Remove(key_of(group.map));
      }
      else
      {
         collapsed.Add(key_of(group.map));
      }
   }

   private void choose(nint node)
   {
      if (nodes.TryGetValue(node, out (MapNode map, nint parent) chosen) && chosen.map.is_map &&
          chosen.map.name != session?.map_name)
      {
         session?.select_map(chosen.map.name);
      }
   }

   /// <summary>Moves a map or group to where it was dropped.</summary>
   private void drop(nint dragged, TreeDrop where)
   {
      if (session is null || !nodes.TryGetValue(dragged, out (MapNode map, nint parent) moved))
      {
         return;
      }

      MapNode? target = nodes.TryGetValue(where.node, out (MapNode map, nint parent) found) ? found.map : null;
      DropPlace place = where.side switch
      {
         DropSide.Before => DropPlace.Before,
         DropSide.After => DropPlace.After,
         _ => DropPlace.Into,
      };
      session.edit_groups(moved.map.is_group ? "Move group" : "Move map",
                          world => WorldRegions.drop(world, moved.map, target, place));
   }

   /// <summary>
   /// Where a map or group goes that is held over a place. With a worlds tree that is the subregion there, or beside
   /// the map there; the other levels hold no maps.
   /// </summary>
   private TreeDrop? drop_place(TreeDrop over)
   {
      if (session is null || !WorldRegions.has_tree(session.world.file.data))
      {
         return over;
      }

      MapNode? there = nodes.TryGetValue(over.node, out (MapNode map, nint parent) found) ? found.map : null;
      return there?.level == WorldRegions.SUBREGION ? over with { side = DropSide.Into }
             : there is { is_map: true } && subregion_of(over.node) is not null ? over
             : null;
   }

   private void move_to_subregion(string map, string subregion)
   {
      session?.edit_groups("Move map", world => WorldRegions.move_map(world, map, subregion));
   }

   /// <summary>The group a node is or is in (empty: the top level).</summary>
   private IReadOnlyList<string> group_of(nint node)
   {
      while (nodes.TryGetValue(node, out (MapNode map, nint parent) found))
      {
         if (found.map.path is not null)
         {
            return found.map.path;
         }

         node = found.parent;
      }

      return [];
   }

   /// <summary>The subregion a node is or is in, or null.</summary>
   private string? subregion_of(nint node)
   {
      while (nodes.TryGetValue(node, out (MapNode map, nint parent) found))
      {
         if (found.map.level == WorldRegions.SUBREGION)
         {
            return found.map.name;
         }

         node = found.parent;
      }

      return null;
   }

   private IReadOnlyList<string> chosen_group() => group_of(tree.selected);

   // -- menu ------------------------------------------------------------------------------------------------------

   private void show_menu(nint node)
   {
      if (session is null)
      {
         return;
      }

      MapNode? clicked = nodes.TryGetValue(node, out (MapNode map, nint parent) found) ? found.map : null;
      IReadOnlyList<string> group = group_of(node);
      string place = group.Count > 0 ? $" in {Menu.plain(group[^1])}" : "";
      Menu menu = new();
      string? subregion = subregion_of(node);
      string map_place = subregion is null ? place : $" in {Menu.plain(subregion)}";
      menu.add($"New map{map_place}...", () => add_map(group, subregion));
      menu.add($"New group{place}...", () => add_group(group));

      if (clicked is { is_group: true })
      {
         menu.add_separator();
         menu.add("Rename group...", () => rename_group(group));
         menu.add("Remove group (keeps its maps)",
                  () => session.edit_groups("Remove group", world => MapGroups.remove(world, group)));
      }
      else if (clicked is { is_map: true })
      {
         menu.add_separator();
         menu.add("Move to", WorldRegions.has_tree(session.world.file.data) ? subregion_menu(clicked.name, subregion)
                                                                            : move_menu(clicked.name, group));
      }

      menu.pop_up();
   }

   private Menu move_menu(string map, IReadOnlyList<string> current)
   {
      Menu targets = new();
      List<IReadOnlyList<string>> groups =
         [[], .. nodes.Values.Where(n => n.map.is_group).Select(n => n.map.path!).OrderBy(key_of)];

      foreach (IReadOnlyList<string> target in groups.Where(g => !g.SequenceEqual(current)))
      {
         targets.add(target.Count == 0 ? "No group" : Menu.plain(string.Join(" / ", target)),
                     () => session?.edit_groups("Move map", world => MapGroups.move_map(world, map, target)));
      }

      return targets;
   }

   private Menu subregion_menu(string map, string? current)
   {
      Menu targets = new();

      foreach (string target in nodes.Values.Where(n => n.map.level == WorldRegions.SUBREGION)
                                            .Select(n => n.map.name).Where(name => name != current))
      {
         targets.add(Menu.plain(target), () => move_to_subregion(map, target));
      }

      return targets;
   }

   private void add_map(IReadOnlyList<string> group, string? subregion)
   {
      if (session is null || Dialogs.ask_name("New map", "Name") is not string name)
      {
         return;
      }

      IReadOnlyList<string> offered = session.world.tileset_names;
      List<string>? tilesets = offered.Count == 0
         ? []
         : Dialogs.ask_names("New map", "Tilesets this map draws from:", offered, offered.Take(1).ToList());

      if (tilesets is not null)
      {
         // The new map is chosen in the list, also when a group was.
         tree.selected = 0;
         session.add_map(name, tilesets, group, subregion);
      }
   }

   private void add_group(IReadOnlyList<string> parent)
   {
      if (session is not null && Dialogs.ask_name("New group", "Group name") is string name)
      {
         session.edit_groups("New group", world => MapGroups.add(world, parent, name));
      }
   }

   private void rename_group(IReadOnlyList<string> path)
   {
      if (session is not null && Dialogs.ask_name("Rename group", "Group name", path[^1]) is string name &&
          name != path[^1])
      {
         session.edit_groups("Rename group", world => MapGroups.rename(world, path, name));
      }
   }
}
