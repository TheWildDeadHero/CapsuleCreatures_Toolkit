using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace Jade.App.Controls;

/// <summary>A bar between two columns of a grid that the user drags to resize the column with a fixed width.</summary>
internal sealed partial class PaneSplitter : Grid
{
   /// <summary>Width of the bar.</summary>
   public const double THICKNESS = 8;

   private const double NARROWEST = 180;
   private const double WIDEST = 720;

   private readonly ColumnDefinition column;

   /// <summary>1 when the column is left of the bar, -1 when it is right of it.</summary>
   private readonly int direction;

   private double grabbed_at;
   private double width_before;

   /// <summary>Creates the bar.</summary>
   /// <param name="column">The column it resizes.</param>
   /// <param name="is_left">Whether that column is left of the bar.</param>
   public PaneSplitter(ColumnDefinition column, bool is_left)
   {
      this.column = column;
      direction = is_left ? 1 : -1;
      Width = THICKNESS;

      // Without a background the bar would not receive the pointer.
      Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.Transparent);
      ProtectedCursor = InputSystemCursor.Create(InputSystemCursorShape.SizeWestEast);
      PointerPressed += press;
      PointerMoved += move;
      PointerReleased += (_, e) => ReleasePointerCapture(e.Pointer);
   }

   private double pointer_x(PointerRoutedEventArgs e) => e.GetCurrentPoint((UIElement)Parent).Position.X;

   private void press(object sender, PointerRoutedEventArgs e)
   {
      grabbed_at = pointer_x(e);
      width_before = column.ActualWidth;
      CapturePointer(e.Pointer);
   }

   private void move(object sender, PointerRoutedEventArgs e)
   {
      if (PointerCaptures?.Count > 0)
      {
         double width = width_before + direction * (pointer_x(e) - grabbed_at);
         column.Width = new GridLength(Math.Clamp(width, NARROWEST, WIDEST));
      }
   }
}
