using Agate.App.Controls;
using Agate.App.Panels;
using Agate.Painting;
using Jade.Core.Pages;

namespace Agate.App.Views;

/// <summary>The Python editor's layout: the list of pages with their tabs, and the status bar.</summary>
internal sealed class PythonLayout : StudioLayout
{
   private readonly Studio studio;
   private readonly PanelView view;
   private readonly StatusBar status;

   /// <summary>Creates it.</summary>
   public PythonLayout(Element parent, Studio studio) : base(parent)
   {
      this.studio = studio;
      status = new StatusBar(this);
      view = new PanelView(this, studio);
   }

   /// <inheritdoc/>
   public override IReadOnlyList<Jade.Core.Panels.Menu> menus => studio.menus;

   /// <inheritdoc/>
   public override void refresh() => tell_menus();

   /// <inheritdoc/>
   public override void show_status(string message) => status.text = message;

   /// <inheritdoc/>
   public override void leave() => view.let_go();

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      view.place(new PixelRect(0, 0, w, Math.Max(0, h - StatusBar.HEIGHT)).grown(-Metrics.SPACING));
      status.place(new PixelRect(0, h - StatusBar.HEIGHT, w, StatusBar.HEIGHT));
   }
}
