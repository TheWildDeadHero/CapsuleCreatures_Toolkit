using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>A dialog with a text, perhaps something below it, a button that goes ahead and Cancel.</summary>
internal sealed unsafe class DialogWindow : Window, IDisposable
{
   private const int LEAST_BUTTON_WIDTH = 80;
   private const int BUTTON_PADDING = 24;

   private readonly DialogWindow? dialog_below = open_dialog;
   private readonly nint owner;
   private readonly int width;
   private readonly int text_height;
   private readonly int button_width;
   private readonly Label label;
   private readonly Button ok;
   private readonly Button cancel;
   private Element? content;
   private int content_height;
   private bool? answer;

   /// <summary>Creates the dialog in the middle of its owner, not shown yet.</summary>
   /// <param name="owner">The window it lies over, which waits for it; 0: there is none yet.</param>
   /// <param name="title">Its title.</param>
   /// <param name="width">Its width inside the frame.</param>
   /// <param name="text">The question; may be empty.</param>
   /// <param name="action">The label of the button that goes ahead.</param>
   /// <param name="refusal">The label of the other one.</param>
   public DialogWindow(nint owner, string title, int width, string text, string action = "OK",
                       string refusal = "Cancel") : base(
      find(owner), title, WindowStyle.DIALOG | WindowStyle.CLIP_CHILDREN,
      WindowStyle.EX_DIALOG_FRAME | WindowStyle.EX_CONTROL_PARENT, default)
   {
      this.owner = owner;
      this.width = width;
      text_height = text.Length > 0
         ? Fonts.measure(text, FontKind.Plain, width - Metrics.MARGIN - Metrics.MARGIN).h + Metrics.SPACING
         : 0;
      button_width = Math.Max(LEAST_BUTTON_WIDTH, Fonts.measure(action).w + BUTTON_PADDING);
      label = new Label(this, text, true);
      ok = new Button(this, Menu.plain(action), accept, ButtonCode.STYLE_DEFAULT, DialogCode.OK);
      cancel = new Button(this, refusal, refuse, 0, DialogCode.CANCEL);
      open_dialog = this;
      resize(0);
      finish_building();
   }

   /// <summary>The dialog opened last, or null.</summary>
   public static DialogWindow? open_dialog { get; private set; }

   /// <summary>Whether the button that goes ahead can be pressed.</summary>
   public bool can_accept
   {
      set => ok.is_enabled = value;
   }

   /// <summary>Sets what is below the text, which was created with the dialog as its parent.</summary>
   public void set_content(Element element, int height)
   {
      content = element;
      stack([element, ok, cancel]);
      resize(height);
   }

   /// <summary>Gives what is below the text another height, as far as the screen has room.</summary>
   public void resize(int height)
   {
      if (height == content_height && height > 0)
      {
         return;
      }

      content_height = height;
      PixelRect at = place_over(owner);
      Win32.MoveWindow(handle, at.x, at.y, at.w, at.h, 1);
      (int w, int h) = inner_size;
      arrange(w, h);

      // ReactOS moves what was drawn, but leaves out the lower edge and what changed meanwhile.
      Win32.RedrawWindow(handle, null, 0, RedrawCode.EVERYTHING);
   }

   /// <summary>Closes the dialog as Cancel does.</summary>
   public void refuse() => answer = false;

   /// <summary>Closes the dialog as the button that goes ahead does, if it can be pressed.</summary>
   public void go_ahead()
   {
      if (ok.is_enabled)
      {
         accept();
      }
   }

   /// <summary>Shows the dialog until the user answers.</summary>
   /// <returns>Whether to go ahead.</returns>
   public bool run()
   {
      using KeyboardPlace keyboard = KeyboardPlace.keep();
      Win32.EnableWindow(owner, 0);
      Win32.ShowWindow(handle, ShowMode.SHOW);
      (content ?? ok).take_focus();

      while (answer is null && Win32.GetMessageW(out Message message, 0, 0, 0) > 0)
      {
         MessageLoop.dispatch(message, handle);
      }

      // Before the dialog goes: otherwise another program's window would come to the front.
      Win32.EnableWindow(owner, 1);
      Win32.SetForegroundWindow(owner);
      Win32.ShowWindow(handle, ShowMode.HIDE);
      return answer == true;
   }

   /// <inheritdoc/>
   public void Dispose()
   {
      open_dialog = dialog_below;
      destroy();
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new PixelRect(0, 0, w, h).grown(-Metrics.MARGIN);
      PixelRect buttons = Metrics.take_bottom(ref space);
      cancel.place(buttons with { x = buttons.right - LEAST_BUTTON_WIDTH, w = LEAST_BUTTON_WIDTH });
      ok.place(buttons with
      {
         x = buttons.right - LEAST_BUTTON_WIDTH - Metrics.SPACING - button_width, w = button_width,
      });

      if (text_height > 0)
      {
         label.place(Metrics.take_top(ref space, text_height - Metrics.SPACING));
      }

      content?.place(space);
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.CLOSE:
            answer = false;
            return 0;

         // Enter and Escape while no button of the dialog has the keyboard.
         case WindowMessage.COMMAND when l == 0 && low(w) == DialogCode.OK && ok.is_enabled:
            accept();
            return 0;

         case WindowMessage.COMMAND when l == 0 && low(w) == DialogCode.CANCEL:
            answer = false;
            return 0;

         default:
            return null;
      }
   }

   private void accept()
   {
      // What is being typed counts, and may make the form unacceptable.
      ok.take_focus();
      MessageLoop.run_work();

      if (ok.is_enabled)
      {
         answer = true;
      }
   }

   private PixelRect place_over(nint window)
   {
      int below_text = content_height > 0 ? content_height + Metrics.SPACING : 0;
      Rect inside = new()
      {
         right = width, bottom = Metrics.MARGIN + text_height + below_text + Metrics.ROW + Metrics.MARGIN,
      };
      Win32.AdjustWindowRectEx(ref inside, WindowStyle.DIALOG, 0, WindowStyle.EX_DIALOG_FRAME);
      PixelRect free = Screen.work_area;

      if (Win32.GetWindowRect(window, out Rect around) == 0)
      {
         around = new Rect { left = free.x, top = free.y, right = free.right, bottom = free.bottom };
      }

      int w = Math.Min(inside.right - inside.left, free.w);
      int h = Math.Min(inside.bottom - inside.top, free.h);

      // In the middle of the window below it, but wholly on the screen.
      return new PixelRect(Math.Clamp((around.left + around.right - w) / 2, free.x, free.right - w),
                           Math.Clamp((around.top + around.bottom - h) / 2, free.y, free.bottom - h), w, h);
   }
}

/// <summary>The screen.</summary>
internal static unsafe class Screen
{
   /// <summary>Its part that no bar of the system covers.</summary>
   public static PixelRect work_area
   {
      get
      {
         Rect free;
         Win32.SystemParametersInfoW(SystemCode.GET_WORK_AREA, 0, &free, 0);
         return new PixelRect(free.left, free.top, free.right - free.left, free.bottom - free.top);
      }
   }
}
