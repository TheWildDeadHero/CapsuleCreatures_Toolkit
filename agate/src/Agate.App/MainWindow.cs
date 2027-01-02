using Agate.App.Classic;
using Agate.App.Controls;
using Agate.App.Native;
using Agate.App.Panels;
using Agate.App.Views;
using Agate.Painting;
using Jade.Core.Pages;
using Jade.Core.Pages.Native;

namespace Agate.App;

/// <summary>The Studio window: the menu bar, and the Studio in the view the user chose.</summary>
internal sealed unsafe class MainWindow : Window
{
   /// <summary>Size the window opens at, where the screen has room for it.</summary>
   private const int START_WIDTH = 1280;
   private const int START_HEIGHT = 860;

   /// <summary>Smallest size at which the tools, both panes and a useful part of the map fit.</summary>
   private const int SMALLEST_WIDTH = 780;
   private const int SMALLEST_HEIGHT = 540;

   private readonly Studio studio;
   private readonly StudioMenuBar menus;
   private StudioLayout layout;
   private string last_message = "";
   private nint message_timer;

   /// <summary>What had the keyboard when another window came to the front.</summary>
   private KeyboardPlace left_keyboard;

   /// <summary>How long a message stays in the status bar, as in the Python editor.</summary>
   private static readonly TimeSpan message_time = TimeSpan.FromSeconds(6);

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
      studio.settings_asked += ask_settings;
      layout = make_layout(StudioViews.chosen(studio.settings, View.APPLICATION) ?? StudioView.Native);
      menus = new StudioMenuBar(this, () => layout.menus);
      studio.changed += refresh;
      studio.status += show_message;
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
      layout.place(new PixelRect(0, 0, w, h));
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.RUN_WORK:
            MessageLoop.run_work();
            return 0;

         case WindowMessage.ACTIVATE when low(w) == 0:
            // A dialog that took the keyboard already gives it back itself.
            left_keyboard = Win32.GetFocus() == 0 ? left_keyboard : KeyboardPlace.keep();
            return null;

         // Left to the system, the window itself would have the keyboard, and not the control.
         case WindowMessage.ACTIVATE when high(w) == 0 && left_keyboard.can_return:
            left_keyboard.Dispose();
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
            layout.leave();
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
      layout.refresh();
   }

   private void show_message(string message)
   {
      MessageLoop.stop_timer(message_timer);
      last_message = message;
      layout.show_status(message);

      if (message.Length > 0)
      {
         message_timer = MessageLoop.start_timer(message_time, () => show_message(""));
      }
   }

   private StudioLayout make_layout(StudioView wanted)
   {
      View.current = wanted;
      StudioLayout made = wanted == StudioView.Native
         ? new ClassicLayout(this, studio)
         : new PythonLayout(this, studio);
      made.menus_changed += () => menus.refresh();
      return made;
   }

   private void ask_settings()
   {
      if (ViewChoice.ask_again() is StudioView wanted && wanted != View.current)
      {
         StudioViews.choose(studio.settings, View.APPLICATION, wanted);

         // The menu that led here belongs to the layout that goes.
         MessageLoop.later(() => show_view(wanted));
      }
   }

   /// <summary>Shows another view. What is open stays as it is.</summary>
   private void show_view(StudioView wanted)
   {
      // What is being typed counts.
      take_focus();
      layout.leave();
      layout.destroy();
      layout = make_layout(wanted);
      (int w, int h) = inner_size;
      arrange(w, h);
      refresh();
      layout.show_status(last_message);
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
}
