using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.Foundation;

namespace Jade.App.Controls;

/// <summary>A bar between two panes of a grid that the user drags to resize the column (or row) with a fixed size.
/// </summary>
internal sealed partial class PaneSplitter : Grid
{
   /// <summary>Width of the bar.</summary>
   public const double THICKNESS = 8;

   private const double SMALLEST = 100;
   private const double LARGEST = 1200;

   private readonly ColumnDefinition? column;
   private readonly RowDefinition? row;

   /// <summary>1 when the resized pane is before the bar, -1 when it is after it.</summary>
   private readonly int direction;

   private double grabbed_at;
   private double size_before;

   /// <summary>Creates a bar between two columns.</summary>
   /// <param name="column">The column it resizes.</param>
   /// <param name="is_left">Whether that column is left of the bar.</param>
   public PaneSplitter(ColumnDefinition column, bool is_left) : this(is_left, InputSystemCursorShape.SizeWestEast)
   {
      this.column = column;
      Width = THICKNESS;
   }

   /// <summary>Creates a bar between two rows.</summary>
   /// <param name="row">The row it resizes.</param>
   /// <param name="is_above">Whether that row is above the bar.</param>
   public PaneSplitter(RowDefinition row, bool is_above) : this(is_above, InputSystemCursorShape.SizeNorthSouth)
   {
      this.row = row;
      Height = THICKNESS;
   }

   private PaneSplitter(bool is_before, InputSystemCursorShape cursor)
   {
      direction = is_before ? 1 : -1;

      // Without a background the bar would not receive the pointer.
      Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.Transparent);
      ProtectedCursor = InputSystemCursor.Create(cursor);
      PointerPressed += press;
      PointerMoved += move;
      PointerReleased += (_, e) => ReleasePointerCapture(e.Pointer);
   }

   private double pointer_at(PointerRoutedEventArgs e)
   {
      Point position = e.GetCurrentPoint((UIElement)Parent).Position;
      return column is null ? position.Y : position.X;
   }

   private void press(object sender, PointerRoutedEventArgs e)
   {
      grabbed_at = pointer_at(e);
      size_before = column?.ActualWidth ?? row!.ActualHeight;
      CapturePointer(e.Pointer);
   }

   private void move(object sender, PointerRoutedEventArgs e)
   {
      if (PointerCaptures?.Count > 0)
      {
         double size = size_before + direction * (pointer_at(e) - grabbed_at);
         GridLength length = new(Math.Clamp(size, SMALLEST, LARGEST));

         if (column is not null)
         {
            column.Width = length;
         }
         else
         {
            row!.Height = length;
         }
      }
   }
}
