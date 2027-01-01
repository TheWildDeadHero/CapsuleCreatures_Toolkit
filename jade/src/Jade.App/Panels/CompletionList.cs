using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Windows.Foundation;
using Windows.System;

namespace Jade.App.Panels;

/// <summary>The words offered under the cursor of a code field, which keeps the focus.</summary>
internal sealed class CompletionList
{
   private const double HEIGHT = 260;
   private const double WIDTH = 240;

   private readonly FrameworkElement owner;
   private readonly ListView list = new()
   {
      MaxHeight = HEIGHT, Width = WIDTH, SelectionMode = ListViewSelectionMode.Single, IsItemClickEnabled = true,
      IsTabStop = false, AllowFocusOnInteraction = false,
   };

   private readonly Popup popup;
   private Action<string>? choose;

   /// <summary>Makes a hidden list.</summary>
   /// <param name="owner">The field it belongs to.</param>
   public CompletionList(FrameworkElement owner)
   {
      this.owner = owner;
      popup = new Popup
      {
         Child = new Border
         {
            Child = list, CornerRadius = new CornerRadius(4), BorderThickness = new Thickness(1),
            Background = (Microsoft.UI.Xaml.Media.Brush)Application.Current
               .Resources["SolidBackgroundFillColorBaseBrush"],
            BorderBrush = (Microsoft.UI.Xaml.Media.Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"],
         },
      };
      list.ItemClick += (_, e) => take((string)e.ClickedItem);
      owner.LostFocus += (_, _) => hide();
   }

   /// <summary>Shows words.</summary>
   /// <param name="words">The words.</param>
   /// <param name="place">Where the cursor is in the field.</param>
   /// <param name="take">Called with the one chosen.</param>
   public void show(IReadOnlyList<string> words, Rect place, Action<string> take)
   {
      choose = take;
      list.ItemsSource = words;
      list.SelectedIndex = 0;
      Point corner = owner.TransformToVisual(null).TransformPoint(new Point(place.Left, place.Bottom));
      popup.XamlRoot = owner.XamlRoot;
      popup.HorizontalOffset = corner.X;
      popup.VerticalOffset = corner.Y;
      popup.IsOpen = true;
   }

   /// <summary>Hides the list.</summary>
   public void hide() => popup.IsOpen = false;

   /// <summary>Lets the list have a key.</summary>
   /// <param name="key">The key.</param>
   /// <returns>Whether it used it.</returns>
   public bool take_key(VirtualKey key)
   {
      if (!popup.IsOpen)
      {
         return false;
      }

      switch (key)
      {
         case VirtualKey.Up or VirtualKey.Down:
            int step = key == VirtualKey.Up ? -1 : 1;
            list.SelectedIndex = Math.Clamp(list.SelectedIndex + step, 0, list.Items.Count - 1);
            list.ScrollIntoView(list.SelectedItem);
            return true;

         case VirtualKey.Enter or VirtualKey.Tab:
            take((string)list.SelectedItem);
            return true;

         case VirtualKey.Escape:
            hide();
            return true;

         default:
            return false;
      }
   }

   private void take(string word)
   {
      hide();
      choose?.Invoke(word);
   }
}
