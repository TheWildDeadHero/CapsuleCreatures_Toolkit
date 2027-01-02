using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Compilers;
using Jade.Core.Panels;

namespace Agate.App.Controls;

/// <summary>A panel's picture that can be painted on. It is as large as the picture.</summary>
internal sealed class PictureView(Element parent) : Window(parent, WindowStyle.TAB_STOP), ICarryTarget
{
   private Canvas? shown;
   private PixelImage? image;

   /// <summary>Whether a button is held that went down on the picture.</summary>
   private bool is_held;

   /// <summary>Where the mouse was last, as messages give it.</summary>
   private nint last_place;

   /// <inheritdoc/>
   public bool takes_carried => shown is { enabled: true, drop: not null };

   /// <inheritdoc/>
   public void take_carried(string carried, Point place)
   {
      Win32.ScreenToClient(handle, ref place);
      shown?.drop?.Invoke(carried, pixel(place.x), pixel(place.y));
   }

   /// <summary>Shows a picture.</summary>
   public void show(Canvas picture)
   {
      bool is_new = shown is null || !Equals(shown.revision, picture.revision) ||
                    (shown.w, shown.h) != (picture.w, picture.h);
      bool is_other_size = shown?.zoom != picture.zoom || shown.checkered != picture.checkered;
      shown = picture;

      if (is_new)
      {
         image = null;
      }

      if (is_new || is_other_size)
      {
         invalidate();
      }
   }

   /// <inheritdoc/>
   public override bool press_key(int key)
   {
      return shown is { enabled: true, press_key: Func<string, bool> press } && KeyNames.of(key) is string name &&
             press(name);
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.ERASE_BACKGROUND:
            return 1;

         case WindowMessage.PAINT:
            PaintedPart.show(handle, (0, 0), paint);
            return 0;

         case WindowMessage.LEFT_DOWN or WindowMessage.RIGHT_DOWN:
            take_focus();
            Win32.SetCapture(handle);
            is_held = true;
            tell(PointerPhase.Press, w, l, message == WindowMessage.RIGHT_DOWN);
            return 0;

         case WindowMessage.MOUSE_MOVE:
            watch_leaving();
            last_place = l;
            tell(PointerPhase.Move, w, l, (w & InputCode.RIGHT_HELD) != 0);

            if (is_held && (w & InputCode.LEFT_HELD) != 0 && is_outside(l) &&
                shown is { enabled: true } && shown.drag?.Invoke() is string carried)
            {
               // The picture hears no more of this drag.
               is_held = false;
               Carrying.run(this, carried);
            }

            return 0;

         case WindowMessage.LEFT_UP or WindowMessage.RIGHT_UP:
            end_drag(w, l, message == WindowMessage.RIGHT_UP);
            Win32.ReleaseCapture();
            return 0;

         case WindowMessage.CAPTURE_CHANGED:
            // Taken away by the system: a drag must not go on without its end.
            end_drag(0, last_place, false);
            return 0;

         case WindowMessage.MOUSE_LEAVE:
            tell(PointerPhase.Leave, 0, 0, false);
            return 0;

         case WindowMessage.MOUSE_WHEEL when (w & InputCode.WITH_CONTROL) != 0 && shown?.wheel_zoom is not null:
            shown.wheel_zoom(Math.Sign(high(w)));
            return 0;

         default:
            return null;
      }
   }

   private bool is_outside(nint place)
   {
      (int w, int h) = inner_size;
      return low(place) < 0 || high(place) < 0 || low(place) >= w || high(place) >= h;
   }

   private void end_drag(nint w, nint l, bool is_right)
   {
      if (is_held)
      {
         is_held = false;
         tell(PointerPhase.Release, w, l, is_right);
      }
   }

   private IReadOnlyList<PixelLabel> paint(PixelSurface surface)
   {
      if (shown is not null)
      {
         image ??= shown.paint();
         PicturePainter.draw(surface, image, shown.zoom, shown.checkered);
      }

      return [];
   }

   private void tell(PointerPhase phase, nint w, nint l, bool is_right)
   {
      if (shown is { enabled: true, pointer: Action<PointerInput> pointer })
      {
         pointer(new PointerInput(phase, pixel(low(l)), pixel(high(l)), (w & InputCode.LEFT_HELD) != 0, is_right,
                                  is_shift_held, is_control_held, clicks));
      }
   }

   private int pixel(int position) => (int)Math.Floor(position / shown!.zoom);
}

/// <summary>Names of keys, as panels know them.</summary>
internal static class KeyNames
{
   private const int LAST_FUNCTION_KEY = InputCode.KEY_F1 + 11;

   private static readonly Dictionary<int, string> named = new()
   {
      [InputCode.KEY_BACK] = "Back",
      [InputCode.KEY_ENTER] = "Enter",
      [InputCode.KEY_ESCAPE] = "Escape",
      [InputCode.KEY_SPACE] = "Space",
      [InputCode.KEY_PAGE_UP] = "PageUp",
      [InputCode.KEY_PAGE_DOWN] = "PageDown",
      [InputCode.KEY_END] = "End",
      [InputCode.KEY_HOME] = "Home",
      [InputCode.KEY_LEFT] = "Left",
      [InputCode.KEY_UP] = "Up",
      [InputCode.KEY_RIGHT] = "Right",
      [InputCode.KEY_DOWN] = "Down",
      [InputCode.KEY_INSERT] = "Insert",
      [InputCode.KEY_DELETE] = "Delete",
      [InputCode.KEY_ADD] = "Add",
      [InputCode.KEY_SUBTRACT] = "Subtract",
   };

   /// <summary>The name of a key ("Left", "A", "Number1", "F2"), or null.</summary>
   public static string? of(int key)
   {
      return key switch
      {
         >= 'A' and <= 'Z' => ((char)key).ToString(),
         >= '0' and <= '9' => $"Number{(char)key}",
         >= InputCode.KEY_F1 and <= LAST_FUNCTION_KEY => $"F{key - InputCode.KEY_F1 + 1}",
         _ => named.GetValueOrDefault(key),
      };
   }

   /// <summary>The key with a name as menus write it ("S", "1", "F5", "Delete"), or null.</summary>
   public static int? find(string name)
   {
      if (name == ",")
      {
         return InputCode.KEY_COMMA;
      }

      if (name.Length == 1)
      {
         return char.ToUpperInvariant(name[0]);
      }

      if (name[0] == 'F' && int.TryParse(name.AsSpan(1), out int number))
      {
         return InputCode.KEY_F1 + number - 1;
      }

      return named.Where(entry => entry.Value == name).Select(entry => (int?)entry.Key).FirstOrDefault();
   }
}
