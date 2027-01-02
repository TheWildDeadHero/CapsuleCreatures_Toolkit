using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Pages;
using Jade.Core.Pages.Native;

namespace Agate.App.Views;

/// <summary>The two views to choose from, each with a small drawing of its window.</summary>
internal sealed class ViewChoice : Window
{
   private const int WIDTH = 440;
   private const int COLUMN = (WIDTH - Metrics.MARGIN - Metrics.MARGIN - GAP) / 2;
   private const int GAP = 16;
   private const int DRAWING_HEIGHT = 120;

   private readonly List<Card> cards = [];

   private ViewChoice(DialogWindow parent, StudioView start) : base(parent)
   {
      chosen = start;
      cards.Add(new Card(this, StudioView.Native, "Windows",
                         "Like other Windows programs: a toolbar, a tree of all pages, panes that can be closed, and " +
                         "what changes a list on its right-click menu and on keys.", draw_native));
      cards.Add(new Card(this, StudioView.Python, "Python editor",
                         "The layout of the Python version: the pages on the left, their parts in tabs, and the " +
                         "buttons below each list.", draw_python));
      stack([.. cards.Select(card => card.button), .. cards.Select(card => card.drawing),
             .. cards.Select(card => card.remark)]);
      choose(start);
   }

   /// <summary>The chosen view.</summary>
   private StudioView chosen;

   /// <summary>Asks for the view before the first use.</summary>
   /// <returns>Whether the program goes on.</returns>
   public static bool ask_first(UserSettings settings)
   {
      if (ask(0, $"Welcome to {Studio.NAME}", "How should the program look and work? You can change this later " +
                 "in the options (Ctrl+,).", StudioView.Native, "Start", "Exit") is not StudioView wanted)
      {
         return false;
      }

      StudioViews.choose(settings, View.APPLICATION, wanted);
      return true;
   }

   /// <summary>Asks for another view; null when cancelled.</summary>
   public static StudioView? ask_again()
   {
      return ask(Dialogs.top_window, "Options", "Layout of the window. What is open stays open, with its unsaved " +
                 "changes.", View.current, "OK", "Cancel");
   }

   /// <inheritdoc/>
   public override void take_focus() => cards.Find(card => card.view == chosen)!.button.take_focus();

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new(0, 0, COLUMN, h);

      foreach (Card card in cards)
      {
         PixelRect rest = space;
         card.drawing.place(Metrics.take_top(ref rest, DRAWING_HEIGHT));
         card.button.place(Metrics.take_top(ref rest));
         card.remark.place(rest);
         space = space with { x = space.right + GAP };
      }
   }

   private static StudioView? ask(nint owner, string title, string question, StudioView start, string action,
                                  string refusal)
   {
      using DialogWindow dialog = new(owner, title, WIDTH, question, action, refusal);
      ViewChoice choice = new(dialog, start);
      dialog.set_content(choice, choice.height);
      return dialog.run() ? choice.chosen : null;
   }

   private int height => DRAWING_HEIGHT + Metrics.SPACING + Metrics.ROW + Metrics.SPACING +
                         cards.Max(card => Fonts.measure(card.remark.text, FontKind.Plain, COLUMN).h);

   private void choose(StudioView view)
   {
      chosen = view;
      cards.ForEach(card => card.button.is_checked = card.view == view);
   }

   // -- the drawings ----------------------------------------------------------------------------------------------

   private static readonly Rgba edge = new(128, 128, 128);
   private static readonly Rgba face = new(236, 233, 216);
   private static readonly Rgba title = new(38, 88, 190);
   private static readonly Rgba paper = new(255, 255, 255);
   private static readonly Rgba line = new(170, 170, 170);

   private const int EDGE = 6;
   private const int TITLE = 9;
   private const int BAR = 10;
   private const int SPACE = 3;
   private const int LINE = 3;
   private const int LINE_STEP = 8;

   /// <summary>A window with its title.</summary>
   /// <returns>The room inside.</returns>
   private static PixelRect draw_window(PixelSurface surface)
   {
      PixelRect window = new PixelRect(0, 0, COLUMN, DRAWING_HEIGHT).grown(-EDGE);
      surface.fill(window, face);
      surface.fill(window with { h = TITLE }, title);
      surface.frame(window, edge);
      return new PixelRect(window.x, window.y + TITLE, window.w, window.h - TITLE).grown(-SPACE);
   }

   private static void draw_lines(PixelSurface surface, PixelRect place, int count, int marked, int indent)
   {
      surface.fill(place, paper);
      surface.frame(place, edge);

      for (int i = 0; i < count; i++)
      {
         int left = place.x + SPACE + SPACE + (i % 3 == 0 ? 0 : indent);
         int top = place.y + SPACE + SPACE + i * LINE_STEP;
         surface.fill(new PixelRect(left, top, place.right - left - LINE_STEP, LINE),
                      i == marked ? title : line);
      }
   }

   private static void draw_sheet(PixelSurface surface, PixelRect place)
   {
      surface.fill(place, paper);
      surface.frame(place, edge);
   }

   private static void draw_native(PixelSurface surface)
   {
      const int BUTTONS = 9;
      const int TREE = 46;
      const int PANE = 40;
      PixelRect inside = draw_window(surface);

      for (int i = 0; i < BUTTONS; i++)
      {
         surface.fill(new PixelRect(inside.x + i * BAR, inside.y, BAR - SPACE, BAR - SPACE), i % 2 == 0 ? title : line);
      }

      inside = inside with { y = inside.y + BAR, h = inside.h - BAR };
      const int ENTRIES = 9;
      draw_lines(surface, inside with { w = TREE }, ENTRIES, 1, LINE_STEP);
      draw_sheet(surface, inside with { x = inside.x + TREE + SPACE, w = inside.w - TREE - PANE - SPACE - SPACE });
      const int HALF = 2;
      PixelRect pane = inside with { x = inside.right - PANE, w = PANE, h = (inside.h - SPACE) / HALF };
      draw_lines(surface, pane, HALF + 1, -1, 0);
      draw_lines(surface, pane with { y = pane.bottom + SPACE }, HALF + 1, -1, 0);
   }

   private static void draw_python(PixelSurface surface)
   {
      const int LIST = 32;
      const int TABS = 4;
      const int TAB = 28;
      const int ENTRIES = 4;
      const int BUTTONS = 2;
      PixelRect inside = draw_window(surface);
      draw_lines(surface, inside with { w = LIST }, ENTRIES, 0, 0);
      PixelRect page = new(inside.x + LIST + SPACE, inside.y + BAR, inside.w - LIST - SPACE, inside.h - BAR);

      for (int i = 0; i < TABS; i++)
      {
         PixelRect tab = new(page.x + i * TAB, inside.y, TAB, BAR + 1);
         surface.fill(tab, i == 0 ? paper : face);
         surface.frame(tab, edge);
      }

      draw_sheet(surface, page);
      PixelRect list = page.grown(-SPACE);
      draw_lines(surface, list with { w = TAB + TAB, h = list.h - BAR }, ENTRIES + 1, 1, 0);

      for (int i = 0; i < BUTTONS; i++)
      {
         surface.fill(new PixelRect(list.x + i * TAB, list.bottom - BAR + SPACE, TAB - SPACE, BAR - SPACE), line);
      }
   }

   /// <summary>One of the views.</summary>
   private sealed class Card
   {
      public Card(ViewChoice parent, StudioView view, string title, string description, Action<PixelSurface> draw)
      {
         this.view = view;
         button = new RadioButton(parent, title, () => parent.choose(view), parent.cards.Count == 0);
         drawing = new Drawing(parent, draw, () =>
         {
            parent.choose(view);
            button.take_focus();
         });
         remark = new Label(parent, description, true);
      }

      public StudioView view { get; }
      public RadioButton button { get; }
      public Drawing drawing { get; }
      public Label remark { get; }
   }

   /// <summary>A drawing that is clicked like the button below it.</summary>
   private sealed class Drawing(Element parent, Action<PixelSurface> draw, Action click) : Window(parent)
   {
      /// <inheritdoc/>
      protected override nint? on_message(uint message, nint w, nint l)
      {
         switch (message)
         {
            case WindowMessage.ERASE_BACKGROUND:
               return 1;

            case WindowMessage.PAINT:
               PaintedPart.show(handle, (0, 0), surface =>
               {
                  Rgba behind = Dialogs.from_system(Win32.GetSysColor(SystemCode.COLOR_FACE));
                  surface.fill(surface.part, behind);
                  draw(surface);
                  return [];
               });
               return 0;

            case WindowMessage.LEFT_DOWN:
               click();
               return 0;

            default:
               return null;
         }
      }
   }
}
