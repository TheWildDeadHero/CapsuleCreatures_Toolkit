using Agate.App.Controls;
using Agate.App.Native;
using Agate.App.Panels;
using Agate.Painting;
using Jade.Core.Pages;

namespace Agate.App;

/// <summary>The Studio window: the menu bar, the Studio and the status bar.</summary>
internal sealed unsafe class MainWindow : Window
{
   /// <summary>Size the window opens at, where the screen has room for it.</summary>
   private const int START_WIDTH = 1280;
   private const int START_HEIGHT = 860;

   /// <summary>Smallest size at which the tools, both panes and a useful part of the map fit.</summary>
   private const int SMALLEST_WIDTH = 780;
   private const int SMALLEST_HEIGHT = 540;

   private const int STATUS_HEIGHT = 22;

   private readonly Studio studio;
   private readonly StudioMenuBar menus;
   private readonly PanelView view;
   private readonly StatusBar status;

   /// <summary>Set while the question about unsaved changes is asked.</summary>
   private bool is_closing;

   /// <summary>Creates the window, not shown yet.</summary>
   public MainWindow(Studio studio) : base(null, Studio.NAME, WindowStyle.OVERLAPPED | WindowStyle.CLIP_CHILDREN,
                                           WindowStyle.EX_CONTROL_PARENT, starting_place())
   {
      current = this;
      MessageLoop.start(this);
      this.studio = studio;
      studio.host = new WindowHost();
      menus = new StudioMenuBar(this, () => studio.menus);
      status = new StatusBar(this);
      view = new PanelView(this, studio);
      studio.changed += refresh;
      studio.status += message => status.text = message;
      studio.quit_asked += () => Win32.PostMessageW(handle, WindowMessage.CLOSE, 0, 0);
      refresh();
      finish_building();
   }

   /// <summary>The application's window.</summary>
   public static MainWindow? current { get; private set; }

   /// <summary>Opens a game (reference/project.json) or a world (world.json).</summary>
   public void open(string path) => _ = studio.open(path);

   /// <summary>Passes a message on.</summary>
   public void dispatch(Message message) => MessageLoop.dispatch(message, handle, menus.shortcuts);

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      view.place(new PixelRect(0, 0, w, Math.Max(0, h - STATUS_HEIGHT)).grown(-Metrics.SPACING));
      status.place(new PixelRect(0, h - STATUS_HEIGHT, w, STATUS_HEIGHT));
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.RUN_WORK:
            MessageLoop.run_work();
            return 0;

         case WindowMessage.COMMAND when Menu.run(low(w)):
            return 0;

         case WindowMessage.GET_SIZE_LIMITS:
            ((SizeLimits*)l)->smallest_track = new Point { x = SMALLEST_WIDTH, y = SMALLEST_HEIGHT };
            return 0;

         case WindowMessage.CLOSE:
            close();
            return 0;

         case WindowMessage.QUERY_END_SESSION:
            return settle_changes() ? 1 : 0;

         case WindowMessage.DESTROY:
            studio.stop();
            Win32.PostQuitMessage(0);
            return 0;

         default:
            return null;
      }
   }

   private static PixelRect starting_place()
   {
      PixelRect free = Screen.work_area;
      int w = Math.Min(START_WIDTH, free.w);
      int h = Math.Min(START_HEIGHT, free.h);

      // Centred in the screen's free area.
      return new PixelRect(free.x + (free.w - w) / 2, free.y + (free.h - h) / 2, w, h);
   }

   private void refresh()
   {
      text = studio.title;
      menus.refresh();
   }

   /// <summary>Asks about unsaved changes.</summary>
   /// <returns>Whether to go on.</returns>
   private bool settle_changes()
   {
      // What is being typed counts too.
      take_focus();

      // The dialogs answer at once, so the task has ended when it is here.
      return studio.settle_changes() is { IsCompletedSuccessfully: true, Result: true };
   }

   private void close()
   {
      if (is_closing)
      {
         return;
      }

      is_closing = true;

      if (settle_changes())
      {
         Win32.DestroyWindow(handle);
      }

      is_closing = false;
   }

   /// <summary>The line at the bottom.</summary>
   private sealed class StatusBar(Element parent) : SystemControl(parent, "msctls_statusbar32", "", 0)
   {
   }
}
