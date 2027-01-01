using Jade.App.Controls;
using Jade.App.Native;
using Jade.App.Views;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;

namespace Jade.App.Panels;

/// <summary>A table: a heading row over a list of rows with the same column widths.</summary>
internal sealed class ShownTable : Shown
{
   private const double NARROWEST = 48;
   private const double WIDEST = 360;
   private const double CHARACTER_WIDTH = 7.5;
   private const double CELL_PADDING = 24;

   private readonly Grid heading = new() { ColumnSpacing = Build.SPACING, Padding = new Thickness(Build.MARGIN, 0, 0, 0) };
   private readonly ListView rows = new() { SelectionMode = ListViewSelectionMode.Single };
   private readonly Grid grid;
   private readonly ActionBar? actions;
   private double[] widths = [];

   /// <summary>Creates it.</summary>
   public ShownTable()
   {
      actions = View.is_native ? new ActionBar(rows) : null;
      grid = actions is null ? Build.rows((heading, GridLength.Auto), (rows, Build.share()))
         : Build.rows((actions, GridLength.Auto), (heading, GridLength.Auto), (rows, Build.share()));
      ScrollViewer.SetHorizontalScrollMode(rows, ScrollMode.Auto);
      ScrollViewer.SetHorizontalScrollBarVisibility(rows, ScrollBarVisibility.Auto);
      rows.ContextRequested += open_menu;
      rows.SelectionChanged += (_, _) => user_did(() =>
      {
         if (rows.SelectedIndex >= 0 && rows.SelectedIndex != table.selected_row)
         {
            table.select?.Invoke(rows.SelectedIndex, 0);
         }
      });
   }

   /// <inheritdoc/>
   public override FrameworkElement element => grid;

   private Table table => (Table)node;

   /// <summary>Tells the panel which cell was clicked.</summary>
   public void pick(int row, int column) => user_did(() => table.select?.Invoke(row, column));

   /// <summary>Tells the panel which cell was double clicked.</summary>
   public void activate(int row, int column) => table.activate?.Invoke(row, column);

   /// <summary>Gives the panel a cell's new text.</summary>
   public void commit(int row, int column, string text) => table.commit?.Invoke(row, column, text);

   /// <summary>Whether the table takes changes.</summary>
   public bool is_editable => table.commit is not null && table.enabled;

   /// <inheritdoc/>
   protected override double extra_height => actions is not null && table.actions.Count > 0 ? ActionBar.HEIGHT : 0;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Table? old = before as Table;
      actions?.show(table.actions, table.enabled);
      double[] wanted = table.columns.Select((column, i) => column.width ?? width_for(column.title, i)).ToArray();

      if (old is null || !old.columns.Select(c => (c.title, c.kind)).SequenceEqual(
                             table.columns.Select(c => (c.title, c.kind))) || !wanted.SequenceEqual(widths))
      {
         widths = wanted;
         fill_heading();
         rows.Items.Clear();
      }

      while (rows.Items.Count > table.rows.Count)
      {
         rows.Items.RemoveAt(rows.Items.Count - 1);
      }

      for (int i = 0; i < table.rows.Count; i++)
      {
         if (i < rows.Items.Count)
         {
            ((TableRow)rows.Items[i]).show(table.columns, table.rows[i]);
         }
         else
         {
            rows.Items.Add(new TableRow(this, i, widths, table.columns, table.rows[i]));
         }
      }

      rows.SelectedIndex = table.selected_row < table.rows.Count ? table.selected_row : -1;
   }

   private double width_for(string title, int column)
   {
      // The first rows are enough for a good guess, and a long table opens at once.
      const int LOOKED_AT = 200;
      int longest = table.rows.Take(LOOKED_AT).Select(row => row[column].text.Length).Append(title.Length).Max();
      return Math.Clamp(longest * CHARACTER_WIDTH + CELL_PADDING, NARROWEST, WIDEST);
   }

   private void fill_heading()
   {
      heading.Children.Clear();
      heading.ColumnDefinitions.Clear();

      for (int i = 0; i < table.columns.Count; i++)
      {
         TextBlock title = Build.heading(table.columns[i].title);
         ToolTipService.SetToolTip(title, table.columns[i].tip);
         heading.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(widths[i]) });
         Grid.SetColumn(title, i);
         heading.Children.Add(title);
      }
   }

   private void open_menu(UIElement sender, ContextRequestedEventArgs e)
   {
      TableRow? row = null;

      for (DependencyObject? at = e.OriginalSource as DependencyObject; at is not null && row is null;
           at = VisualTreeHelper.GetParent(at))
      {
         row = at as TableRow ?? (at as ListViewItem)?.Content as TableRow;
      }

      bool has_actions = table.actions.Count > 0;

      if (!has_actions && table.menu is null)
      {
         return;
      }

      // The table's actions work on the picked row, so the one under the pointer is picked first.
      if (has_actions && row is not null && row.index != table.selected_row)
      {
         table.select?.Invoke(row.index, 0);
      }

      bool has_point = e.TryGetPosition(rows, out Windows.Foundation.Point point);
      int index = row?.index ?? -1;
      e.Handled = true;
      Menus.show(rows, has_point ? point : null, has_actions, () => table.menu?.Invoke(index) ?? [], actions);
   }
}

/// <summary>A row of a table. Its cells are made when it first comes into view.</summary>
internal sealed partial class TableRow : Grid
{
   private const double ROW_HEIGHT = 32;

   private readonly ShownTable owner;
   private readonly double[] widths;
   private IReadOnlyList<TableColumn> columns;
   private IReadOnlyList<TableCell> cells;
   private bool is_built;

   /// <summary>Creates it.</summary>
   public TableRow(ShownTable owner, int index, double[] widths, IReadOnlyList<TableColumn> columns,
                   IReadOnlyList<TableCell> cells)
   {
      (this.owner, this.index, this.widths, this.columns, this.cells) = (owner, index, widths, columns, cells);
      MinHeight = ROW_HEIGHT;
      ColumnSpacing = Build.SPACING;
      Loading += (_, _) => build();
   }

   /// <summary>Its position.</summary>
   public int index { get; }

   /// <summary>Shows newer cells.</summary>
   public void show(IReadOnlyList<TableColumn> newer_columns, IReadOnlyList<TableCell> newer)
   {
      columns = newer_columns;
      IReadOnlyList<TableCell> older = cells;
      cells = newer;

      for (int i = 0; is_built && i < cells.Count; i++)
      {
         if (older[i] != newer[i])
         {
            fill(i);
         }
      }
   }

   private void build()
   {
      if (is_built)
      {
         return;
      }

      is_built = true;

      for (int i = 0; i < cells.Count; i++)
      {
         ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(widths[i]) });
         Border place = new() { MinHeight = ROW_HEIGHT };
         SetColumn(place, i);
         int column = i;
         place.Tapped += (_, _) => tap(column);
         place.DoubleTapped += (_, _) => owner.activate(index, column);
         Children.Add(place);
         fill(i);
      }
   }

   private bool can_change(int column)
   {
      return owner.is_editable && cells[column].enabled && columns[column].kind != CellKind.Fixed;
   }

   private void fill(int column)
   {
      Border place = (Border)Children[column];
      TableCell cell = cells[column];
      place.Background = new SolidColorBrush(cell.background is null
                                                ? Microsoft.UI.Colors.Transparent
                                                : Looks.color(cell.background));
      ToolTipService.SetToolTip(place, cell.tip);

      if (columns[column].kind == CellKind.Check)
      {
         const string TICKED = "true";
         CheckBox box = new()
         {
            IsChecked = cell.text == TICKED, IsEnabled = can_change(column), MinWidth = 0,
         };
         box.Click += (_, _) => owner.commit(index, column, box.IsChecked == true ? TICKED : "false");
         place.Child = box;
         return;
      }

      TextBlock text = new()
      {
         Text = cell.text, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis,
      };
      Looks.apply(text, cell.style);
      place.Child = text;
   }

   private void tap(int column)
   {
      owner.pick(index, column);

      if (!can_change(column))
      {
         return;
      }

      switch (columns[column].kind)
      {
         case CellKind.Text:
            type_into(column);
            break;

         case CellKind.Choice:
            choose_in(column);
            break;
      }
   }

   private void type_into(int column)
   {
      Border place = (Border)Children[column];

      if (place.Child is TextBox)
      {
         return;
      }

      string start = cells[column].text;
      TextBox box = new() { Text = start };
      bool is_done = false;

      void end(bool accept)
      {
         if (is_done)
         {
            return;
         }

         is_done = true;
         string text = box.Text;
         fill(column);

         if (accept && text != start)
         {
            owner.commit(index, column, text);
         }
      }

      box.LostFocus += (_, _) => end(true);
      box.KeyDown += (_, e) =>
      {
         if (e.Key is VirtualKey.Enter or VirtualKey.Escape)
         {
            e.Handled = true;
            end(e.Key == VirtualKey.Enter);
         }
      };
      box.Loaded += (_, _) =>
      {
         box.Focus(FocusState.Programmatic);
         box.SelectAll();
      };
      place.Child = box;
   }

   private void choose_in(int column)
   {
      IReadOnlyList<string> options = columns[column].options;
      MenuFlyout menu = Looks.menu(options.Select(option => new MenuEntry(
                                                     option, () => owner.commit(index, column, option))
      {
         ticked = option == cells[column].text,
      }));
      menu.ShowAt((FrameworkElement)Children[column]);
   }
}
