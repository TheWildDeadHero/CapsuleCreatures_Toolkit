using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Panels;

namespace Agate.App.Panels;

/// <summary>A control with a label above it.</summary>
/// <param name="place">Where it is shown.</param>
internal abstract class ShownField(ShownPlace place) : Shown(place)
{
   private const int LABEL_GAP = 2;

   private Controls.Label? label;
   private Controls.Label? problem;

   /// <inheritdoc/>
   public override IEnumerable<Element> elements
   {
      get
      {
         IEnumerable<Element> all = controls;
         return all.Concat(new Element?[] { label, problem }.OfType<Element>());
      }
   }

   /// <summary>The controls without the texts around them.</summary>
   protected abstract IEnumerable<Element> controls { get; }

   /// <summary>The height of the control.</summary>
   protected virtual int control_height => Metrics.ROW;

   /// <summary>The width of the control.</summary>
   protected abstract int control_width { get; }

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      if (label is not null)
      {
         label.place(at with { h = Metrics.LINE });
         at = below(at, Metrics.LINE + LABEL_GAP);
      }

      if (problem is not null)
      {
         int h = problem_height(at.w);
         problem.place(new PixelRect(at.x, at.bottom - h, at.w, h));
         at = at with { h = Math.Max(0, at.h - h - LABEL_GAP) };
      }

      // Only what shows several lines has a use for more height than it asks for.
      place_control(control_height > Metrics.ROW ? at : at with { h = Math.Min(at.h, control_height) });
   }

   /// <summary>Places the control.</summary>
   protected abstract void place_control(PixelRect at);

   /// <summary>Shows the texts around the control.</summary>
   protected void show_texts(string? wanted_label, string? wanted_problem = null)
   {
      set(ref label, wanted_label, LabelLook.Plain, false);
      set(ref problem, wanted_problem, LabelLook.Error, true);
   }

   /// <inheritdoc/>
   protected override int natural_width()
   {
      return Math.Max(control_width, label is null ? 0 : Fonts.measure(label.text).w + 1);
   }

   /// <inheritdoc/>
   protected override int natural_height(int w)
   {
      return control_height + (label is null ? 0 : Metrics.LINE + LABEL_GAP) +
             (problem is null ? 0 : problem_height(w) + LABEL_GAP);
   }

   private static PixelRect below(PixelRect at, int used) => at with { y = at.y + used, h = Math.Max(0, at.h - used) };

   private int problem_height(int w) => Fonts.measure(problem!.text, FontKind.Plain, Math.Max(1, w)).h;

   private void set(ref Controls.Label? shown, string? text, LabelLook look, bool is_wrapped)
   {
      if (text is null)
      {
         shown?.destroy();
         shown = null;
      }
      else if (shown is null)
      {
         shown = new Controls.Label(home.parent, text, is_wrapped, look);
         home.view.note_new_controls();
      }
      else
      {
         shown.text = text;
      }
   }
}

/// <summary>A field for text.</summary>
internal sealed class ShownTextField : ShownField
{
   private const int WIDTH = 150;
   private const int FRAME = 8;

   private readonly TextBox box;
   private readonly TextBoxKind kind;

   /// <summary>Creates the field.</summary>
   public ShownTextField(ShownPlace place, TextField field) : base(place)
   {
      kind = kind_of(field);
      box = new TextBox(place.parent, "", kind);
      box.left += commit;
      box.changed += () => user_did(() =>
      {
         if (field_shown.live)
         {
            commit();
         }
      });
   }

   /// <inheritdoc/>
   protected override IEnumerable<Element> controls => [box];

   /// <inheritdoc/>
   protected override int control_width => WIDTH;

   /// <inheritdoc/>
   protected override int least_width
   {
      get
      {
         const int EDGES = 14;
         return field_shown.placeholder is string hint ? Fonts.measure(hint).w + EDGES : 0;
      }
   }

   /// <inheritdoc/>
   protected override int control_height
   {
      get
      {
         int line = Fonts.measure("", kind.is_mono ? FontKind.Mono : FontKind.Plain).h;
         return kind.is_multiline ? field_shown.lines * line + FRAME : Metrics.ROW;
      }
   }

   private TextField field_shown => (TextField)node;

   /// <inheritdoc/>
   public override bool is_one_line => !kind.is_multiline;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && other is TextField { suggestions.Count: 0 } field && kind_of(field) == kind;
   }

   /// <inheritdoc/>
   protected override void place_control(PixelRect at) => box.place(at);

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      TextField field = field_shown;
      show_texts(field.label, field.problem);
      box.hint = field.placeholder ?? "";
      box.is_read_only = field.read_only;

      // What is being typed stays unless the value itself changed.
      bool is_typing = box.has_focus && before is TextField old && old.value == field.value;

      if (!is_typing && box.lines != field.value)
      {
         box.lines = field.value;
      }
   }

   private static TextBoxKind kind_of(TextField field) => new(field.lines > 1, field.mono);

   private void commit()
   {
      TextField field = field_shown;
      string text = box.lines;

      if (text == field.value || field.read_only)
      {
         return;
      }

      field.commit(text);

      if (field.live)
      {
         return;
      }

      box.forget_typing();

      // Refused: the field shows the value that stayed.
      if (is_shown_again(field) && field_shown.value == field.value)
      {
         box.lines = field.value;
      }
   }
}

/// <summary>A field for text that offers texts.</summary>
internal sealed class ShownSuggestField : ShownField
{
   private const int WIDTH = 160;

   private readonly SuggestBox box;

   /// <summary>Creates the field.</summary>
   public ShownSuggestField(ShownPlace place) : base(place)
   {
      box = new SuggestBox(place.parent);
      box.given += text => user_did(() => commit(text));
   }

   /// <inheritdoc/>
   protected override IEnumerable<Element> controls => [box];

   /// <inheritdoc/>
   protected override int control_width => WIDTH;

   private TextField field_shown => (TextField)node;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && other is TextField { suggestions.Count: > 0 };
   }

   /// <inheritdoc/>
   protected override void place_control(PixelRect at) => box.place(at);

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      TextField? old = before as TextField;
      show_texts(field_shown.label, field_shown.problem);

      if (old is null || !old.suggestions.SequenceEqual(field_shown.suggestions))
      {
         string typed = box.text;
         box.suggestions = field_shown.suggestions;
         box.text = typed;
      }

      if (old?.value != field_shown.value)
      {
         box.text = field_shown.value;
      }
   }

   private void commit(string text)
   {
      TextField field = field_shown;

      if (text != field.value)
      {
         field.commit(text);

         if (is_shown_again(field))
         {
            box.text = field_shown.value;
         }
      }
   }
}

/// <summary>A field for a number.</summary>
internal sealed class ShownNumberField : ShownField
{
   private readonly Controls.NumberBox box;

   /// <summary>Creates the field.</summary>
   public ShownNumberField(ShownPlace place) : base(place)
   {
      box = new Controls.NumberBox(place.parent, 0, 0);
      box.changed += commit;
   }

   /// <inheritdoc/>
   protected override IEnumerable<Element> controls => box.elements;

   /// <inheritdoc/>
   protected override int control_width
   {
      get
      {
         const int EDGES = 34;
         const int NARROWEST = 64;
         const int WIDEST = 130;
         NumberField shown = field_shown;
         int digits = Math.Max(Fonts.measure($"{shown.lowest:F0}").w, Fonts.measure($"{shown.highest:F0}").w);
         return Math.Clamp(digits + Fonts.measure(new string('0', shown.decimals)).w + EDGES,
                           Math.Max(NARROWEST, least_width), Math.Max(WIDEST, least_width));
      }
   }

   /// <inheritdoc/>
   protected override int least_width
   {
      get
      {
         const int EDGES = 34;
         return field_shown.placeholder is string hint ? Fonts.measure(hint).w + EDGES : 0;
      }
   }

   private NumberField field_shown => (NumberField)node;

   /// <inheritdoc/>
   protected override void place_control(PixelRect at) => box.place(at);

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      NumberField field = field_shown;
      show_texts(field.label);
      box.limit(field.lowest, field.highest, field.step, field.decimals);
      box.can_be_empty = field.clear is not null;
      box.element.hint = field.placeholder ?? "";

      // What is being typed stays unless the value itself changed.
      if (!box.element.has_focus || (before as NumberField)?.value != field.value || box.value != field.value)
      {
         box.value = field.value;
      }
   }

   private void commit(double? value)
   {
      NumberField field = field_shown;

      if (value is double number)
      {
         field.commit(number);
      }
      else
      {
         field.clear?.Invoke();
      }

      // Refused: the field shows the value that stayed.
      if (is_shown_again(field))
      {
         box.value = field_shown.value;
      }
   }
}

/// <summary>A drop-down list.</summary>
internal sealed class ShownChoice : ShownField
{
   private readonly ComboBox box;

   /// <summary>Creates the list.</summary>
   public ShownChoice(ShownPlace place) : base(place)
   {
      box = new ComboBox(place.parent, []);
      box.changed += choose;
   }

   /// <inheritdoc/>
   protected override IEnumerable<Element> controls => [box];

   /// <inheritdoc/>
   protected override int control_width
   {
      get
      {
         const int EDGES = 32;
         const int NARROWEST = 64;
         const int WIDEST = 220;
         const int LOOKED_AT = 200;
         int widest = choice.options.Take(LOOKED_AT).Select(o => Fonts.measure(o).w).DefaultIfEmpty().Max();
         return Math.Clamp(widest + EDGES, NARROWEST, WIDEST);
      }
   }

   private Choice choice => (Choice)node;

   /// <inheritdoc/>
   protected override void place_control(PixelRect at) => box.place(at with { h = Metrics.ROW });

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      show_texts(choice.label);
      box.choices = choice.options;
      box.selected = choice.selected;
   }

   private void choose()
   {
      Choice before = choice;
      int picked = box.selected;

      if (picked >= 0 && picked != before.selected)
      {
         before.select(picked);

         if (is_shown_again(before))
         {
            box.selected = choice.selected;
         }
      }
   }
}

/// <summary>A bar the user drags to a whole number.</summary>
internal sealed class ShownSlider : ShownField
{
   private const int WIDTH = 150;

   private readonly Controls.Slider bar;

   /// <summary>Creates the bar.</summary>
   public ShownSlider(ShownPlace place) : base(place)
   {
      bar = new Controls.Slider(place.parent);
      bar.changed += value => ((Jade.Core.Panels.Slider)node).set(value);
   }

   /// <inheritdoc/>
   protected override IEnumerable<Element> controls => [bar];

   /// <inheritdoc/>
   protected override int control_width => WIDTH;

   /// <inheritdoc/>
   protected override void place_control(PixelRect at) => bar.place(at);

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Jade.Core.Panels.Slider slider = (Jade.Core.Panels.Slider)node;
      show_texts(slider.label);
      bar.show(slider.value, slider.lowest, slider.highest);
   }
}

/// <summary>A color the user picks in the system's dialog.</summary>
internal sealed class ShownColorField : ShownField
{
   private const int SWATCH = 23;

   private readonly Swatch swatch;
   private readonly Controls.Button button;

   /// <summary>Creates the field.</summary>
   public ShownColorField(ShownPlace place) : base(place)
   {
      swatch = new Swatch(place.parent);
      button = new Controls.Button(place.parent, "", choose);
   }

   /// <inheritdoc/>
   protected override IEnumerable<Element> controls => [button, swatch];

   /// <inheritdoc/>
   protected override int control_width => SWATCH + Metrics.SPACING + Fonts.measure("#dddddd").w + SWATCH;

   private ColorField field => (ColorField)node;

   /// <inheritdoc/>
   protected override void place_control(PixelRect at)
   {
      at = at with { w = Math.Min(at.w, control_width) };
      swatch.place(Metrics.take_left(ref at, SWATCH));
      button.place(at);
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      show_texts(field.label);
      button.text = field.value;
      swatch.show(MapPainter.parse(field.value));
   }

   private void choose()
   {
      if (Dialogs.ask_color(MapPainter.parse(field.value)) is not Rgba color)
      {
         return;
      }

      string value = $"#{color.r:x2}{color.g:x2}{color.b:x2}";

      if (!string.Equals(value, field.value, StringComparison.OrdinalIgnoreCase))
      {
         field.commit(value);
      }
   }

   /// <summary>A small field of the color.</summary>
   private sealed class Swatch(Element parent) : Window(parent)
   {
      private Rgba shown;

      /// <summary>Shows a color.</summary>
      public void show(Rgba color)
      {
         shown = color;
         invalidate();
      }

      /// <inheritdoc/>
      protected override nint? on_message(uint message, nint w, nint l)
      {
         if (message != WindowMessage.PAINT)
         {
            return null;
         }

         (int width, int height) = inner_size;
         PaintedPart.show(handle, (0, 0), surface =>
         {
            surface.fill(surface.part, shown);
            surface.frame(new PixelRect(0, 0, width, height), new Rgba(0, 0, 0));
            return [];
         });
         return 0;
      }
   }
}
