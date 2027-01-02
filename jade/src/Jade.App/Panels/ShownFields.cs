using System.Globalization;
using Jade.App.Controls;
using Jade.App.Native;
using Jade.App.Views;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;
using Windows.UI;
using XamlButton = Microsoft.UI.Xaml.Controls.Button;
using XamlSlider = Microsoft.UI.Xaml.Controls.Slider;

namespace Jade.App.Panels;

/// <summary>Looks shared by the controls.</summary>
internal static class Looks
{
   /// <summary>The font of source text and tables in columns.</summary>
   public static readonly FontFamily MONO = new("Consolas");

   /// <summary>The color of a text's style.</summary>
   public static Brush brush(TextStyle style)
   {
      string name = style switch
      {
         TextStyle.Muted => "TextFillColorSecondaryBrush",
         TextStyle.Error => "SystemFillColorCriticalBrush",
         TextStyle.Warning => "SystemFillColorCautionBrush",
         _ => "TextFillColorPrimaryBrush",
      };
      return (Brush)Application.Current.Resources[name];
   }

   /// <summary>Gives a text its style.</summary>
   public static void apply(TextBlock text, TextStyle style)
   {
      text.Foreground = brush(style);
      text.FontWeight = style == TextStyle.Heading
         ? Microsoft.UI.Text.FontWeights.SemiBold
         : Microsoft.UI.Text.FontWeights.Normal;

      if (style == TextStyle.Mono)
      {
         text.FontFamily = MONO;
      }
   }

   /// <summary>Reads "#rrggbb".</summary>
   public static Color color(string text)
   {
      const int BYTE_DIGITS = 2;
      byte part(int index)
      {
         return byte.TryParse(text.AsSpan(1 + index * BYTE_DIGITS, BYTE_DIGITS), NumberStyles.HexNumber,
                              CultureInfo.InvariantCulture, out byte value)
            ? value
            : byte.MinValue;
      }

      const int RED = 0;
      const int GREEN = 1;
      const int BLUE = 2;
      const int LENGTH = 1 + 3 * BYTE_DIGITS;
      return text.Length == LENGTH
         ? Color.FromArgb(byte.MaxValue, part(RED), part(GREEN), part(BLUE))
         : Microsoft.UI.Colors.Black;
   }

   /// <summary>Makes a menu.</summary>
   public static MenuFlyout menu(IEnumerable<MenuEntry> entries)
   {
      MenuFlyout menu = new();
      fill(menu.Items, entries);
      return menu;
   }

   /// <summary>Fills a menu.</summary>
   public static void fill(IList<MenuFlyoutItemBase> items, IEnumerable<MenuEntry> entries)
   {
      foreach (MenuEntry entry in entries)
      {
         items.Add(item(entry));
      }
   }

   private static MenuFlyoutItemBase item(MenuEntry entry)
   {
      if (entry.entries.Count > 0)
      {
         MenuFlyoutSubItem below = new() { Text = entry.label, IsEnabled = entry.enabled };
         fill(below.Items, entry.entries);
         return below;
      }

      if (entry.click is not Action click)
      {
         return new MenuFlyoutSeparator();
      }

      MenuFlyoutItem made = entry.ticked is bool ticked
         ? new ToggleMenuFlyoutItem { IsChecked = ticked }
         : new MenuFlyoutItem();
      made.Text = entry.label;
      made.IsEnabled = entry.enabled;
      made.Click += (_, _) => click();
      return made;
   }
}

/// <summary>A text.</summary>
internal sealed class ShownLabel : Shown
{
   private readonly TextBlock text = Build.text();

   /// <inheritdoc/>
   public override FrameworkElement element => text;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Label label = (Label)node;
      text.Text = label.text;
      text.IsTextSelectionEnabled = label.selectable;

      if ((before as Label)?.style != label.style)
      {
         Looks.apply(text, label.style);
      }
   }
}

/// <summary>A button.</summary>
internal sealed class ShownButton : Shown
{
   private readonly XamlButton button = new();

   /// <summary>Creates it.</summary>
   public ShownButton()
   {
      button.Click += (_, _) => ((Core.Panels.Button)node).click();
   }

   /// <inheritdoc/>
   public override FrameworkElement element => button;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Core.Panels.Button shown = (Core.Panels.Button)node;

      if (View.is_native && Icons.of_sign(shown.label) is string glyph)
      {
         if ((before as Core.Panels.Button)?.label != shown.label)
         {
            button.Content = Icons.icon(glyph);
            AutomationProperties.SetName(button, ActionRoles.of(shown.label).ToString());
         }
      }
      else
      {
         button.Content = shown.label;
      }

      if (shown.primary && before is null)
      {
         button.Style = (Style)Application.Current.Resources["AccentButtonStyle"];
      }
   }
}

/// <summary>A button that stays pressed.</summary>
internal sealed class ShownToggle : Shown
{
   private readonly ToggleButton button = new();

   /// <summary>Creates it.</summary>
   public ShownToggle()
   {
      button.Click += (_, _) =>
      {
         bool pressed = button.IsChecked == true;

         // The panel decides whether it stays pressed.
         button.IsChecked = ((Toggle)node).pressed;
         ((Toggle)node).set(pressed);
      };
   }

   /// <inheritdoc/>
   public override FrameworkElement element => button;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Toggle toggle = (Toggle)node;
      button.Content = toggle.label;
      button.IsChecked = toggle.pressed;
   }
}

/// <summary>A button with a menu.</summary>
internal sealed class ShownMenuButton : Shown
{
   private readonly DropDownButton button = new();

   /// <inheritdoc/>
   public override FrameworkElement element => button;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      MenuButton menu = (MenuButton)node;
      button.Content = menu.label;
      button.Flyout = Looks.menu(menu.entries);
   }
}

/// <summary>A text field.</summary>
internal sealed class ShownTextField : Shown
{
   private readonly TextBox box = new() { HorizontalAlignment = HorizontalAlignment.Stretch };
   private readonly TextBlock problem = Build.text();
   private readonly StackPanel panel;

   /// <summary>Creates it.</summary>
   public ShownTextField()
   {
      Looks.apply(problem, TextStyle.Error);
      panel = Build.column(box, problem);
      box.LostFocus += (_, _) => commit();
      box.KeyDown += (_, e) =>
      {
         if (e.Key == VirtualKey.Enter && !box.AcceptsReturn)
         {
            commit();
         }
      };
      box.TextChanged += (_, _) => user_did(() =>
      {
         if (((TextField)node).live)
         {
            commit();
         }
      });
   }

   /// <inheritdoc/>
   public override FrameworkElement element => panel;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && ((TextField)other).suggestions.Count == 0;
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      const double LINE_HEIGHT = 20;
      TextField field = (TextField)node;
      box.Header = field.label;
      box.PlaceholderText = field.placeholder ?? "";
      box.IsReadOnly = field.read_only;
      box.IsEnabled = field.enabled;
      box.AcceptsReturn = field.lines > 1;
      box.TextWrapping = field.lines > 1 ? TextWrapping.Wrap : TextWrapping.NoWrap;
      box.MinHeight = field.lines > 1 ? field.lines * LINE_HEIGHT : 0;
      problem.Text = field.problem ?? "";
      problem.Visibility = field.problem is null ? Visibility.Collapsed : Visibility.Visible;

      if (field.mono)
      {
         box.FontFamily = Looks.MONO;
      }

      // What is being typed stays unless the value itself changed.
      bool is_typing = box.FocusState != FocusState.Unfocused && before is TextField old && old.value == field.value;

      if (!is_typing && text_in_box() != field.value)
      {
         box.Text = field.value;
      }
   }

   /// <summary>A text box separates lines by CR; the files use LF.</summary>
   private string text_in_box() => box.Text.Replace("\r\n", "\n").Replace('\r', '\n');

   private void commit()
   {
      TextField field = (TextField)node;
      string text = text_in_box();

      if (text == field.value || field.read_only)
      {
         return;
      }

      field.commit(text);

      // Refused: the field shows the value that stayed.
      if (!field.live && ((TextField)node).value == field.value)
      {
         box.Text = field.value;
      }
   }
}

/// <summary>A text field that offers texts.</summary>
internal sealed class ShownSuggestField : Shown
{
   private readonly AutoSuggestBox box = new() { HorizontalAlignment = HorizontalAlignment.Stretch };

   /// <summary>Creates it.</summary>
   public ShownSuggestField()
   {
      box.TextChanged += (_, e) =>
      {
         if (e.Reason == AutoSuggestionBoxTextChangeReason.UserInput)
         {
            offer();
         }
      };
      box.GotFocus += (_, _) => offer();
      box.QuerySubmitted += (_, _) => commit();
      box.LostFocus += (_, _) => commit();
   }

   /// <inheritdoc/>
   public override FrameworkElement element => box;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && ((TextField)other).suggestions.Count > 0;
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      TextField field = (TextField)node;
      box.Header = field.label;
      box.PlaceholderText = field.problem ?? field.placeholder ?? "";

      if (before is not TextField old || old.value != field.value)
      {
         box.Text = field.value;
      }
   }

   private void offer()
   {
      box.ItemsSource = ((TextField)node).suggestions
                                         .Where(text => text.Contains(box.Text, StringComparison.OrdinalIgnoreCase))
                                         .ToList();
   }

   private void commit()
   {
      TextField field = (TextField)node;

      if (box.Text != field.value)
      {
         field.commit(box.Text);
         box.Text = ((TextField)node).value;
      }
   }
}

/// <summary>A number field.</summary>
internal sealed class ShownNumberField : Shown
{
   private readonly NumberBox box = new()
   {
      SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Compact,
      HorizontalAlignment = HorizontalAlignment.Stretch,
   };

   /// <summary>Creates it.</summary>
   public ShownNumberField()
   {
      box.ValueChanged += (_, e) => user_did(() =>
      {
         NumberField field = (NumberField)node;

         if (double.IsNaN(e.NewValue))
         {
            if (field.clear is Action clear)
            {
               clear();
            }
            else
            {
               update(field);
            }

            return;
         }

         double value = Math.Round(e.NewValue, field.decimals);

         if (value != field.value)
         {
            field.commit(value);
            update(node);
         }
      });
   }

   /// <inheritdoc/>
   public override FrameworkElement element => box;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      NumberField field = (NumberField)node;
      box.Header = field.label;
      box.PlaceholderText = field.placeholder ?? "";
      box.Minimum = field.lowest;
      box.Maximum = field.highest;
      box.SmallChange = field.step;
      box.Value = field.value ?? double.NaN;
   }
}

/// <summary>A drop-down list.</summary>
internal sealed class ShownChoice : Shown
{
   private readonly ComboBox box = new() { HorizontalAlignment = HorizontalAlignment.Stretch };

   /// <summary>Creates it.</summary>
   public ShownChoice()
   {
      box.SelectionChanged += (_, _) => user_did(() =>
      {
         Choice choice = (Choice)node;

         if (box.SelectedIndex >= 0 && box.SelectedIndex != choice.selected)
         {
            choice.select(box.SelectedIndex);
            update(node);
         }
      });
   }

   /// <inheritdoc/>
   public override FrameworkElement element => box;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Choice choice = (Choice)node;
      box.Header = choice.label;

      if (before is not Choice old || !old.options.SequenceEqual(choice.options))
      {
         box.ItemsSource = choice.options.ToList();
      }

      box.SelectedIndex = choice.selected;
   }
}

/// <summary>A check box.</summary>
internal sealed class ShownCheck : Shown
{
   private readonly CheckBox box = new();

   /// <summary>Creates it.</summary>
   public ShownCheck()
   {
      box.Click += (_, _) =>
      {
         ((Check)node).set(box.IsChecked == true);
         update(node);
      };
   }

   /// <inheritdoc/>
   public override FrameworkElement element => box;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Check check = (Check)node;
      box.Content = check.label;
      box.IsChecked = check.value;
   }
}

/// <summary>A bar to drag.</summary>
internal sealed class ShownSlider : Shown
{
   private readonly XamlSlider bar = new() { HorizontalAlignment = HorizontalAlignment.Stretch };

   /// <summary>Creates it.</summary>
   public ShownSlider()
   {
      bar.ValueChanged += (_, e) => user_did(() => ((Core.Panels.Slider)node).set((int)e.NewValue));
   }

   /// <inheritdoc/>
   public override FrameworkElement element => bar;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Core.Panels.Slider slider = (Core.Panels.Slider)node;
      bar.Header = slider.label;
      bar.Minimum = slider.lowest;
      bar.Maximum = slider.highest;
      bar.Value = slider.value;
   }
}

/// <summary>A color to pick.</summary>
internal sealed class ShownColorField : Shown
{
   private const double SWATCH = 24;

   private readonly DropDownButton button = new();
   private readonly Border swatch = new() { Width = SWATCH, Height = SWATCH };
   private readonly TextBlock text = Build.text();
   private readonly ColorPicker picker = new() { IsAlphaEnabled = false };

   /// <summary>Creates it.</summary>
   public ShownColorField()
   {
      Flyout flyout = new() { Content = picker };

      // One change per visit, not one per pixel the pointer crosses.
      flyout.Closed += (_, _) =>
      {
         Color picked = picker.Color;
         string value = $"#{picked.R:x2}{picked.G:x2}{picked.B:x2}";

         if (!string.Equals(value, ((ColorField)node).value, StringComparison.OrdinalIgnoreCase))
         {
            ((ColorField)node).commit(value);
         }
      };
      button.Content = Build.row(swatch, text);
      button.Flyout = flyout;
   }

   /// <inheritdoc/>
   public override FrameworkElement element => button;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      ColorField field = (ColorField)node;
      Color color = Looks.color(field.value);
      swatch.Background = new SolidColorBrush(color);
      picker.Color = color;
      text.Text = field.label is null ? field.value : $"{field.label}: {field.value}";
   }
}
