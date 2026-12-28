using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jade.App.Controls;

/// <summary>Short ways to build the controls every page uses.</summary>
internal static class Build
{
   /// <summary>Space between related controls.</summary>
   public const double SPACING = 8;

   /// <summary>Space around a pane.</summary>
   public const double MARGIN = 12;

   /// <summary>Text that wraps.</summary>
   public static TextBlock text(string content = "") => new() { Text = content, TextWrapping = TextWrapping.Wrap };

   /// <summary>A pane's heading.</summary>
   public static TextBlock heading(string content)
   {
      return new TextBlock { Text = content, Style = (Style)Application.Current.Resources["BodyStrongTextBlockStyle"] };
   }

   /// <summary>A button.</summary>
   public static Button button(string label, string tip, Action click)
   {
      Button made = new() { Content = label };
      ToolTipService.SetToolTip(made, tip);
      made.Click += (_, _) => click();
      return made;
   }

   /// <summary>Controls below each other.</summary>
   public static StackPanel column(params ReadOnlySpan<UIElement> children) => stack(Orientation.Vertical, children);

   /// <summary>Controls beside each other.</summary>
   public static StackPanel row(params ReadOnlySpan<UIElement> children) => stack(Orientation.Horizontal, children);

   /// <summary>A grid of one column whose rows are as high as given.</summary>
   public static Grid rows(params ReadOnlySpan<(UIElement child, GridLength height)> parts)
   {
      Grid grid = new() { RowSpacing = SPACING };

      foreach ((UIElement child, GridLength height) in parts)
      {
         grid.RowDefinitions.Add(new RowDefinition { Height = height });
         Grid.SetRow((FrameworkElement)child, grid.Children.Count);
         grid.Children.Add(child);
      }

      return grid;
   }

   /// <summary>A row that scrolls sideways where it doesn't fit, so none of its controls gets out of reach.</summary>
   public static ScrollViewer sideways(StackPanel row)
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

   /// <summary>A share of the space that is left.</summary>
   public static GridLength share(double weight = 1) => new(weight, GridUnitType.Star);

   private static StackPanel stack(Orientation orientation, ReadOnlySpan<UIElement> children)
   {
      StackPanel panel = new() { Orientation = orientation, Spacing = SPACING };

      foreach (UIElement child in children)
      {
         panel.Children.Add(child);
      }

      return panel;
   }
}
