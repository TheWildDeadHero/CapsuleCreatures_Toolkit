using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Windows.ApplicationModel.DataTransfer;

namespace Jade.App.Panels;

/// <summary>Texts carried from one control of a panel to another.</summary>
internal static class Drops
{
   /// <summary>Marks a data package as made by this program, so texts of other programs are not taken.</summary>
   private const string FORMAT = "application/x-capsule-studio";

   /// <summary>Starts carrying a text.</summary>
   public static async Task carry(UIElement from, PointerPoint point, string text)
   {
      void fill(UIElement sender, DragStartingEventArgs e)
      {
         e.Data.SetData(FORMAT, text);
         e.Data.RequestedOperation = DataPackageOperation.Copy;
      }

      from.DragStarting += fill;

      try
      {
         await from.StartDragAsync(point);
      }
      finally
      {
         from.DragStarting -= fill;
      }
   }

   /// <summary>Says while something is over a control whether it can be dropped there.</summary>
   public static void accept(DragEventArgs e, bool can_drop)
   {
      e.AcceptedOperation = can_drop && e.DataView.Contains(FORMAT) ? DataPackageOperation.Copy
                                                                    : DataPackageOperation.None;
      e.Handled = true;
   }

   /// <summary>The text that was dropped, or null.</summary>
   public static async Task<string?> text_of(DragEventArgs e)
   {
      return e.DataView.Contains(FORMAT) ? await e.DataView.GetDataAsync(FORMAT) as string : null;
   }
}
