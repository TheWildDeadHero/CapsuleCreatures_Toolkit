using Jade.App.Controls;
using Jade.App.Panels;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Button = Microsoft.UI.Xaml.Controls.Button;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jade.App.Native;

/// <summary>A pane beside a page: a card with a title and a button that closes it.</summary>
internal sealed partial class PaneCard : UserControl
{
   private const double CORNER = 8;
   private const double LINE = 1;

   private readonly TextBlock heading = Build.heading("");
   private readonly ContentControl place = new()
   {
      HorizontalContentAlignment = HorizontalAlignment.Stretch,
      VerticalContentAlignment = VerticalAlignment.Stretch,
   };
   private readonly ShownChildren inside = new();

   /// <summary>Creates it.</summary>
   /// <param name="close">Closes the pane.</param>
   public PaneCard(Action close)
   {
      heading.VerticalAlignment = VerticalAlignment.Center;
      heading.TextTrimming = TextTrimming.CharacterEllipsis;
      Button closer = Icons.button(Icons.CLOSE, "Close this pane (View > Panes brings it back)", close);
      closer.Content = Icons.icon(Icons.CLOSE, true);
      Grid.SetColumn(closer, 1);
      Grid top = new();
      top.ColumnDefinitions.Add(new ColumnDefinition { Width = Build.share() });
      top.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
      top.Children.Add(heading);
      top.Children.Add(closer);
      Content = around(Build.rows((top, GridLength.Auto), (place, Build.share())));
   }

   /// <summary>A card around something.</summary>
   public static Border around(UIElement content)
   {
      return new Border
      {
         Child = content, Padding = new Thickness(Build.MARGIN), CornerRadius = new CornerRadius(CORNER),
         BorderThickness = new Thickness(LINE),
         BorderBrush = (Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"],
         Background = (Brush)Application.Current.Resources["CardBackgroundFillColorDefaultBrush"],
      };
   }

   /// <summary>Lets go of what is shown.</summary>
   public void empty() => place.Content = null;

   /// <summary>Shows a pane of a page.</summary>
   public void show(PagePane pane)
   {
      heading.Text = pane.title;
      (IReadOnlyList<Shown> controls, bool is_new) = inside.update((Node[])[pane.content]);

      if (is_new)
      {
         place.Content = controls[0].element;
      }
   }

   /// <summary>Shows a control the application draws itself.</summary>
   public void show(string title, FrameworkElement content)
   {
      heading.Text = title;

      if (!ReferenceEquals(place.Content, content))
      {
         place.Content = content;
      }
   }
}
