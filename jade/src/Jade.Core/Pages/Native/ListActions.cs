using Jade.Core.Panels;

namespace Jade.Core.Pages.Native;

/// <summary>Turns the buttons below and beside a list into the list's actions.</summary>
internal static class ListActions
{
   /// <summary>Gives every list in a node the buttons that belong to it, and lets go of rows that are empty then.
   /// </summary>
   public static Node attach(Node node)
   {
      return node.with_children(attach) switch
      {
         Row row => attach_beside(row),
         Column column => attach_below(column),
         Node other => other,
      };
   }

   private static bool is_button(Node node) => node is Button;

   private static bool is_list(Node node) => node is EntryList or Table;

   private static bool is_group(Node node) => node is Row or Column or Split or Scroll or Group or Tabs or Embedded;

   private static bool is_empty(Node node) => node is Row or Column && !node.children.Any();

   /// <summary>A list whose buttons stand in a column beside it.</summary>
   private static Node attach_beside(Row row)
   {
      List<Node> items = row.children.ToList();

      if (items.Count(is_list) != 1)
      {
         return row;
      }

      List<ListAction> actions = [];

      for (int i = 0; i < items.Count; i++)
      {
         if (items[i] is Column beside && beside.children.Any() && beside.children.All(is_button))
         {
            items[i] = beside with { items = take(beside.children, actions, false) };
         }
      }

      return actions.Count == 0 ? row
         : row with
         {
            items = items.Where(item => !is_empty(item))
                         .Select(item => is_list(item) ? add_to(item, actions) : item).ToList(),
         };
   }

   /// <summary>The buttons below each list, as far as nothing but remarks is between them.</summary>
   private static Node attach_below(Column column)
   {
      List<Node> items = column.children.ToList();
      int? list = null;
      bool is_changed = false;

      for (int i = 0; i < items.Count; i++)
      {
         Node item = items[i];

         if (find_list(item) is not null)
         {
            list = i;
            continue;
         }

         List<Node> parts = item is Row ? flat(item).ToList() : [item];
         bool has_buttons = parts.Any(is_button);
         bool is_named = parts[..Math.Min(1, parts.Count)].Any(part => part is Label);

         // A text in front of buttons tells what else they are for.
         if (list is int above && has_buttons && !is_named && item is Row or Button)
         {
            List<ListAction> actions = [];
            bool is_mixed = !parts.All(is_button);
            List<Node> left = take(parts, actions, is_mixed);

            if (list is int at && actions.Count > 0)
            {
               is_changed = true;
               items[at] = add_to(items[at], actions);
               items[i] = item is Row row ? row with { items = left }
                  : left.Count > 0 ? item : new Row();
            }

            // The fields beside buttons make something of their own; what follows belongs to it.
            list = is_mixed ? null : list;
         }
         else if (item is not (Label or Button))
         {
            list = null;
         }
      }

      return is_changed ? column with { items = items.Where(item => !is_empty(item)).ToList() } : column;
   }

   /// <summary>A row's parts, with those of rows of buttons inside it.</summary>
   private static IEnumerable<Node> flat(Node row)
   {
      return row.children.SelectMany(part => part is Row inner && inner.children.All(is_button)
                                        ? inner.children
                                        : [part]);
   }

   /// <summary>Takes the buttons that change a list's entries.</summary>
   /// <param name="parts">Where from.</param>
   /// <param name="actions">Gets them.</param>
   /// <param name="has_fields">Whether fields stand beside them: what is added is then made of the fields' values, so
   /// Add stays there.</param>
   /// <returns>What is left.</returns>
   private static List<Node> take(IEnumerable<Node> parts, List<ListAction> actions, bool has_fields)
   {
      List<Node> left = [];

      foreach (Node part in parts)
      {
         ActionRole role = part is Button button ? ActionRoles.of_list(button.label) : ActionRole.None;

         if (role == ActionRole.None || (has_fields && role is ActionRole.Add or ActionRole.Duplicate))
         {
            left.Add(part);
         }
         else
         {
            actions.Add(new ListAction(role, (Button)part));
         }
      }

      return left;
   }

   /// <summary>The list that buttons below a node are for: itself, or the only list inside.</summary>
   private static Node? find_list(Node node)
   {
      return node switch
      {
         EntryList or Table => node,
         Split split => find_list(split.panes[0]),
         Column or Row when node.children.Count(child => is_list(child) || is_group(child)) == 1 =>
            node.children.FirstOrDefault(is_list),
         _ => null,
      };
   }

   /// <summary>Adds actions to the list that <see cref="find_list"/> finds.</summary>
   private static Node add_to(Node node, IReadOnlyList<ListAction> actions)
   {
      return node switch
      {
         EntryList list => list with { actions = [.. list.actions, .. actions] },
         Table table => table with { actions = [.. table.actions, .. actions] },
         Split split => split with { panes = [add_to(split.panes[0], actions), .. split.panes.Skip(1)] },
         Column or Row => node.with_children(child => is_list(child) ? add_to(child, actions) : child),
         _ => node,
      };
   }
}
