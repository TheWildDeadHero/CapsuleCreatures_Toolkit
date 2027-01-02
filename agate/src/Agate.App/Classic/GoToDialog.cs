using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Pages;

namespace Agate.App.Classic;

/// <summary>Asks for a page or command by words of its name.</summary>
internal sealed class GoToDialog : Window
{
   private const int WIDTH = 380;
   private const int HEIGHT = 250;
   private const int NONE = -1;

   private readonly Func<string, IReadOnlyList<Finding>> find_all;
   private readonly TextBox box;
   private readonly TreeList list;
   private readonly List<nint> rows = [];
   private IReadOnlyList<Finding> found = [];

   private GoToDialog(DialogWindow dialog, Func<string, IReadOnlyList<Finding>> find_all) : base(dialog)
   {
      this.find_all = find_all;
      box = new TextBox(this);
      list = new TreeList(this, false);
      stack([box, list]);
      box.changed += () =>
      {
         search();
         dialog.can_accept = chosen is not null;
      };
      box.key_pressed = move;
      list.activated += _ => dialog.go_ahead();
      search();
      dialog.can_accept = false;
   }

   /// <summary>Asks, and returns what was chosen or null.</summary>
   /// <param name="find_all">Finds pages and commands by words.</param>
   public static Finding? ask(Func<string, IReadOnlyList<Finding>> find_all)
   {
      using DialogWindow dialog = new(Dialogs.top_window, "Go to", WIDTH, "Words of a page's or command's name:", "Go");
      GoToDialog content = new(dialog, find_all);
      dialog.set_content(content, HEIGHT);
      return dialog.run() ? content.chosen : null;
   }

   private Finding? chosen => found.ElementAtOrDefault(position);

   private int position => rows.IndexOf(list.selected);

   /// <inheritdoc/>
   public override void take_focus() => box.take_focus();

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new(0, 0, w, h);
      box.place(Metrics.take_top(ref space));
      list.place(space);
   }

   private void search()
   {
      found = find_all(box.text);
      list.rebuild(() =>
      {
         list.clear();
         rows.Clear();
         rows.AddRange(found.Select(one => list.add(
            TreeList.TOP, $"{one.title}   ({one.place}{(one.shortcut is null ? "" : $", {one.shortcut}")})")));
         list.selected = rows.FirstOrDefault();
      });
   }

   /// <summary>Goes through the list while the keyboard stays in the box.</summary>
   private bool move(int key)
   {
      int step = key switch
      {
         InputCode.KEY_UP => -1,
         InputCode.KEY_DOWN => 1,
         _ => 0,
      };

      if (step != 0 && position != NONE)
      {
         list.selected = rows[Math.Clamp(position + step, 0, rows.Count - 1)];
      }

      return step != 0;
   }
}
