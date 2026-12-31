using Jade.Core.Compilers;
using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Projects;

namespace Jade.Core.Scripts;

/// <summary>A new flag or variable.</summary>
/// <param name="is_variable">Whether it is a variable.</param>
/// <param name="name">Its name.</param>
public sealed record ScriptDeclaration(bool is_variable, string name)
{
   /// <summary>How long its value is kept.</summary>
   public string lifetime { get; init; } = "permanent";

   /// <summary>A variable's type.</summary>
   public string type { get; init; } = "u8";

   /// <summary>A variable's lowest and highest value, or null for its type's whole range.</summary>
   public (long lowest, long highest)? range { get; init; }
}

/// <summary>A place of a game's scripts that says "WORD KIND NAME", where NAME belongs to other data.</summary>
/// <param name="word">The statement's word.</param>
/// <param name="kinds">The kinds that take such a name.</param>
/// <param name="mark">A word the name stands after, or null when it follows the kind.</param>
public sealed record StatementName(string word, IReadOnlyCollection<string> kinds, string? mark = null);

/// <summary>What a rename in other data changed in the scripts.</summary>
/// <param name="places">The sources, each with its number of changed lines.</param>
/// <param name="documents">Their documents.</param>
internal sealed record ScriptFollowing(List<string> places, List<Document> documents);

/// <summary>A game's scripts as they are edited: the manifest and its sources. Every change can be undone.</summary>
public sealed partial class ScriptProject
{
   /// <summary>The kind of document a source is.</summary>
   public const string SOURCE_SCHEMA = "capsule.script-source/1";

   /// <summary>The deepest call stack a manifest may ask for.</summary>
   public const int MAX_STACK_DEPTH = 32;

   /// <summary>The call stack of a manifest that says nothing.</summary>
   public const int DEFAULT_STACK_DEPTH = ScriptLanguage.DEFAULT_STACK_DEPTH;

   /// <summary>The highest first number of a map's objects.</summary>
   public const int MAX_OBJECT_BASE = ScriptLanguage.MAX_OBJECT_BASE;

   private const string SOURCES = "sources";
   private const string SUFFIX = ".cscript";
   private static readonly JsonLayout layout = new(2, true);

   private static readonly HashSet<string> settings =
      ["game", "games", "stack_depth", "assets", "world", "object_base", "warn_unused", "glitches", "vm"];

   private readonly Workspace workspace;
   private readonly object owner;
   private readonly Dictionary<string, Source> known = [];
   private readonly OrderedDictionary<string, Document> followers = [];

   private ScriptProject(Document manifest, Workspace workspace, object owner)
   {
      this.manifest = manifest;
      this.workspace = workspace;
      this.owner = owner;
      load_sources();
      manifest.changed += load_sources;
   }

   /// <summary>The scripts manifest.</summary>
   public Document manifest { get; }

   /// <summary>The manifest's folder.</summary>
   public string folder => manifest.folder;

   /// <summary>The sources the manifest lists.</summary>
   public IReadOnlyList<string> sources => (manifest.data.array(SOURCES) ?? []).OfType<string>().ToList();

   /// <summary>The manifest, its sources, and battle data that followed a rename.</summary>
   public IReadOnlyList<Document> documents =>
      [manifest, .. sources.Select(name => known.GetValueOrDefault(name)?.document).OfType<Document>(),
       .. followers.Values];

   /// <summary>The kinds of lifetimes a flag or variable may have.</summary>
   public static IReadOnlyList<string> lifetimes => ScriptVmTable.of_engine().lifetimes;

   /// <summary>The types of variables.</summary>
   public static IReadOnlyList<string> types { get; } = ScriptLanguage.TYPES.Keys.ToList();

   /// <summary>The switches of the script machine, each with its values (the engine's own behaviour first).</summary>
   public static IReadOnlyDictionary<string, IReadOnlyList<string>> vm_options { get; } =
      new OrderedDictionary<string, IReadOnlyList<string>>(ScriptLanguage.VM_OPTIONS.ToDictionary(
         option => option.Key, IReadOnlyList<string> (option) => option.Value.OrderBy(v => v.Value).Select(v => v.Key)
                                                                       .ToList()));

   /// <summary>Opens a game's scripts.</summary>
   /// <param name="path">The scripts manifest.</param>
   /// <param name="workspace">The open documents, or null for ones of its own.</param>
   /// <param name="owner">Who holds the documents, or null for the project.</param>
   /// <exception cref="DocumentError">The file is no scripts manifest.</exception>
   public static ScriptProject open(string path, Workspace? workspace = null, object? owner = null)
   {
      workspace ??= new Workspace();
      owner ??= new object();
      string name = Path.GetFileName(path);

      try
      {
         if (workspace.find(path) is null && (ManifestFiles.json(path) as JsonObject)?.text("schema") !=
             ScriptLanguage.SCHEMA)
         {
            throw new DocumentError($"{name} is not a scripts manifest (schema {ScriptLanguage.SCHEMA})");
         }
      }
      catch (UnreadableFile e)
      {
         throw new DocumentError($"cannot read {name}: {e.Message}");
      }

      return new ScriptProject(workspace.open(path, ScriptLanguage.SCHEMA, owner, open_manifest), workspace, owner);
   }

   /// <summary>Writes a new scripts manifest with one source and opens it.</summary>
   /// <param name="path">The new manifest.</param>
   /// <param name="workspace">The open documents, or null for ones of its own.</param>
   /// <param name="owner">Who holds the documents, or null for the project.</param>
   /// <param name="name">The name of the first source.</param>
   /// <exception cref="DocumentError">There is such a file already.</exception>
   public static ScriptProject create(string path, Workspace? workspace = null, object? owner = null,
                                      string name = "main")
   {
      if (File.Exists(path))
      {
         throw new DocumentError($"{path} exists already");
      }

      string source = name + SUFFIX;
      string folder = Path.GetDirectoryName(Path.GetFullPath(path))!;
      Directory.CreateDirectory(folder);

      if (!File.Exists(Path.Combine(folder, source)))
      {
         File.WriteAllText(Path.Combine(folder, source), new_source(name));
      }

      JsonText.save(path, new JsonObject
      {
         ["schema"] = ScriptLanguage.SCHEMA, [SOURCES] = new JsonArray { source },
         ["stack_depth"] = (long)DEFAULT_STACK_DEPTH,
      }, layout);
      return open(path, workspace, owner);
   }

   /// <summary>Whether a variable wraps around at the ends of its range instead of stopping there.</summary>
   /// <param name="type">Its type.</param>
   /// <param name="lowest">Its lowest value.</param>
   /// <param name="highest">Its highest value.</param>
   /// <param name="vm">The manifest's switches of the script machine.</param>
   public static bool wraps(string type, long lowest, long highest, JsonObject? vm)
   {
      return vm?.text("vars") == "wrap" && type is ("u8" or "u16") && lowest == 0 &&
             highest == ScriptLanguage.TYPES[type].highest;
   }

   /// <summary>Lets go of the documents.</summary>
   public void close()
   {
      manifest.changed -= load_sources;
      workspace.release(owner);
   }

   // -- sources ---------------------------------------------------------------------------------------------------

   /// <summary>A source's text ("" for a file that is missing).</summary>
   /// <param name="source">The source.</param>
   public string text_of(string source) => known.GetValueOrDefault(source)?.text ?? "";

   /// <summary>A source's document, or null when it cannot be read.</summary>
   /// <param name="source">The source.</param>
   public Document? document_of(string source) => known.GetValueOrDefault(source)?.document;

   /// <summary>Whether a source is on disk but no UTF-8 text, so it is not edited.</summary>
   /// <param name="source">The source.</param>
   public bool is_unreadable(string source) => known.TryGetValue(source, out Source? found) && found.document is null;

   /// <summary>Changes a source's text.</summary>
   /// <param name="source">The source.</param>
   /// <param name="text">The text.</param>
   /// <param name="label">What the change is called.</param>
   /// <exception cref="DocumentError">It is no source that can be edited.</exception>
   public void set_text(string source, string text, string label = "Typing")
   {
      Document document = editable(source);
      document.edit(label, () => document.data["text"] = text);
   }

   /// <summary>Adds a source: an existing file, or a new one with a comment.</summary>
   /// <param name="path">The file, relative to the manifest.</param>
   /// <exception cref="DocumentError">It cannot be one.</exception>
   public void add_source(string path)
   {
      string source = PathText.unified(path);

      if (!source.EndsWith(SUFFIX, StringComparison.Ordinal))
      {
         throw new DocumentError($"script sources end in {SUFFIX}");
      }

      if (sources.Contains(source))
      {
         throw new DocumentError($"{source} is a source already");
      }

      known.Remove(source);
      manifest.edit("Add source", () => manifest.data.array_or_new(SOURCES).Add(source));

      if (known.GetValueOrDefault(source) is { is_missing: true } made)
      {
         made.document!.data["text"] =
            $"// {Path.GetFileNameWithoutExtension(source)}: scripts, flags and variables.\n";
         made.document.mark_unsaved();
      }
   }

   /// <summary>Takes a source out of the manifest. Its file stays.</summary>
   /// <param name="source">The source.</param>
   /// <exception cref="DocumentError">It is none.</exception>
   public void remove_source(string source)
   {
      if (!sources.Contains(source))
      {
         throw new DocumentError($"{source} is not a source");
      }

      manifest.edit("Remove source", () => manifest.data.array(SOURCES)!.Remove(source));
   }

   // -- settings --------------------------------------------------------------------------------------------------

   /// <summary>Changes a setting of the manifest.</summary>
   /// <param name="key">The setting.</param>
   /// <param name="value">Its value; null removes it.</param>
   /// <exception cref="DocumentError">The value does not fit.</exception>
   public void set_setting(string key, object? value)
   {
      if (!settings.Contains(key))
      {
         throw new DocumentError($"unknown setting {JsonText.repr(key)}");
      }

      string? problem = value is null ? null : key switch
      {
         "object_base" when value is not (long and >= 0 and <= MAX_OBJECT_BASE) =>
            $"object_base must be 0-{MAX_OBJECT_BASE}",
         "warn_unused" when value is not bool => "warn_unused must be true or false",
         "glitches" when (value as JsonObject)?.Values.All(on => on is bool) != true =>
            "glitches map each glitch id to true (on) or false (off)",
         "vm" => problem_of_switches(value),
         "stack_depth" when value is not (long and >= 1 and <= MAX_STACK_DEPTH) =>
            $"stack_depth must be 1-{MAX_STACK_DEPTH}",
         "games" when value is not JsonArray { Count: > 0 } => "games must be a non-empty list of names",
         _ => null,
      };

      if (problem is not null)
      {
         throw new DocumentError(problem);
      }

      manifest.edit($"Set {key}", () =>
      {
         if (value is null || key == "vm" && value is JsonObject { Count: 0 })
         {
            manifest.data.Remove(key);
         }
         else
         {
            manifest.data[key] = value;
         }
      });
   }

   /// <summary>Compiles the scripts as they are now.</summary>
   /// <exception cref="DocumentError">The engine is not there.</exception>
   public ScriptCheck check() => prepare_check()();

   /// <summary>Takes copies of the texts and gives the check of them, which may run in the background.</summary>
   public Func<ScriptCheck> prepare_check()
   {
      Dictionary<string, string> texts = known_texts();
      JsonObject data = JsonValues.copy_object(manifest.data);
      string path = manifest.path;
      OpenFiles open = new(workspace);
      return () => new ScriptCheck(open.reading(() => ScriptBuild.of(
         data, Path.GetDirectoryName(path)!, texts, GameProject.sibling(path, "scripts", "bestiary"))), texts);
   }

   private Dictionary<string, string> known_texts()
   {
      return sources.Distinct().Where(source => known.GetValueOrDefault(source)?.is_known == true)
                    .ToDictionary(source => source, text_of);
   }

   private static string? problem_of_switches(object value)
   {
      try
      {
         ScriptGame.check_switches(value);
         return null;
      }
      catch (ScriptError e)
      {
         return e.full_text;
      }
   }

   private static Document open_manifest(string path, string schema)
   {
      // The scripts are written the way the engine's own tools write them.
      return new Document((JsonObject)ManifestFiles.json(path)!, path, schema) { layout = layout };
   }

   private Document editable(string source)
   {
      if (!sources.Contains(source))
      {
         throw new DocumentError($"{source} is not a source of this manifest");
      }

      return known.GetValueOrDefault(source)?.document ??
             throw new DocumentError($"{source} is not UTF-8 text; convert it before editing");
   }

   private void load_sources()
   {
      IReadOnlyList<string> listed = sources;

      foreach (string source in listed.Where(source => !known.ContainsKey(source)).ToList())
      {
         known[source] = open_source(source);
      }

      foreach ((string source, Source found) in known)
      {
         if (found.document is Document document)
         {
            if (listed.Contains(source))
            {
               workspace.adopt(document, owner);
            }
            else
            {
               workspace.forget(document);
            }
         }
      }
   }

   private Source open_source(string source)
   {
      string path = ManifestFiles.join(folder, source);

      if (workspace.find(path) is Document open)
      {
         return new Source(open, false);
      }

      try
      {
         return new Source(Document.of_text(path, SOURCE_SCHEMA, ManifestFiles.text(path)), false);
      }
      catch (UnreadableFile e)
      {
         return e.is_refused ? new Source(Document.of_text(path, SOURCE_SCHEMA, ""), true) : new Source(null, false);
      }
   }

   private static string new_source(string name)
   {
      return $$"""
         // {{name}}: scripts, flags and variables.

         flag example_seen;

         script example {
             if !flag(example_seen) {
                 msgbox "Hello!";
                 set flag(example_seen);
             }
             close_msg;
         }

         """.ReplaceLineEndings("\n");
   }

   /// <summary>A source: its document (null when it is no text) and whether its file was missing when it
   /// opened.</summary>
   private sealed record Source(Document? document, bool is_missing)
   {
      private readonly int first_revision = document?.revision ?? 0;

      public string text => document?.data.text("text") ?? "";

      /// <summary>Whether the text is what the file will hold, not the lack of one.</summary>
      public bool is_known => document is not null && (!is_missing || document.revision > first_revision ||
                                                       document.dirty);
   }
}
