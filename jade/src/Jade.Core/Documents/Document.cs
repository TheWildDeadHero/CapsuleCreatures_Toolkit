using Jade.Core.Compilers;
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
   public string path { get; private set; }

   /// <summary>The folder the file is in; image paths are relative to it.</summary>
   public string folder => Path.GetDirectoryName(path)!;

   /// <summary>Imported images not yet written, by manifest path. Saving writes those the manifest still
   /// names.</summary>
   public OrderedDictionary<string, PixelImage> pending { get; } = [];

   /// <summary>
   /// Imported files other than images not yet written, by manifest path. Saving writes those the manifest still names.
   /// </summary>
   public OrderedDictionary<string, byte[]> pending_files { get; } = [];

   /// <summary>The layout the file is written in, or null for the compact one.</summary>
   public JsonLayout? layout { get; init; }

   /// <summary>Whether the file is plain text (<see cref="of_text"/>).</summary>
   public bool is_text { get; private init; }

   /// <summary>
   /// Files of one set of data (a battle's content and structure): an edit of this document may change them too, as
   /// one step. Only a document that changed gets a step.
   /// </summary>
   public List<Document> partners { get; } = [];

   /// <summary>Whether an edit opens a group, so edits of other documents made inside it join its step.</summary>
   public bool groups_edits { get; set; }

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

   /// <summary>Loads a manifest file and keeps the layout a tool wrote it in, when it is one of Python's own.</summary>
   public static Document open_keeping_layout(string path, string schema)
   {
      string text = File.ReadAllText(path);
      JsonObject data = JsonText.load(path);
      return new Document(data, path, schema) { layout = JsonLayout.detect(text, data) };
   }

   /// <summary>
   /// Makes a document of a file that is plain text, not JSON: its data's "text" is the file's whole content.
   /// </summary>
   /// <param name="path">The file.</param>
   /// <param name="schema">Its kind.</param>
   /// <param name="text">Its content.</param>
   public static Document of_text(string path, string schema, string text)
   {
      return new Document(new JsonObject { ["schema"] = schema, ["text"] = text }, path, schema) { is_text = true };
   }

   /// <summary>Starts a document for a file that does not exist yet, with a schema's empty content.</summary>
   public static Document create(string path, string schema)
   {
      Document made = new(EmptyDocuments.of(schema), path, schema);
      made.mark_unsaved();
      return made;
   }

   /// <summary>Marks a document that no file holds yet as unsaved.</summary>
   public void mark_unsaved() => dirty = true;

   /// <summary>Writes the manifest, and the imported images it names.</summary>
   /// <param name="new_path">Another file to write and go on with, or null.</param>
   public void save(string? new_path = null)
   {
      path = new_path is null ? path : Path.GetFullPath(new_path);
      List<string> used = DocumentImages.paths(this);

      foreach ((string relative, PixelImage image) in pending.Where(entry => used.Contains(entry.Key)))
      {
         string file = Path.Combine(folder, relative);
         Directory.CreateDirectory(Path.GetDirectoryName(file)!);
         PngFile.write(file, image);
      }

      pending.Clear();
      write_pending_files();

      if (is_text)
      {
         Directory.CreateDirectory(folder);
         File.WriteAllText(path, data.text("text"));
      }
      else
      {
         JsonText.save(path, data, layout);
      }

      dirty = false;
      notify();
   }

   /// <summary>
   /// Groups changes into one undo step. When they throw, the manifest is put back as it was. Inside
   /// <see cref="EditGroup.run"/> the step joins the group. Changes that leave the manifest the same make no step.
   /// </summary>
   public void edit(string label, Action changes)
   {
      if (groups_edits && EditGroup.current is null)
      {
         EditGroup.run(label, () => edit_all(label, changes));
      }
      else
      {
         edit_all(label, changes);
      }
   }

   /// <summary>
   /// The documents to save with one, so no step across several files is saved in part: it, then every unsaved
   /// document it shares a step with, and theirs in turn.
   /// </summary>
   public static List<Document> unsaved_with(Document document)
   {
      List<Document> found = [document];

      for (int i = 0; i < found.Count; i++)
      {
         foreach (Document member in groups_of(found[i].undo_steps.Concat(found[i].redo_steps))
                                     .SelectMany(group => group.members).Where(m => m.dirty).ToList())
         {
            if (!found.Contains(member))
            {
               found.Add(member);
            }
         }
      }

      return found;
   }

   private void write_pending_files()
   {
      foreach ((string relative, byte[] bytes) in pending_files.Where(entry => names_text(data, entry.Key)))
      {
         string file = Path.Combine(folder, relative);
         Directory.CreateDirectory(Path.GetDirectoryName(file)!);
         File.WriteAllBytes(file, bytes);
      }

      pending_files.Clear();
   }

   private static bool names_text(object? value, string text)
   {
      return value switch
      {
         string own => own == text,
         JsonArray list => list.Any(entry => names_text(entry, text)),
         JsonObject entries => entries.Values.Any(entry => names_text(entry, text)),
         _ => false,
      };
   }

   /// <summary>Edits this document and, nested in it, each partner.</summary>
   private void edit_all(string label, Action changes)
   {
      Action nested = changes;

      foreach (Document partner in Enumerable.Reverse(partners))
      {
         Action inner = nested;
         nested = () => partner.edit_alone(label, inner);
      }

      edit_alone(label, nested);
   }

   private void edit_alone(string label, Action changes)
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
