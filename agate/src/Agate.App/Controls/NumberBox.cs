using System.Globalization;
using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>
/// A box for a number, with arrows. A number typed counts once the user goes on to something else or presses Enter;
/// anything that is no number is put back.
/// </summary>
internal sealed class NumberBox
{
   private readonly TextBox box;
   private readonly Arrows arrows;
   private double lowest;
   private double highest;
   private double step = 1;
   private int decimals;
   private double? shown;

   /// <summary>Creates the box.</summary>
   public NumberBox(Element parent, double lowest, double highest)
   {
      this.lowest = lowest;
      this.highest = highest;
      shown = lowest;
      box = new TextBox(parent, text_of(shown));
      arrows = new Arrows(parent, box, clicks => set_by_user((shown ?? Math.Max(0, this.lowest)) + clicks * step));
      box.left += read;
   }

   /// <summary>Raised when the user changed the number; null: the box was emptied.</summary>
   public event Action<double?>? changed;

   /// <summary>Whether the box can be emptied.</summary>
   public bool can_be_empty { get; set; }

   /// <summary>The number, or null for an empty box.</summary>
   public double? value
   {
      get => shown;
      set
      {
         shown = value;
         box.text = text_of(value);
      }
   }

   /// <summary>The number, where it is a whole one and never missing.</summary>
   public int number
   {
      get => (int)(shown ?? lowest);
      set => this.value = value;
   }

   /// <summary>The highest number it takes.</summary>
   public double maximum
   {
      set => highest = value;
   }

   /// <summary>The controls it is made of.</summary>
   public IReadOnlyList<Element> elements => [box, arrows];

   /// <summary>The control that is typed into.</summary>
   public TextBox element => box;

   /// <summary>Changes what it takes.</summary>
   public void limit(double least, double most, double arrow_step, int digits)
   {
      (lowest, highest, step, decimals) = (least, most, arrow_step, digits);
   }

   /// <summary>Puts it somewhere in its parent.</summary>
   public void place(PixelRect at)
   {
      box.place(at with { w = Math.Max(0, at.w - Arrows.WIDTH) });
      arrows.place(at with { x = at.right - Arrows.WIDTH, w = Arrows.WIDTH });
   }

   /// <summary>Shows or hides it.</summary>
   public void show(bool is_shown)
   {
      box.show(is_shown);
      arrows.show(is_shown);
   }

   private string text_of(double? wanted) => wanted?.ToString($"F{decimals}", CultureInfo.InvariantCulture) ?? "";

   private void read()
   {
      string typed = box.text.Trim();

      if (typed == text_of(shown))
      {
         return;
      }

      if (typed.Length == 0 && can_be_empty)
      {
         value = null;
         changed?.Invoke(null);
      }
      else if (double.TryParse(typed.Replace(',', '.'), NumberStyles.Float, CultureInfo.InvariantCulture,
                               out double wanted) && double.IsFinite(wanted))
      {
         set_by_user(wanted);
      }
      else
      {
         value = shown;
      }

      box.forget_typing();
   }

   private void set_by_user(double wanted)
   {
      double taken = Math.Round(Math.Clamp(wanted, lowest, highest), decimals);
      bool is_new = taken != shown;
      value = taken;

      if (is_new)
      {
         changed?.Invoke(taken);
      }
   }

   /// <summary>The arrows beside the box.</summary>
   private sealed unsafe class Arrows : SystemControl
   {
      public const int WIDTH = 18;

      /// <summary>The arrows' own number stays in the middle of a wide range, so both always work.</summary>
      private const int RANGE = 10000;

      private readonly Action<int> step;

      public Arrows(Element parent, TextBox box, Action<int> step) : base(
         parent, "msctls_updown32", "", SpinCode.STYLE_ARROW_KEYS)
      {
         this.step = step;

         // The arrow keys work in the box.
         send(SpinCode.SET_BUDDY, box.handle);
         send(SpinCode.SET_RANGE, -RANGE, RANGE);
      }

      public override nint? on_notify(int code, nint details)
      {
         if (code != SpinCode.CHANGING)
         {
            return null;
         }

         step(((SpinNotification*)details)->delta);

         // The arrows keep no number of their own.
         return 1;
      }
   }
}
