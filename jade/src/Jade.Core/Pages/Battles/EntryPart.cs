using Jade.Core.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>A list of named entries with the buttons that change it, and which entry is picked.</summary>
/// <param name="panel">The panel it is on.</param>
/// <param name="noun">What an entry is called.</param>
/// <param name="names">The entries.</param>
internal sealed class EntryPart(BattlePanel panel, string noun, Func<BattleProject, IReadOnlyList<string>> names)
{
   private const double LIST_WIDTH = 230;
   private string? picked;

   /// <summary>What an entry's line shows; null: its name.</summary>
   public Func<BattleProject, string, string>? line { get; init; }

   /// <summary>What the pointer shows over an entry.</summary>
   public Func<BattleProject, string, string?>? tip { get; init; }

   /// <summary>Adds an entry by its name.</summary>
   public Action<BattleProject, string>? add { get; init; }

   /// <summary>Adds an entry after asking more than a name.</summary>
   public Action? ask_add { get; init; }

   /// <summary>Copies an entry; gets the old and the new name.</summary>
   public Action<BattleProject, string, string>? copy { get; init; }

   /// <summary>Renames an entry.</summary>
   public Action<BattleProject, string, string>? rename { get; init; }

   /// <summary>Asked before a rename, or null.</summary>
   public string? rename_question { get; init; }

   /// <summary>Removes an entry.</summary>
   public Action<BattleProject, string>? remove { get; init; }

   /// <summary>What removing an entry loses, asked before it; null for nothing.</summary>
   public Func<BattleProject, string, string?>? warning { get; init; }

   /// <summary>Moves an entry up or down.</summary>
   public Action<BattleProject, string, int>? move { get; init; }

   /// <summary>Offered names for a new entry, or null.</summary>
   public Func<BattleProject, IReadOnlyList<string>>? offers { get; init; }

   /// <summary>The picked entry, or the first; null when there is none.</summary>
   public string? selected(BattleProject battle)
   {
      IReadOnlyList<string> all = names(battle);
      return picked is not null && all.Contains(picked) ? picked : picked = all.FirstOrDefault();
   }

   /// <summary>Picks an entry.</summary>
   public void pick(string? name) => picked = name;

   /// <summary>The list with its buttons.</summary>
   public Node list(BattleProject battle, string? heading = null)
   {
      string? now = selected(battle);
      IReadOnlyList<string> all = names(battle);
      int at = now is null ? -1 : all.ToList().IndexOf(now);
      return new Column(
         heading is null ? null : new Label(heading, TextStyle.Heading),
         new EntryList(all.Select(name => new ListEntry(name, line?.Invoke(battle, name) ?? name)
         {
            tip = tip?.Invoke(battle, name),
         }).ToList(), now, name =>
         {
            picked = name;
            panel.refresh();
         }) { key = noun + " list", weight = 1 },
         new Row(
            add is null && ask_add is null ? null : new Button("New", start_new) { tip = $"A new {noun}" },
            copy is null ? null : new Button("Copy", () => start_copy(now!)) { enabled = now is not null },
            rename is null ? null : new Button("Rename...", () => start_rename(now!)) { enabled = now is not null },
            remove is null ? null : new Button("Delete", () => start_remove(now!)) { enabled = now is not null },
            move is null ? null : new Button("Up", () => shift(now!, -1)) { enabled = at > 0 },
            move is null ? null : new Button("Down", () => shift(now!, 1))
            {
               enabled = at >= 0 && at < all.Count - 1,
            }) { wraps = true })
      { width = LIST_WIDTH, key = noun };
   }

   /// <summary>The list beside the picked entry's form.</summary>
   public Node beside(BattleProject battle, Func<string, Node> form, Node? otherwise = null)
   {
      string? now = selected(battle);
      return new Split(true, list(battle),
                       new Scroll(now is null ? otherwise ?? new Label($"There is no {noun} yet.") : form(now))
                       { weight = 1, key = "form" }) { weight = 1 };
   }

   private void start_new()
   {
      if (ask_add is not null)
      {
         ask_add();
         return;
      }

      if (offers is not null)
      {
         panel.ask_one($"New {noun}", "Name:", offers(panel.project), add_named);
         return;
      }

      panel.ask_name($"New {noun}", "", add_named);
   }

   private void add_named(string name)
   {
      if (panel.edit($"New {noun}", () => add!(panel.project, name)))
      {
         picked = name;
         panel.refresh();
      }
   }

   private void start_copy(string name)
   {
      string made = free_name(name);

      if (panel.edit($"Copy {noun}", () => copy!(panel.project, name, made)))
      {
         picked = made;
         panel.refresh();
      }
   }

   private string free_name(string name)
   {
      const int FIRST_COPY = 2;
      IReadOnlyList<string> all = names(panel.project);
      return Enumerable.Range(FIRST_COPY, all.Count + 1).Select(number => $"{name} {number}").First(one =>
                                                                                                    !all.Contains(one));
   }

   private void start_rename(string old)
   {
      panel.ask_name("Rename", old, async name =>
      {
         if (rename_question is not null && !await panel.host.confirm("Rename", rename_question, "Rename"))
         {
            return;
         }

         if (panel.edit($"Rename {noun}", () => rename!(panel.project, old, name)))
         {
            picked = name;
            panel.refresh();
         }
      }, "New name:");
   }

   private async void start_remove(string name)
   {
      if (warning?.Invoke(panel.project, name) is string question &&
          !await panel.host.confirm($"Delete {noun}", question, "Delete"))
      {
         return;
      }

      panel.edit($"Delete {noun}", () => remove!(panel.project, name));
   }

   private void shift(string name, int by) => panel.edit($"Move {noun}", () => move!(panel.project, name, by));
}
