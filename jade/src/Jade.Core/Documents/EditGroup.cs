using Jade.Core.Json;

namespace Jade.Core.Documents;

/// <summary>An edit was refused (an unknown name, a file that exists already, ...).</summary>
public class DocumentError(string message) : Exception(message);

/// <summary>One entry of a document's undo or redo history.</summary>
/// <param name="label">What the step is called.</param>
/// <param name="data">The manifest to go back (or forward) to.</param>
/// <param name="group">The group the step is part of, or null.</param>
internal sealed record EditStep(string label, JsonObject data, EditGroup? group);

/// <summary>
/// One undo step across several documents: every edit made while the group is open joins it, and undoing or redoing
/// any of its documents does so in all of them, whole.
/// </summary>
public sealed class EditGroup
{
   /// <summary>The group edits join now, or null. Documents belong to the user interface's thread.</summary>
   [ThreadStatic]
   private static EditGroup? open_group;

   /// <summary>Steps made in the group, oldest first.</summary>
   private readonly List<(Document document, EditStep step)> made = [];

   /// <summary>What to do after the group is undone or redone.</summary>
   private readonly List<Action> undone = [];

   private readonly List<Action> redone = [];

   /// <summary>What to do once if the steps made so far are reverted, with the number of steps when it was
   /// noted.</summary>
   private readonly List<(int mark, Action action)> rolled_back = [];

   /// <summary>Each member's unsaved state before its first step in the group.</summary>
   private readonly Dictionary<Document, bool> was_dirty = [];

   private EditGroup(string label)
   {
      this.label = label;
   }

   /// <summary>What the step is called.</summary>
   public string label { get; }

   /// <summary>Documents with a step in the group, in the order of their first one.</summary>
   internal List<Document> members { get; } = [];

   /// <summary>The group edits join now, or null outside <see cref="run"/>.</summary>
   public static EditGroup? current => open_group;

   /// <summary>Calls an action each time the group is undone, after its documents changed.</summary>
   public void on_undo(Action action) => undone.Add(action);

   /// <summary>Calls an action each time the group is redone, after its documents changed.</summary>
   public void on_redo(Action action) => redone.Add(action);

   /// <summary>Calls an action once if the steps made so far are reverted because the group's changes failed.</summary>
   public void on_rollback(Action action) => rolled_back.Add((made.Count, action));

   /// <summary>
   /// Runs changes as one undo step. A group inside another one joins it. When the changes throw, the steps they made
   /// are reverted.
   /// </summary>
   public static void run(string label, Action changes)
   {
      EditGroup? outer = open_group;
      EditGroup group = outer ?? new EditGroup(label);
      int mark = group.made.Count;
      open_group = group;

      try
      {
         changes();
      }
      catch
      {
         group.roll_back(mark);
         throw;
      }
      finally
      {
         open_group = outer;
      }

      if (outer is null)
      {
         group.commit();
      }
   }

   /// <summary>Notes a step a document made inside the group.</summary>
   internal void record(Document document, EditStep step)
   {
      if (!members.Contains(document))
      {
         members.Add(document);
      }

      was_dirty.TryAdd(document, document.dirty);
      made.Add((document, step));
   }

   /// <summary>Undoes (or redoes) the group in every member.</summary>
   /// <returns>Whether a document changed.</returns>
   internal bool step(bool forward)
   {
      foreach (Document member in members.ToList())
      {
         // Steps this member made after the group's come off first: they are newer, so the walk ends.
         while (member.history(forward).Any(s => s.group == this) && member.history(forward)[^1].group != this)
         {
            if (!(forward ? member.redo() : member.undo()))
            {
               break;
            }
         }
      }

      List<Document> changed = [];

      foreach (Document member in forward ? members : Enumerable.Reverse(members))
      {
         // A member may hold several steps of the group (one per edit): all of them go.
         while (member.history(forward).Count > 0 && member.history(forward)[^1].group == this)
         {
            member.swap_step(forward);

            if (!changed.Contains(member))
            {
               changed.Add(member);
            }
         }
      }

      if (changed.Count == 0)
      {
         return false;
      }

      foreach (Action action in (forward ? redone : undone).ToList())
      {
         action();
      }

      foreach (Document member in changed)
      {
         member.mark_changed();
      }

      return true;
   }

   /// <summary>Settles the history of every member once the outermost group ends without an error.</summary>
   private void commit()
   {
      foreach (Document member in made.Select(m => m.document).Distinct().ToList())
      {
         member.settle();
      }

      was_dirty.Clear();
   }

   /// <summary>Reverts the steps made since a mark, newest first, as if they had not happened.</summary>
   private void roll_back(int mark)
   {
      List<Document> reverted = [];

      while (made.Count > mark)
      {
         (Document document, EditStep step) = made[^1];
         made.RemoveAt(made.Count - 1);

         if (document.revert_step(step) && !reverted.Contains(document))
         {
            reverted.Add(document);
         }
      }

      members.RemoveAll(member => made.All(m => m.document != member));

      // Actions noted after the mark belong to the reverted part; the newest one runs first.
      List<Action> hooks = rolled_back.Where(h => h.mark > mark).Select(h => h.action).Reverse().ToList();
      rolled_back.RemoveAll(h => h.mark > mark);

      foreach (Action hook in hooks)
      {
         hook();
      }

      foreach (Document document in reverted)
      {
         // A document left without a step in the group is unsaved only if it was before its first one.
         bool dirty = members.Contains(document) || was_dirty[document];
         document.restore(dirty);
      }
   }

   /// <summary>
   /// Drops groups from their members' histories, each whole, with every step below it: those would bring back a part
   /// of the group. The groups of the steps dropped with them go the same way.
   /// </summary>
   internal static void drop_through(bool forward, IEnumerable<EditGroup> groups)
   {
      Stack<EditGroup> pending = new(groups);
      HashSet<EditGroup> done = [];

      while (pending.TryPop(out EditGroup? group))
      {
         if (!done.Add(group))
         {
            continue;
         }

         foreach (Document member in group.members)
         {
            List<EditStep> steps = member.history(forward);
            int last = steps.FindLastIndex(s => s.group == group);

            foreach (EditStep dropped in steps.Take(last + 1).ToList())
            {
               if (dropped.group is not null)
               {
                  pending.Push(dropped.group);
               }
            }

            steps.RemoveRange(0, last + 1);
         }
      }
   }
}
