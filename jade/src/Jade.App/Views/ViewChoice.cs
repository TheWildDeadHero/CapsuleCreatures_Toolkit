using Jade.App.Controls;
using Jade.Core.Pages.Native;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jade.App.Views;

/// <summary>The two views to choose from, each with a small drawing of its window.</summary>
internal sealed partial class ViewChoice : UserControl
{
   private const double CARD_WIDTH = 264;
   private const double DRAWING_HEIGHT = 140;
   private const double CORNER = 8;
   private const double SMALL_CORNER = 3;
   private const double GAP = 4;
   private const double LINE = 1;

   private const string GROUP = "view";

   /// <summary>Creates it.</summary>
   /// <param name="start">The view that is chosen at first.</param>
   public ViewChoice(StudioView start)
   {
      chosen = start;
      Content = Build.row(
         card(StudioView.Native, "Windows",
              "Pages and search like in other Windows apps, with panes you can close, and list actions on " +
              "right-click and keys.", native_drawing()),
         card(StudioView.Python, "Python editor",
              "The layout of the Python version: the pages on the left, their parts in tabs, the buttons below each " +
              "list.", python_drawing()));
   }

   /// <summary>Raised when the user picks the other one.</summary>
   public event Action? changed;

   /// <summary>The chosen view.</summary>
   public StudioView chosen { get; private set; }

   private RadioButton card(StudioView view, string title, string description, FrameworkElement drawing)
   {
      TextBlock remark = Build.text(description);
      remark.Foreground = brush("TextFillColorSecondaryBrush");
      StackPanel content = Build.column(drawing, Build.heading(title), remark);
      content.Width = CARD_WIDTH;
      RadioButton button = new()
      {
         Content = content, GroupName = GROUP, IsChecked = view == chosen,
         VerticalAlignment = VerticalAlignment.Top, VerticalContentAlignment = VerticalAlignment.Top,
      };
      AutomationProperties.SetName(button, $"{title}. {description}");
      button.Checked += (_, _) =>
      {
         if (chosen != view)
         {
            chosen = view;
            changed?.Invoke();
         }
      };
      return button;
   }

   // -- the drawings ----------------------------------------------------------------------------------------------

   private static Border native_drawing()
   {
      const double BAR = 12;
      const double NAVIGATION = 56;
      const double PANE = 50;
      Grid page = columns((surface(), new GridLength(PANE)), (surface(true), Build.share()));
      Grid body = columns((lines(6, 1), new GridLength(NAVIGATION)), (page, Build.share()));
      return window(rows((surface(), new GridLength(BAR)), (body, Build.share())));
   }

   private static Border python_drawing()
   {
      const double BAR = 8;
      const double TAB = 10;
      const double LIST = 36;
      Grid tabs = columns((surface(true), Build.share()), (surface(), Build.share()), (surface(), Build.share()),
                          (surface(), Build.share()));
      Grid page = rows((tabs, new GridLength(TAB)), (surface(), Build.share()));
      Grid body = columns((lines(4, 0), new GridLength(LIST)), (page, Build.share()));
      return window(rows((surface(), new GridLength(BAR)), (body, Build.share())));
   }

   private static Border window(UIElement content)
   {
      return new Border
      {
         Child = content, Height = DRAWING_HEIGHT, Padding = new Thickness(Build.SPACING),
         CornerRadius = new CornerRadius(CORNER), BorderThickness = new Thickness(LINE),
         BorderBrush = brush("CardStrokeColorDefaultBrush"), Background = brush("SolidBackgroundFillColorBaseBrush"),
      };
   }

   private static Border surface(bool is_accented = false)
   {
      return new Border
      {
         CornerRadius = new CornerRadius(SMALL_CORNER),
         Background = brush(is_accented ? "AccentFillColorDefaultBrush" : "ControlStrongFillColorDisabledBrush"),
      };
   }

   /// <summary>A list, one of whose entries is chosen.</summary>
   private static StackPanel lines(int count, int chosen)
   {
      const double HEIGHT = 8;
      StackPanel list = new() { Spacing = GAP };

      for (int i = 0; i < count; i++)
      {
         Border line = surface(i == chosen);
         line.Height = HEIGHT;
         list.Children.Add(line);
      }

      return list;
   }

   private static Grid rows(params ReadOnlySpan<(UIElement child, GridLength height)> parts)
   {
      Grid grid = Build.rows(parts);
      grid.RowSpacing = GAP;
      return grid;
   }

   private static Grid columns(params ReadOnlySpan<(FrameworkElement child, GridLength width)> parts)
   {
      Grid grid = new() { ColumnSpacing = GAP };

      foreach ((FrameworkElement child, GridLength width) in parts)
      {
         Grid.SetColumn(child, grid.ColumnDefinitions.Count);
         grid.ColumnDefinitions.Add(new ColumnDefinition { Width = width });
         grid.Children.Add(child);
      }

      return grid;
   }

   private static Brush brush(string name) => (Brush)Application.Current.Resources[name];
}
