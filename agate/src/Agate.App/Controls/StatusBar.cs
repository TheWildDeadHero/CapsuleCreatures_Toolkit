using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>The line at the bottom of the window: a message and, where wanted, a second part with details.</summary>
internal sealed unsafe class StatusBar(Element parent, bool has_details = false)
   : SystemControl(parent, "msctls_statusbar32", "", 0)
{
   /// <summary>Its height.</summary>
   public const int HEIGHT = 22;

   /// <summary>The message's part of the width.</summary>
   private const double MESSAGE_PART = .45;

   private const int DETAILS = 1;

   private string shown_details = "";

   /// <summary>What the second part says.</summary>
   public string details
   {
      set
      {
         if (shown_details != value)
         {
            shown_details = value;
            Win32.send_text(handle, StatusCode.SET_TEXT, DETAILS, value);
         }
      }
   }

   /// <inheritdoc/>
   protected override void move(PixelRect at)
   {
      base.move(at);

      if (has_details)
      {
         const int TO_THE_END = -1;
         int* ends = stackalloc int[] { (int)(at.w * MESSAGE_PART), TO_THE_END };
         send(StatusCode.SET_PARTS, DETAILS + 1, (nint)ends);

         // What was told before there was a second part is lost.
         Win32.send_text(handle, StatusCode.SET_TEXT, DETAILS, shown_details);
      }
   }
}
