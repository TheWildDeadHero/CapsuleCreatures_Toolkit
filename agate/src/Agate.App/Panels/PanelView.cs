using Agate.App.Controls;
using Agate.App.Native;
using Agate.App.Views;
using Agate.Painting;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;

namespace Agate.App.Panels;

/// <summary>Shows a panel, and again after each of its changes. Where there is too little room, it scrolls.</summary>
internal sealed class PanelView : Window
{
   private readonly Panel panel;
   private readonly PanelView? outer;
   private readonly Action? catch_up;
   private readonly bool is_arranged;
   private readonly ScrollPane pane;
   private Shown? shown;
   private bool is_waiting;
   private bool is_gone;
   private bool is_showing;
   private bool is_frozen;
   private bool has_new_controls;

   /// <summary>Creates the view.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="panel">The panel.</param>
   /// <param name="outer">The view this one is part of, or null.</param>
   /// <param name="catch_up">Called before changes are shown at once, where the panel shows a part of another one: it
   /// tells this one what changed there.</param>
   /// <param name="is_arranged">Whether the panel's lists have their actions already.</param>
   public PanelView(Element parent, Panel panel, PanelView? outer = null, Action? catch_up = null,
                    bool is_arranged = false) : base(parent)
   {
      this.catch_up = catch_up;
      this.is_arranged = is_arranged || !View.is_native;
      this.panel = panel;
      this.outer = outer;
      pane = new ScrollPane(this);
      tips = new Tips(pane.inside);
      pane.fill(w => (w, shown?.least_height(w) ?? 0), at => shown?.arrange(at));
      panel.changed += show_later;
      show_panel();
   }

   /// <summary>The tips of the panel's controls.</summary>
   public Tips tips { get; }

   /// <summary>The width the panel wants.</summary>
   public int wanted_width => shown?.wanted_width ?? 0;

   /// <summary>The height the panel wants at a width.</summary>
   public int wanted_height(int w) => shown?.wanted_height(w) ?? 0;

   /// <summary>Raised after the panel was shown again: it may want another size.</summary>
   public event Action? updated;

   /// <summary>Shows the panel again soon: several changes in a row are shown once.</summary>
   public void show_later()
   {
      if (!is_waiting)
      {
         is_waiting = true;
         MessageLoop.later(show_waiting);
      }
   }

   /// <summary>Shows the changes that wait, if there are any, also those of the panel this one shows a part of.
   /// </summary>
   public void show_now()
   {
      catch_up?.Invoke();
      show_waiting();
   }

   /// <summary>Shows the changes of this panel that wait, if there are any.</summary>
   public void show_waiting()
   {
      // A control that goes may still hand in what was typed, in the middle of showing: that is shown after it.
      if (is_waiting && !is_gone && !is_showing)
      {
         show_panel();
      }
   }

   /// <summary>Stops following the panel, which may live longer than the view.</summary>
   public void let_go()
   {
      is_gone = true;
      panel.changed -= show_later;
      shown?.remove();
      shown = null;
   }

   /// <summary>Remembers that there are controls which are not in the order of reading yet.</summary>
   public void note_new_controls() => has_new_controls = true;

   /// <summary>Keeps the screen as it is until the panel is shown completely: called before controls come or go. On a
   /// slow computer the user would watch them do so one by one.</summary>
   public void freeze()
   {
      // Drawing on a hidden window can't be turned off and on again without showing it.
      if (is_showing && !is_frozen && is_visible)
      {
         is_frozen = true;
         send(WindowMessage.SET_REDRAW, 0);
      }
   }

   private unsafe void thaw()
   {
      if (is_frozen)
      {
         is_frozen = false;
         send(WindowMessage.SET_REDRAW, 1);
         Win32.RedrawWindow(handle, null, 0, RedrawCode.EVERYTHING);
      }
   }

   /// <summary>Lays everything out again.</summary>
   public void rearrange()
   {
      if (has_new_controls && shown is not null)
      {
         has_new_controls = false;
         stack(shown.elements);
         shown.stack_inside();
      }

      pane.rearrange();
   }

   /// <summary>Gives the keyboard to the panel's first control.</summary>
   public override void take_focus() => Win32.SetFocus(Win32.GetNextDlgTabItem(handle, 0, 0));

   /// <inheritdoc/>
   protected override void arrange(int w, int h) => pane.place(new PixelRect(0, 0, w, h));

   private void show_panel()
   {
      is_waiting = false;
      is_showing = true;

      try
      {
         ViewTimes.show(panel, update_controls);
      }
      finally
      {
         is_showing = false;
      }

      rearrange();
      thaw();
      updated?.Invoke();

      if (outer is not null && outer.shown is not null)
      {
         outer.pane.rearrange();
      }
   }

   private void update_controls(Node view)
   {
      ShownPlace place = new(pane.inside, this);

      // The Windows view has a list's buttons with the list.
      view = is_arranged ? view : PageArranger.attach_actions(view);

      if (shown is not null && shown.can_show(view))
      {
         shown.update(view);
      }
      else
      {
         Shown? old = shown;
         shown = Shown.make(view, place);
         note_new_controls();
         old?.remove();
      }
   }
}
