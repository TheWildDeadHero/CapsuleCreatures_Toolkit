using Jade.App.Controls;
using Jade.App.Panels;
using Jade.Core.Pages;
using Jade.Core.Pages.Native;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jade.App.Views;

/// <summary>The Python editor's layout: a menu bar, the list of pages with their tabs, and the status bar.</summary>
internal sealed class PythonLayout : IStudioLayout
{
   private readonly StudioMenuBar menus;
   private readonly TextBlock status = new() { TextTrimming = TextTrimming.CharacterEllipsis };
   private readonly Grid root;
   private readonly Action<StudioView> choose;

   /// <summary>Creates it.</summary>
   /// <param name="studio">The Studio.</param>
   /// <param name="choose">Changes the view.</param>
   public PythonLayout(Studio studio, Action<StudioView> choose)
   {
      this.choose = choose;
      menus = new StudioMenuBar(() => studio.menus);
      status.Margin = new Thickness(Build.MARGIN, 0, Build.MARGIN, Build.SPACING);
      root = Build.rows((menus.bar, GridLength.Auto), (new PanelView(studio), Build.share()),
                        (status, GridLength.Auto));
   }

   /// <inheritdoc/>
   public FrameworkElement element => root;

   /// <inheritdoc/>
   public UIElement? title_bar => null;

   /// <inheritdoc/>
   public void refresh() => menus.refresh();

   /// <inheritdoc/>
   public void show_status(string message) => status.Text = message;

   /// <inheritdoc/>
   public void show_settings() => _ = ask();

   /// <inheritdoc/>
   public void leave()
   {
   }

   private async Task ask()
   {
      ViewChoice choice = new(View.current);

      if (await new Dialogs(root).accept("Layout", choice, "Use it") && choice.chosen != View.current)
      {
         choose(choice.chosen);
      }
   }
}
