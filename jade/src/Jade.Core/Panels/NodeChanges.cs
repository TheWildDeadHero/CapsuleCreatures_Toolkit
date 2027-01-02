namespace Jade.Core.Panels;

/// <summary>Makes changed copies of nodes.</summary>
public static class NodeChanges
{
   /// <summary>A node with other nodes inside; the node itself where nothing changes.</summary>
   /// <param name="node">The node.</param>
   /// <param name="change">Gives what stands in place of each node directly inside. An <see cref="Embedded"/> panel is
   /// shown on its own, so it is left as it is.</param>
   public static Node with_children(this Node node, Func<Node, Node> change)
   {
      if (node is Embedded)
      {
         return node;
      }

      List<Node> before = node.children.ToList();
      List<Node> after = before.Select(change).ToList();

      if (before.Zip(after).All(pair => ReferenceEquals(pair.First, pair.Second)))
      {
         return node;
      }

      return node switch
      {
         Column column => column with { items = after },
         Row row => row with { items = after },
         Split split => split with { panes = after },
         Scroll scroll => scroll with { content = after[0] },
         Group group => group with { content = after[0] },
         Tabs tabs => tabs with { content = after[0] },
         _ => node,
      };
   }
}
