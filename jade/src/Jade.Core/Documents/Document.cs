using Jade.Core.Json;

namespace Jade.Core.Documents;

/// <summary>
/// One manifest file being edited: its JSON, its undo history and whether it has unsaved changes. It knows nothing
/// about any window: change it inside <see cref="edit"/> and listen to <see cref="changed"/>.
/// </summary>
public sealed class Document
{
   /// <summary>Undo steps kept.</summary>
   public const int HISTORY_LIMIT = 200;

   private readonly List<EditStep> undo_steps = [];

   private readonly List<EditStep> redo_steps = [];

   /// <summary>How many edit() blocks are open: an inner one is part of the outermost one's step.</summary>
   private int depth;

   /// <summary>Wraps manifest data.</summary>
   /// <param name="data">The parsed manifest.</param>
   /// <param name="path">The file it belongs to.</param>
   /// <param name="schema">The schema it must have.</param>
   public Document(JsonObject data, string path, string schema)
   {
      if (data.text("schema") != schema)
      {
         throw new DocumentError($"schema is {JsonText.repr(data.get("schema"))}, expected {JsonText.repr(schema)}");
      }

      this.data = data;
      this.path = Path.GetFullPath(path);
      this.schema = schema;
   }

   /// <summary>Raised after every change, undo, redo and save.</summary>
   public event Action? changed;

   /// <summary>The manifest. Change it only inside <see cref="edit"/>.</summary>
   public JsonObject data { get; private set; }

   /// <summary>The full path of the file.</summary>
   public string path { get; }

   /// <summary>The schema of the manifest.</summary>
   public string schema { get; }

   /// <summary>Whether there are changes since the last save.</summary>
   public bool dirty { get; private set; }

   /// <summary>Grows with every change; views compare it to know when to refresh.</summary>
   public int revision { get; private set; }

   /// <summary>The label of the step undo() would revert, or null.</summary>
   public string? undo_label => undo_steps.LastOrDefault()?.label;

   /// <summary>The label of the step redo() would apply, or null.</summary>
   public string? redo_label => redo_steps.LastOrDefault()?.label;

   /// <summary>Loads a manifest file.</summary>
   public static Document open(string path, string schema) => new(JsonText.load(path), path, schema);

   /// <summary>Marks a document that no file holds yet as unsaved.</summary>
   public void mark_unsaved() => dirty = true;

   /// <summary>Writes the manifest.</summary>
   public void save()
   {
      JsonText.save(path, data);
      dirty = false;
      notify();
   }

   /// <summary>
   /// Groups changes into one undo step. When they throw, the manifest is put back as it was. Inside
   /// <see cref="EditGroup.run"/> the step joins the group. Changes that leave the manifest the same make no step.
   /// </summary>
   public void edit(string label, Action changes)
   {
      JsonObject before = JsonValues.copy_object(data);
      depth++;

      try
      {
         changes();
      }
      catch
      {
         data = before;
         throw;
      }
      finally
      {
         depth--;
      }

      if (depth > 0 || JsonValues.same(data, before))
      {
         return;
      }

      EditStep step = new(label, before, EditGroup.current);
      undo_steps.Add(step);

      // Inside a group the history settles when the group ends, so a group rolled back leaves it as it was.
      if (step.group is null)
      {
         settle();
      }
      else
      {
         step.group.record(this, step);
      }

      mark_changed();
   }

   /// <summary>Reverts the last step (of a group: the whole group).</summary>
   /// <returns>Whether something was undone.</returns>
   public bool undo() => take_step(false);

   /// <summary>Applies the last undone step again (of a group: the whole group).</summary>
   /// <returns>Whether something was redone.</returns>
   public bool redo() => take_step(true);

   /// <summary>The steps undo() or redo() takes from, oldest first.</summary>
   internal List<EditStep> history(bool forward) => forward ? redo_steps : undo_steps;

   /// <summary>Moves the newest step of one history to the other, exchanging the manifests.</summary>
   internal void swap_step(bool forward)
   {
      List<EditStep> source = history(forward);
      EditStep step = source[^1];
      source.RemoveAt(source.Count - 1);
      history(!forward).Add(step with { data = data });
      data = step.data;
   }

   /// <summary>Takes back a step of a group that failed, without a redo step.</summary>
   /// <returns>Whether it was the newest step.</returns>
   internal bool revert_step(EditStep step)
   {
      if (undo_steps.Count == 0 || undo_steps[^1] != step)
      {
         return false;
      }

      undo_steps.RemoveAt(undo_steps.Count - 1);
      data = step.data;
      return true;
   }

   /// <summary>Marks the document unsaved and tells its listeners.</summary>
   internal void mark_changed() => restore(true);

   /// <summary>Sets the unsaved state after a change and tells the listeners.</summary>
   internal void restore(bool unsaved)
   {
      dirty = unsaved;
      notify();
   }

   /// <summary>After a new step: clears the redo history and keeps the newest steps, group members included.</summary>
   internal void settle()
   {
      List<EditGroup> cleared = groups_of(redo_steps);
      redo_steps.Clear();
      EditGroup.drop_through(true, cleared);

      int extra = Math.Max(0, undo_steps.Count - HISTORY_LIMIT);
      List<EditGroup> trimmed = groups_of(undo_steps.Take(extra));
      undo_steps.RemoveRange(0, extra);
      EditGroup.drop_through(false, trimmed);
   }

   private static List<EditGroup> groups_of(IEnumerable<EditStep> steps)
   {
      return steps.Select(s => s.group).OfType<EditGroup>().Distinct().ToList();
   }

   private bool take_step(bool forward)
   {
      List<EditStep> source = history(forward);

      if (source.Count == 0)
      {
         return false;
      }

      if (source[^1].group is EditGroup group)
      {
         return group.step(forward);
      }

      swap_step(forward);
      mark_changed();
      return true;
   }

   private void notify()
   {
      revision++;
      changed?.Invoke();
   }
}
