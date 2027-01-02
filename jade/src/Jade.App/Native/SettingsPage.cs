using Jade.App.Controls;
using Jade.App.Views;
using Jade.Core.Pages.Native;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jade.App.Native;

/// <summary>The settings: how the window looks and works.</summary>
internal sealed partial class SettingsPage : UserControl
{
   private const double EDGE = 16;

   /// <summary>Creates it.</summary>
   /// <param name="choose">Changes the view.</param>
   public SettingsPage(Action<StudioView> choose)
   {
      ViewChoice choice = new(View.current);

      // The change replaces this page, so the click ends first.
      choice.changed += () => DispatcherQueue.TryEnqueue(() => choose(choice.chosen));
      StackPanel page = Build.column(
         new TextBlock
         {
            Text = "Settings", Style = (Style)Application.Current.Resources["SubtitleTextBlockStyle"],
         },
         PaneCard.around(Build.column(
            Build.heading("Layout"),
            Build.text("The window changes at once. What is open stays open, with its unsaved changes."),
            choice)));
      page.Padding = new Thickness(EDGE);
      Content = new ScrollViewer { Content = page };
   }
}
