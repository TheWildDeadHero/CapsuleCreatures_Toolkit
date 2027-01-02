using Jade.App.Controls;
using Jade.Core.Pages.Native;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using XamlButton = Microsoft.UI.Xaml.Controls.Button;

namespace Jade.App.Views;

/// <summary>What the first start shows before anything else: the choice of the view.</summary>
internal sealed partial class WelcomePage : UserControl
{
   private const double PART_SPACING = 24;

   /// <summary>Creates it.</summary>
   /// <param name="done">Called with the chosen view.</param>
   public WelcomePage(Action<StudioView> done)
   {
      ViewChoice choice = new(StudioView.Native);
      XamlButton next = new()
      {
         Content = "Continue", Style = (Style)Application.Current.Resources["AccentButtonStyle"],
         HorizontalAlignment = HorizontalAlignment.Right,
      };
      next.Click += (_, _) => done(choice.chosen);

      StackPanel page = Build.column(
         new TextBlock
         {
            Text = "Choose a layout", Style = (Style)Application.Current.Resources["TitleTextBlockStyle"],
         },
         Build.text("How should CapsuleCreatures Studio look and work? You can change this later in Settings."),
         choice, next);
      page.Spacing = PART_SPACING;
      page.Padding = new Thickness(PART_SPACING);
      page.HorizontalAlignment = HorizontalAlignment.Center;
      page.VerticalAlignment = VerticalAlignment.Center;
      Content = new ScrollViewer { Content = page };
      Loaded += (_, _) => next.Focus(FocusState.Programmatic);
   }
}
