using Jade.App.Controls;
using Jade.App.Native;
using Jade.App.Views;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jade.App.Panels;

/// <summary>Keeps the controls of a list of nodes, reusing those whose type and key stay.</summary>
internal sealed class ShownChildren
{
   private List<Shown> shown = [];

   /// <summary>Shows a list of nodes.</summary>
   /// <param name="nodes">The nodes.</param>
   /// <returns>Their controls, and whether they are other ones than before.</returns>
   public (IReadOnlyList<Shown> controls, bool is_new) update(IEnumerable<Node> nodes)
   {
      List<Shown> unused = shown.ToList();
      List<Shown> next = [];

      foreach (Node node in nodes)
      {
         Shown? kept = unused.Find(control => control.can_show(node));

         if (kept is null)
         {
            next.Add(Shown.make(node));
         }
         else
         {
            unused.Remove(kept);
            kept.update(node);
            next.Add(kept);
         }
      }

      bool is_new = !next.SequenceEqual(shown);
      shown = next;
      return (next, is_new);
   }
}

/// <summary>A column or a row.</summary>
internal sealed class ShownStack : Shown
{
   private readonly Grid grid = new();
   private readonly WrapRow? wrapping;
   private readonly FrameworkElement outer;
   private readonly ShownChildren inside = new();
   private readonly bool is_row;

   /// <summary>Creates it.</summary>
   public ShownStack(Node node)
   {
      is_row = node is Row;
      grid.RowSpacing = Build.SPACING;
      grid.ColumnSpacing = Build.SPACING;
      wrapping = goes_on_in_lines(node) ? new WrapRow() : null;
      outer = wrapping is not null ? wrapping
         : is_row && !node.children.Any(child => child.weight > 0) ? sideways(grid) : grid;
   }

   /// <inheritdoc/>
   public override FrameworkElement element => outer;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      // A row that scrolls has no free space to share, so it can't become one that does.
      return base.can_show(other) && goes_on_in_lines(other) == wrapping is not null &&
             node.children.Any(child => child.weight > 0) == other.children.Any(child => child.weight > 0);
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      (IReadOnlyList<Shown> controls, bool is_new) = inside.update(node.children);
      List<Node> nodes = node.children.ToList();

      if (!is_new && before is not null && before.children.Select(c => c.weight).SequenceEqual(
                                              nodes.Select(c => c.weight)))
      {
         return;
      }

      if (wrapping is not null)
      {
         wrapping.fill(controls.Select(control => control.element), nodes.Select(child => child.weight).ToList());
         return;
      }

      grid.Children.Clear();
      grid.ColumnDefinitions.Clear();
      grid.RowDefinitions.Clear();

      for (int i = 0; i < controls.Count; i++)
      {
         GridLength size = nodes[i].weight > 0 ? Build.share(nodes[i].weight) : GridLength.Auto;
         FrameworkElement child = controls[i].element;

         if (is_row)
         {
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = size });
            Grid.SetColumn(child, i);
            Grid.SetRow(child, 0);
            child.VerticalAlignment = nodes[i].weight > 0 ? VerticalAlignment.Stretch : VerticalAlignment.Bottom;
         }
         else
         {
            grid.RowDefinitions.Add(new RowDefinition { Height = size });
            Grid.SetRow(child, i);
            Grid.SetColumn(child, 0);
         }

         grid.Children.Add(child);
      }
   }

   /// <summary>Whether what doesn't fit beside each other goes on in the next line. In the system's own view every row
   /// does that shares no space, so nothing has to be scrolled sideways.</summary>
   private static bool goes_on_in_lines(Node node)
   {
      return node is Row row && (row.wraps || (View.is_native && row.children.All(child => child.weight <= 0)));
   }

   private static ScrollViewer sideways(Grid row)
   {
      return new ScrollViewer
      {
         Content = row,
         HorizontalScrollMode = ScrollMode.Auto,
         HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
         VerticalScrollMode = ScrollMode.Disabled,
         VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
      };
   }
}

/// <summary>Panes with boundaries to drag.</summary>
internal sealed class ShownSplit : Shown
{
   private const double DEFAULT_SIZE = 260;

   private readonly Grid grid = new();
   private readonly ShownChildren inside = new();
   private readonly bool is_horizontal;

   /// <summary>Creates it.</summary>
   public ShownSplit(Split split)
   {
      is_horizontal = split.is_horizontal;
   }

   /// <inheritdoc/>
   public override FrameworkElement element => grid;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Split split = (Split)node;
      (IReadOnlyList<Shown> controls, bool is_new) = inside.update(split.panes);

      if (!is_new)
      {
         return;
      }

      grid.Children.Clear();
      grid.ColumnDefinitions.Clear();
      grid.RowDefinitions.Clear();
      int place = 0;

      for (int i = 0; i < controls.Count; i++)
      {
         Node pane = split.panes[i];
         double? size = is_horizontal ? pane.width : pane.height;
         GridLength length = pane.weight > 0 ? Build.share(pane.weight) : new GridLength(size ?? DEFAULT_SIZE);

         // The pane fills its place, whose size is what the user drags.
         controls[i].element.Width = double.NaN;
         controls[i].element.Height = double.NaN;
         bool is_fixed = pane.weight <= 0;
         bool next_is_fixed = i + 1 < controls.Count && split.panes[i + 1].weight <= 0;

         if (is_horizontal)
         {
            ColumnDefinition column = new() { Width = length };
            add(controls[i].element, column, null, place++);

            if (i + 1 < controls.Count)
            {
               // The boundary resizes the pane beside it that has a size of its own.
               ColumnDefinition resized = is_fixed || !next_is_fixed
                  ? column
                  : next_column = new ColumnDefinition
                  {
                     Width = new GridLength(split.panes[i + 1].width ?? DEFAULT_SIZE),
                  };
               add(new PaneSplitter(resized, resized == column), new ColumnDefinition { Width = GridLength.Auto }, null,
                   place++);
            }
         }
         else
         {
            RowDefinition row = new() { Height = length };
            add(controls[i].element, null, row, place++);

            if (i + 1 < controls.Count)
            {
               RowDefinition resized = is_fixed || !next_is_fixed
                  ? row
                  : next_row = new RowDefinition
                  {
                     Height = new GridLength(split.panes[i + 1].height ?? DEFAULT_SIZE),
                  };
               add(new PaneSplitter(resized, resized == row), null, new RowDefinition { Height = GridLength.Auto },
                   place++);
            }
         }
      }
   }

   /// <summary>The definition a boundary made for the pane after it, used when that pane is added.</summary>
   private ColumnDefinition? next_column;

   private RowDefinition? next_row;

   private void add(FrameworkElement child, ColumnDefinition? column, RowDefinition? row, int place)
   {
      bool is_pane = child is not PaneSplitter;

      if (column is not null)
      {
         grid.ColumnDefinitions.Add(is_pane && next_column is not null ? next_column : column);
         next_column = is_pane ? null : next_column;
         Grid.SetColumn(child, place);
         Grid.SetRow(child, 0);
      }
      else
      {
         grid.RowDefinitions.Add(is_pane && next_row is not null ? next_row : row!);
         next_row = is_pane ? null : next_row;
         Grid.SetRow(child, place);
         Grid.SetColumn(child, 0);
      }

      grid.Children.Add(child);
   }
}

/// <summary>A node that scrolls.</summary>
internal sealed class ShownScroll : Shown
{
   private readonly ScrollViewer viewer = new()
   {
      HorizontalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollMode = ScrollMode.Auto,
   };

   private readonly ShownChildren inside = new();

   /// <inheritdoc/>
   public override FrameworkElement element => viewer;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Node content = ((Scroll)node).content;
      (IReadOnlyList<Shown> controls, bool is_new) = inside.update(new Node[] { content });

      if (is_new)
      {
         viewer.Content = controls[0].element;

         // A form is as wide as its place; only a picture may be wider and scroll sideways.
         bool is_picture = content is Core.Panels.Canvas;
         viewer.HorizontalScrollMode = is_picture ? ScrollMode.Auto : ScrollMode.Disabled;
         viewer.HorizontalScrollBarVisibility =
            is_picture ? ScrollBarVisibility.Auto : ScrollBarVisibility.Disabled;
      }
   }
}

/// <summary>A titled box.</summary>
internal sealed class ShownGroup : Shown
{
   private readonly ShownChildren inside = new();
   private readonly TextBlock heading;
   private readonly Expander? expander;
   private readonly Grid? box;
   private readonly FrameworkElement outer;

   /// <summary>Creates it.</summary>
   public ShownGroup(Group group)
   {
      heading = Build.heading(group.title);

      if (group.folds)
      {
         expander = new Expander
         {
            Header = heading,
            IsExpanded = group.starts_open,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
         };
      }
      else
      {
         box = new Grid { RowSpacing = Build.SPACING };
         box.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
         box.RowDefinitions.Add(new RowDefinition { Height = Build.share() });
         box.Children.Add(heading);
      }

      // The system's own view shows what belongs together on a card.
      outer = expander ?? (View.is_native ? PaneCard.around(box!) : (FrameworkElement)box!);
   }

   /// <inheritdoc/>
   public override FrameworkElement element => outer;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && other is Group group && group.folds == (expander is not null);
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Group group = (Group)node;
      heading.Text = group.title;
      (IReadOnlyList<Shown> controls, bool is_new) = inside.update(new Node[] { group.content });

      if (!is_new)
      {
         return;
      }

      FrameworkElement content = controls[0].element;

      if (expander is not null)
      {
         expander.Content = content;
         return;
      }

      while (box!.Children.Count > 1)
      {
         box.Children.RemoveAt(1);
      }

      Grid.SetRow(content, 1);
      box.Children.Add(content);
   }
}

/// <summary>Tabs.</summary>
internal sealed class ShownTabs : Shown
{
   private readonly SelectorBar bar = new();
   private readonly Grid grid;
   private readonly ShownChildren inside = new();

   /// <summary>Creates it.</summary>
   public ShownTabs()
   {
      grid = Build.rows((bar, GridLength.Auto));
      grid.RowDefinitions.Add(new RowDefinition { Height = Build.share() });
      bar.SelectionChanged += (_, _) => user_did(() =>
      {
         Tabs tabs = (Tabs)node;
         int index = bar.Items.IndexOf(bar.SelectedItem);

         if (index >= 0 && tabs.tabs[index].id != tabs.selected)
         {
            tabs.select(tabs.tabs[index].id);
         }
      });
   }

   /// <inheritdoc/>
   public override FrameworkElement element => grid;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Tabs tabs = (Tabs)node;

      if (before is not Tabs old || !old.tabs.SequenceEqual(tabs.tabs))
      {
         bar.Items.Clear();

         foreach (Tab tab in tabs.tabs)
         {
            bar.Items.Add(new SelectorBarItem { Text = tab.title });
         }
      }

      int selected = tabs.tabs.ToList().FindIndex(tab => tab.id == tabs.selected);
      bar.SelectedItem = selected >= 0 ? bar.Items[selected] : null;
      (IReadOnlyList<Shown> controls, bool is_new) = inside.update(new Node[] { tabs.content });

      if (is_new)
      {
         while (grid.Children.Count > 1)
         {
            grid.Children.RemoveAt(1);
         }

         Grid.SetRow(controls[0].element, 1);
         grid.Children.Add(controls[0].element);
      }
   }
}
