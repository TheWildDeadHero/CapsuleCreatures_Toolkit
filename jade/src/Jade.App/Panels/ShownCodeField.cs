using Jade.App.Controls;
using Jade.Core.Panels;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.System;
using Windows.UI;

namespace Jade.App.Panels;

/// <summary>An editor for source text.</summary>
internal sealed class ShownCodeField : Shown
{
   private const double NUMBER_WIDTH = 48;
   private const int LETTERS_BEFORE_WORDS = 2;
   private static readonly TimeSpan pause = TimeSpan.FromMilliseconds(400);

   private readonly RichEditBox box = new()
   {
      FontFamily = Looks.MONO, IsSpellCheckEnabled = false, TextWrapping = TextWrapping.NoWrap,
      ClipboardCopyFormat = RichEditClipboardFormat.PlainText,
   };

   private readonly TextBlock numbers = new()
   {
      FontFamily = Looks.MONO, TextAlignment = TextAlignment.Right, Width = NUMBER_WIDTH,
   };

   private readonly Microsoft.UI.Xaml.Controls.Canvas number_place = new() { Width = NUMBER_WIDTH };
   private readonly Grid grid = new() { ColumnSpacing = Build.SPACING };
   private readonly DispatcherTimer timer = new() { Interval = pause };
   private readonly CompletionList completions;
   private readonly ToolTip note = new();
   private int note_place = -1;
   private ScrollViewer? scroller;

   /// <summary>Creates it.</summary>
   public ShownCodeField()
   {
      completions = new CompletionList(box);
      Looks.apply(numbers, TextStyle.Muted);
      number_place.Children.Add(numbers);

      // A canvas also shows what is beyond its edge.
      number_place.SizeChanged += (_, e) => number_place.Clip = new Microsoft.UI.Xaml.Media.RectangleGeometry
      {
         Rect = new Windows.Foundation.Rect(0, 0, e.NewSize.Width, e.NewSize.Height),
      };
      grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
      grid.ColumnDefinitions.Add(new ColumnDefinition { Width = Build.share() });
      Grid.SetColumn(box, 1);
      grid.Children.Add(number_place);
      grid.Children.Add(box);

      // Taken after a pause in typing, or at once when the user goes elsewhere.
      timer.Tick += (_, _) => commit();
      box.LostFocus += (_, _) => commit();
      box.TextChanged += (_, _) => user_did(() =>
      {
         if (text() != field.text)
         {
            timer.Stop();
            timer.Start();
            number_lines();
            complete(false);
         }
      });
      box.Loaded += (_, _) => follow_scrolling();

      // Before the box takes the key: the list of words wants the arrows, Enter and Tab.
      box.PreviewKeyDown += (_, e) =>
      {
         bool is_control = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control)
                                    .HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);

         if (e.Key == VirtualKey.Space && is_control)
         {
            e.Handled = true;
            complete(true);
         }
         else if (completions.take_key(e.Key))
         {
            e.Handled = true;
         }
      };
      ToolTipService.SetToolTip(box, note);
      note.IsEnabled = false;
      box.PointerMoved += (_, e) => explain(e.GetCurrentPoint(box).Position);
   }

   /// <inheritdoc/>
   public override FrameworkElement element => grid;

   private CodeField field => (CodeField)node;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      CodeField? old = before as CodeField;
      box.IsReadOnly = false;

      if (text() != field.text && !timer.IsEnabled)
      {
         box.Document.SetText(TextSetOptions.None, field.text);
         number_lines();
      }

      color();
      box.IsReadOnly = field.read_only;

      if (field.goto_line > 0 && old?.goto_request != field.goto_request)
      {
         go_to(field.goto_line, field.goto_column);
      }

      if (old is not null && old.insert_request != field.insert_request && !field.read_only)
      {
         box.Document.Selection.SetText(TextSetOptions.None, field.insert_text);
         box.Document.Selection.Collapse(false);
         box.Focus(FocusState.Programmatic);
      }
   }

   /// <summary>The editor separates lines by CR and always ends with one; the files use LF.</summary>
   private string text()
   {
      box.Document.GetText(TextGetOptions.None, out string found);
      return (found.EndsWith('\r') ? found[..^1] : found).Replace('\r', '\n');
   }

   private void commit()
   {
      timer.Stop();
      string typed = text();

      if (typed != field.text && !field.read_only)
      {
         field.commit(typed);
      }
   }

   private void number_lines()
   {
      int count = text().Count(c => c == '\n') + 1;
      numbers.Text = string.Join('\n', Enumerable.Range(1, count));

      if (box.IsLoaded)
      {
         align_numbers();
      }
   }

   private void follow_scrolling()
   {
      if (scroller is null && find_scroller(box) is ScrollViewer found)
      {
         scroller = found;
         scroller.ViewChanged += (_, _) => place_numbers();
      }

      align_numbers();
   }

   /// <summary>Gives the numbers the height the text's lines have, so that they don't drift apart in a long file.</summary>
   private void align_numbers()
   {
      string source = text();
      int lines = source.Count(c => c == '\n');
      int last = source.LastIndexOf('\n') + 1;

      if (lines > 0 && top_of(last) - top_of(0) is double height and > 0)
      {
         numbers.LineStackingStrategy = LineStackingStrategy.BlockLineHeight;
         numbers.LineHeight = height / lines;
      }

      place_numbers();
   }

   private double top_of(int position)
   {
      box.Document.GetRange(position, position).GetRect(
         PointOptions.ClientCoordinates | PointOptions.AllowOffClient, out Windows.Foundation.Rect place, out _);
      return place.Top;
   }

   private void place_numbers()
   {
      double text_top = box.BorderThickness.Top + box.Padding.Top;
      Microsoft.UI.Xaml.Controls.Canvas.SetTop(numbers, text_top - (scroller?.VerticalOffset ?? 0));
   }

   private static ScrollViewer? find_scroller(DependencyObject root)
   {
      for (int i = 0; i < Microsoft.UI.Xaml.Media.VisualTreeHelper.GetChildrenCount(root); i++)
      {
         DependencyObject child = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetChild(root, i);

         if ((child as ScrollViewer ?? find_scroller(child)) is ScrollViewer found)
         {
            return found;
         }
      }

      return null;
   }

   private void color()
   {
      box.Document.BatchDisplayUpdates();
      string source = text();
      ITextCharacterFormat plain = box.Document.GetRange(0, source.Length).CharacterFormat;
      plain.ForegroundColor = ((Microsoft.UI.Xaml.Media.SolidColorBrush)Looks.brush(TextStyle.Normal)).Color;
      plain.Underline = UnderlineType.None;

      foreach (TextSpan span in field.color(source))
      {
         ITextCharacterFormat format = box.Document.GetRange(span.start, span.start + span.length).CharacterFormat;

         if (span.kind == SpanKind.Error)
         {
            format.Underline = UnderlineType.Wave;
         }
         else
         {
            format.ForegroundColor = color_of(span.kind);
         }
      }

      box.Document.ApplyDisplayUpdates();
   }

   private Color color_of(SpanKind kind)
   {
      bool is_dark = box.ActualTheme == ElementTheme.Dark;
      return Looks.color(kind switch
      {
         SpanKind.Keyword => is_dark ? "#569cd6" : "#0000c0",
         SpanKind.Command => is_dark ? "#dcdcaa" : "#795e26",
         SpanKind.Text => is_dark ? "#ce9178" : "#a31515",
         SpanKind.Number => is_dark ? "#b5cea8" : "#098658",
         SpanKind.Comment => is_dark ? "#6a9955" : "#007000",
         _ => is_dark ? "#9cdcfe" : "#001080",
      });
   }

   private void go_to(int line, int column)
   {
      string source = text();
      int position = 0;

      for (int i = 1; i < line && position >= 0; i++)
      {
         position = source.IndexOf('\n', position) is int end and >= 0 ? end + 1 : -1;
      }

      if (position >= 0)
      {
         int end = source.IndexOf('\n', position) is int found and >= 0 ? found : source.Length;
         position = Math.Min(position + column - 1, end);
         box.Document.Selection.SetRange(position, position);
         box.Document.Selection.ScrollIntoView(PointOptions.Start);
         box.Focus(FocusState.Programmatic);
      }
   }

   /// <summary>Offers the words that may follow: always when asked for, else once a word has begun.</summary>
   private void complete(bool is_asked)
   {
      string source = text();
      int cursor = Math.Min(box.Document.Selection.StartPosition, source.Length);

      if (field.complete is null || !is_asked && (cursor < 1 || !is_word(source[cursor - 1])) ||
          field.complete(source, cursor) is not (int start, { Count: > 0 } words) ||
          !is_asked && cursor - start < LETTERS_BEFORE_WORDS)
      {
         completions.hide();
         return;
      }

      box.Document.Selection.GetRect(PointOptions.ClientCoordinates, out Windows.Foundation.Rect place, out _);
      completions.show(words, place, word =>
      {
         box.Document.GetRange(start, box.Document.Selection.StartPosition).SetText(TextSetOptions.None, word);
         box.Document.Selection.SetRange(start + word.Length, start + word.Length);
      });
   }

   private static bool is_word(char c) => char.IsLetterOrDigit(c) || c == '_';

   private void explain(Windows.Foundation.Point point)
   {
      if (field.help is null)
      {
         return;
      }

      int at = box.Document.GetRangeFromPoint(point, PointOptions.ClientCoordinates).StartPosition;

      if (at != note_place)
      {
         note_place = at;
         string? said = field.help(text(), at);
         note.Content = said;
         note.IsEnabled = said is not null;
      }
   }
}
