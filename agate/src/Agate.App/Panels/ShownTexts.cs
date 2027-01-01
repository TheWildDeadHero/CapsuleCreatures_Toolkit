using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Panels;

namespace Agate.App.Panels;

/// <summary>A text.</summary>
internal sealed class ShownLabel : Shown
{
   private const int BOX_EDGE = 8;

   private readonly SystemControl control;
   private readonly TextStyle style;

   /// <summary>Creates the text.</summary>
   public ShownLabel(ShownPlace place, Jade.Core.Panels.Label label) : base(place)
   {
      style = label.style;

      // Only an edit box lets its text be selected.
      control = label.selectable
         ? new TextBox(place.parent, "", new TextBoxKind(true, style == TextStyle.Mono, true))
         : new Controls.Label(place.parent, "", true, Looks.of(style));
   }

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [control];

   private Jade.Core.Panels.Label label => (Jade.Core.Panels.Label)node;

   /// <summary>Space an edit box keeps beside its text.</summary>
   private int edge => control is TextBox ? BOX_EDGE : 1;

   private FontKind font => Controls.Label.font_of(Looks.of(style));

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && other is Jade.Core.Panels.Label text && text.style == style &&
             text.selectable == control is TextBox;
   }

   /// <inheritdoc/>
   public override void arrange(PixelRect at) => control.place(at);

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      if (control is TextBox box)
      {
         box.lines = label.text;
      }
      else
      {
         control.text = label.text;
      }
   }

   /// <inheritdoc/>
   protected override int natural_width() => Fonts.measure(label.text, font).w + edge;

   /// <inheritdoc/>
   protected override int natural_height(int w) => Fonts.measure(label.text, font, Math.Max(1, w - edge)).h;
}

/// <summary>A node shown by one button.</summary>
internal abstract class ShownButtonBase(ShownPlace place) : Shown(place)
{
   private const int PADDING = 18;
   private const int NARROWEST = 28;

   /// <summary>Space above and below a text of several lines.</summary>
   private const int PADDING_ALONG = 8;

   /// <summary>The button.</summary>
   protected abstract Controls.Button button { get; }

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [button];

   /// <summary>Space beside its text.</summary>
   protected virtual int padding => PADDING;

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      // A button is as wide as its text, unless it takes the free space.
      int w = weight > 0 ? at.w : Math.Min(at.w, wanted_width);
      button.place(at with { w = w, h = Math.Min(at.h, natural_height(w)) });
   }

   /// <inheritdoc/>
   protected override int natural_width() => Math.Max(NARROWEST, Fonts.measure(button.text).w + padding);

   /// <inheritdoc/>
   protected override int natural_height(int w)
   {
      string text = button.text;

      // Where the text does not fit beside the edges, it goes on in the next line.
      return Fonts.measure(text).w + padding <= w
         ? Metrics.ROW
         : Math.Max(Metrics.ROW, Fonts.measure(text, FontKind.Plain, Math.Max(1, w - padding)).h + PADDING_ALONG);
   }
}

/// <summary>A button.</summary>
internal sealed class ShownButton : ShownButtonBase
{
   /// <summary>Creates the button.</summary>
   public ShownButton(ShownPlace place) : base(place)
   {
      button = new Controls.Button(place.parent, "", () => ((Jade.Core.Panels.Button)node).click());
   }

   /// <inheritdoc/>
   protected override Controls.Button button { get; }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      button.text = Controls.Menu.plain(((Jade.Core.Panels.Button)node).label);
   }
}

/// <summary>A button that stays pressed.</summary>
internal sealed class ShownToggle : ShownButtonBase
{
   private readonly CheckBox box;

   /// <summary>Creates the button.</summary>
   public ShownToggle(ShownPlace place) : base(place)
   {
      box = new CheckBox(place.parent, "", turn, true);
   }

   /// <inheritdoc/>
   protected override Controls.Button button => box;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      box.text = Controls.Menu.plain(((Toggle)node).label);
      box.is_checked = ((Toggle)node).pressed;
   }

   private void turn()
   {
      bool is_pressed = box.is_checked;

      // The panel decides whether it stays pressed.
      box.is_checked = ((Toggle)node).pressed;
      ((Toggle)node).set(is_pressed);
   }
}

/// <summary>A button that opens a menu.</summary>
internal sealed class ShownMenuButton : ShownButtonBase
{
   /// <summary>Creates the button.</summary>
   public ShownMenuButton(ShownPlace place) : base(place)
   {
      button = new Controls.Button(place.parent, "", open);
   }

   /// <inheritdoc/>
   protected override Controls.Button button { get; }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      button.text = $"{Controls.Menu.plain(((MenuButton)node).label)} \u00BB";
   }

   private void open()
   {
      Point corner = new() { y = Metrics.ROW };
      Win32.ClientToScreen(button.handle, ref corner);
      Controls.Menu.of(((MenuButton)node).entries).pop_up(corner);
   }
}

/// <summary>A check box.</summary>
internal sealed class ShownCheck : ShownButtonBase
{
   private const int BOX = 22;

   private readonly CheckBox box;

   /// <summary>Creates the box.</summary>
   public ShownCheck(ShownPlace place) : base(place)
   {
      box = new CheckBox(place.parent, "", turn);
   }

   /// <inheritdoc/>
   protected override Controls.Button button => box;

   /// <inheritdoc/>
   protected override int padding => BOX;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      box.text = Controls.Menu.plain(((Check)node).label);
      box.is_checked = ((Check)node).value;
   }

   private void turn()
   {
      Check before = (Check)node;
      before.set(box.is_checked);

      // Refused: the box shows the state that stayed.
      if (is_shown_again(before))
      {
         box.is_checked = ((Check)node).value;
      }
   }
}
