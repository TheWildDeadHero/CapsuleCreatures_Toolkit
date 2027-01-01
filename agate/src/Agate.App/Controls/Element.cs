using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>Anything on the screen: a window of the application's own or one of the system's controls.</summary>
internal abstract unsafe class Element
{
   private static readonly Dictionary<nint, Element> elements = [];

   private bool enabled = true;
   private PixelRect? placed;

   /// <summary>The system's handle.</summary>
   public nint handle { get; private set; }

   /// <summary>Whether it is shown (its parent may still be hidden).</summary>
   public bool is_visible { get; private set; } = true;

   /// <summary>Its text: a window's title, a button's label, what an edit box holds.</summary>
   public string text
   {
      get
      {
         int length = Win32.GetWindowTextLengthW(handle);
         char[] letters = new char[length + 1];

         fixed (char* start = letters)
         {
            return new string(start, 0, Win32.GetWindowTextW(handle, start, letters.Length));
         }
      }
      set
      {
         // Setting the same text again would flicker, and send an edit box's cursor to its start.
         if (value != text)
         {
            Win32.SetWindowTextW(handle, value);
         }
      }
   }

   /// <summary>Whether the user can use it.</summary>
   public bool is_enabled
   {
      get => enabled;
      set
      {
         if (enabled != value)
         {
            enabled = value;
            Win32.EnableWindow(handle, value ? 1 : 0);
         }
      }
   }

   /// <summary>Whether it, or something inside it, has the keyboard.</summary>
   public bool has_focus => Win32.GetFocus() is var focused and not 0 &&
                            (focused == handle || Win32.IsChild(handle, focused) != 0);

   /// <summary>The element with a handle, or null when the system made it.</summary>
   public static Element? find(nint handle) => elements.GetValueOrDefault(handle);

   /// <summary>The element a handle belongs to, also when it is a part the system made inside a control.</summary>
   public static Element? find_owner(nint handle) => find(handle) ?? find(Win32.GetParent(handle));

   /// <summary>Puts elements of the same window in front of each other, the first one in front. The Tab key goes the
   /// same way.</summary>
   public static void stack(IEnumerable<Element> front_to_back)
   {
      nint before = 0;

      foreach (Element element in front_to_back)
      {
         Win32.SetWindowPos(element.handle, before, 0, 0, 0, 0,
                            SystemCode.KEEP_SIZE | SystemCode.KEEP_PLACE | SystemCode.KEEP_INACTIVE);
         before = element.handle;
      }
   }

   /// <summary>Shows or hides it.</summary>
   public void show(bool shown)
   {
      if (is_visible != shown)
      {
         is_visible = shown;
         Win32.ShowWindow(handle, shown ? ShowMode.SHOW : ShowMode.HIDE);
      }
   }

   /// <summary>Counts how often any element was moved from one place to another.</summary>
   protected static int moves { get; private set; }

   /// <summary>Puts it somewhere in its parent.</summary>
   public void place(PixelRect at)
   {
      if (placed != at)
      {
         moves += placed is null ? 0 : 1;
         placed = at;
         move(at);
      }
   }

   /// <summary>Gives it the keyboard.</summary>
   public virtual void take_focus() => Win32.SetFocus(handle);

   /// <summary>Takes it off the screen for good, if that hasn't happened yet.</summary>
   public void destroy()
   {
      if (find(handle) == this)
      {
         // The keyboard stays in the window.
         if (has_focus)
         {
            Win32.SetFocus(Win32.GetParent(handle));
         }

         Win32.DestroyWindow(handle);
         forget();
      }
   }

   /// <summary>Handles a key before anything else sees it.</summary>
   /// <returns>Whether the key is used up.</returns>
   public virtual bool press_key(int key) => false;

   /// <summary>Hears of the mouse over it or a part of it, before the control itself.</summary>
   public virtual void see_mouse(in Message message)
   {
   }

   /// <summary>Moves it, now that its place changed.</summary>
   protected virtual void move(PixelRect at) => Win32.MoveWindow(handle, at.x, at.y, at.w, at.h, 1);

   /// <summary>Sends it a message.</summary>
   protected nint send(uint message, nint w = 0, nint l = 0) => Win32.SendMessageW(handle, message, w, l);

   /// <summary>Remembers the handle the system gave.</summary>
   protected void adopt(nint given)
   {
      handle = given;
      elements[given] = this;
   }

   /// <summary>Forgets the handle once the system destroyed it.</summary>
   protected void forget() => elements.Remove(handle);

   /// <summary>Forgets every element inside this one.</summary>
   protected void forget_children()
   {
      foreach (nint child in elements.Keys.Where(h => h != handle && Win32.IsChild(handle, h) != 0).ToList())
      {
         elements.Remove(child);
      }
   }
}
