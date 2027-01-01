namespace Jade.Core.Documents;

/// <summary>
/// The open game's documents: one per file, whichever page or plugin opens it first, with one undo history and one
/// unsaved mark. Who uses a document holds it; one that nobody holds leaves, unless it has unsaved changes.
/// </summary>
public sealed class Workspace
{
   /// <summary>File names compare as the system compares them.</summary>
   private static readonly StringComparer names =
      OperatingSystem.IsWindows() ? StringComparer.OrdinalIgnoreCase : StringComparer.Ordinal;

   private readonly OrderedDictionary<string, Document> open_documents = new(names);

   private readonly Dictionary<string, HashSet<object>> holders = new(names);

   /// <summary>Raised when any document changed.</summary>
   public event Action? changed;

   /// <summary>Every document, in the order they were opened.</summary>
   public IReadOnlyList<Document> documents => open_documents.Values.ToList();

   /// <summary>The documents with unsaved changes.</summary>
   public IReadOnlyList<Document> unsaved => open_documents.Values.Where(d => d.dirty).ToList();

   /// <summary>A file's document when it is open, or null.</summary>
   public Document? find(string path) => open_documents.GetValueOrDefault(Path.GetFullPath(path));

   /// <summary>A file's document, opened when it isn't yet.</summary>
   /// <param name="path">The file.</param>
   /// <param name="schema">The schema it must have.</param>
   /// <param name="owner">Who holds it.</param>
   /// <param name="opener">Opens it in another way than <see cref="Document.open"/>, or null.</param>
   /// <exception cref="DocumentError">The file is open with another schema.</exception>
   public Document open(string path, string schema, object owner, Func<string, string, Document>? opener = null)
   {
      string full = Path.GetFullPath(path);
      prune();

      if (!open_documents.TryGetValue(full, out Document? document))
      {
         document = add(full, (opener ?? Document.open)(full, schema));
      }
      else if (document.schema != schema)
      {
         throw new DocumentError($"{full} is open as {document.schema}, not {schema}");
      }

      hold(full, owner);
      return document;
   }

   /// <summary>Shares a document made by its user (a new file); the one already open for the file wins.</summary>
   /// <returns>The document to go on with.</returns>
   public Document adopt(Document document, object owner)
   {
      if (!open_documents.TryGetValue(document.path, out Document? shared))
      {
         shared = add(document.path, document);
      }

      hold(document.path, owner);
      return shared;
   }

   /// <summary>Lets go of everything an owner holds, except some documents.</summary>
   public void release(object owner, params ReadOnlySpan<Document> kept)
   {
      HashSet<string> kept_paths = new(names);

      foreach (Document document in kept)
      {
         kept_paths.Add(document.path);
      }

      foreach ((string path, HashSet<object> owners) in holders)
      {
         if (!kept_paths.Contains(path))
         {
            owners.Remove(owner);
         }
      }

      prune();
   }

   /// <summary>Takes a document out, whatever is unsaved in it: its file no longer belongs to the game.</summary>
   /// <param name="document">The document.</param>
   public void forget(Document document)
   {
      if (find(document.path) == document)
      {
         document.changed -= notify;
         open_documents.Remove(document.path);
         holders.Remove(document.path);
      }
   }

   /// <summary>Saves every document with changes, those that <paramref name="last"/> accepts after the others.</summary>
   /// <param name="last">Files that name others (a world lists its maps), so a failed save never leaves them naming a
   /// file that was not written.</param>
   public void save_all(Func<Document, bool>? last = null)
   {
      foreach (Document document in unsaved.OrderBy(d => last?.Invoke(d) == true).ToList())
      {
         document.save();
      }

      prune();
   }

   private Document add(string path, Document document)
   {
      open_documents[path] = document;
      document.changed += notify;
      return document;
   }

   private void hold(string path, object owner)
   {
      if (!holders.TryGetValue(path, out HashSet<object>? owners))
      {
         holders[path] = owners = new HashSet<object>(ReferenceEqualityComparer.Instance);
      }

      owners.Add(owner);
   }

   private void prune()
   {
      foreach (string path in open_documents.Keys.ToList())
      {
         if (holders.GetValueOrDefault(path) is not { Count: > 0 } && !open_documents[path].dirty)
         {
            open_documents[path].changed -= notify;
            open_documents.Remove(path);
            holders.Remove(path);
         }
      }
   }

   private void notify() => changed?.Invoke();
}
