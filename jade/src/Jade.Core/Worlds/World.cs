using Jade.Core.Compilers.Overworld;
using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Worlds;

/// <summary>What a compile gave: a result, or the reason there is none.</summary>
/// <typeparam name="T">What was compiled.</typeparam>
/// <param name="value">The result, or null.</param>
/// <param name="error">The reason, or null.</param>
public sealed record Compiled<T>(T? value, string? error) where T : class;

/// <summary>
/// An open world: its manifest and the tilesets and maps it lists. Each file is a document of its own, opened when it
/// is first needed and saved with the others. Compiles are kept until something they read changes.
/// </summary>
public sealed partial class World
{
   /// <summary>Compiled maps kept, the most recently used: a large world has hundreds.</summary>
   private const int MAP_CACHE_SIZE = 8;

   /// <summary>Where the start position lands on the first map of a world, x and y.</summary>
   private const long NEW_START = 3;

   private readonly Dictionary<string, Document> documents = [];
   private readonly Dictionary<string, (string key, Compiled<Tileset> result)> tileset_cache = [];
   private readonly OrderedDictionary<string, (string key, Compiled<CompiledMap> result)> map_cache = [];
   private (int revision, WorldTree? tree)? tree_cache;

   /// <summary>The open game's documents, or null when the world keeps its own.</summary>
   private readonly Workspace? workspace;

   private World(string path, Workspace? workspace)
   {
      this.workspace = workspace;
      file = workspace?.open(path, WORLD_SCHEMA, this) ?? Document.open(path, WORLD_SCHEMA);
      watch_saves();
   }

   /// <summary>The world manifest's document.</summary>
   public Document file { get; }

   /// <summary>The tilesets the world lists.</summary>
   public IReadOnlyList<string> tileset_names => names("tilesets");

   /// <summary>The maps the world lists.</summary>
   public IReadOnlyList<string> map_names => names("maps");

   /// <summary>The world's behaviors, in index order.</summary>
   public IReadOnlyList<string> behavior_names =>
      file.data.array("behaviors")?.objects().Select(b => b.text("name") ?? "?").ToList() ?? [];

   /// <summary>The documents opened so far, the world's own first.</summary>
   public IReadOnlyList<Document> open_documents => [file, .. documents.Values];

   /// <summary>Whether a document has unsaved changes.</summary>
   public bool dirty => file.dirty || documents.Values.Any(d => d.dirty);

   /// <summary>Opens a world file.</summary>
   public static World open(string path) => new(path, null);

   /// <summary>Opens a world file whose documents a game's other pages share.</summary>
   /// <param name="path">The world file.</param>
   /// <param name="workspace">The game's documents.</param>
   public static World open(string path, Workspace workspace) => new(path, workspace);

   /// <summary>Writes a new, empty world.</summary>
   /// <param name="path">Its file, in a folder that may not exist yet.</param>
   /// <param name="name">Its name.</param>
   /// <exception cref="DocumentError">The file exists.</exception>
   public static void create(string path, string name)
   {
      if (File.Exists(path))
      {
         throw new DocumentError($"{path} already exists");
      }

      Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
      Document made = Document.create(path, WORLD_SCHEMA);
      made.data["id"] = name;
      made.save();
   }

   /// <summary>Lets go of the shared documents.</summary>
   public void close()
   {
      file.changed -= note_save;
      workspace?.release(this);
   }

   // -- documents -------------------------------------------------------------------------------------------------

   /// <summary>A map's document.</summary>
   public Document map(string name) => document("maps", name, MAP_SCHEMA);

   /// <summary>A tileset's document.</summary>
   public Document tileset(string name) => document("tilesets", name, TILESET_SCHEMA);

   /// <summary>Why a map's file cannot be opened, or null when it can.</summary>
   public string? map_problem(string name) => attempt(() => map(name)).error;

   /// <summary>
   /// A tileset's metatile names in order. A tileset the world does not list, or whose file cannot be read, has none;
   /// compiling a map that uses it says why.
   /// </summary>
   public IReadOnlyList<string> metatile_names(string tileset_name)
   {
      return tileset_names.Contains(tileset_name) && attempt(() => tileset(tileset_name)).error is null
         ? tileset(tileset_name).data.array("metatiles")?.objects().Select(m => m.text("name") ?? "?").ToList() ?? []
         : [];
   }

   /// <summary>The tilesets of this world a map draws from.</summary>
   public List<string> tilesets_of(JsonObject map_data)
   {
      return MapDictionary.tilesets(map_data, tileset_names).Where(tileset_names.Contains).ToList();
   }

   /// <summary>
   /// Saves every document with changes. The world file goes last, so a failed save never leaves it listing a file
   /// that was not written.
   /// </summary>
   public void save_all()
   {
      foreach (Document document in documents.Values.Append(file).Where(d => d.dirty).ToList())
      {
         document.save();
      }
   }

   /// <summary>
   /// Adds a blank map (written with the next save). The first map of a world gets its start position, so it compiles;
   /// in a world with a worlds tree the map goes into the start map's subregion, unless another one is given.
   /// </summary>
   /// <param name="name">The map's name.</param>
   /// <param name="tilesets">The tilesets it draws from.</param>
   /// <param name="group">The map group it goes into; empty: none.</param>
   /// <param name="subregion">The subregion of the worlds tree it goes into, or null for the start map's.</param>
   public Document add_map(string name, IReadOnlyList<string> tilesets, IReadOnlyList<string> group,
                           string? subregion = null)
   {
      if (subregion is not null)
      {
         WorldRegions.level_of(file.data, WorldRegions.SUBREGION, subregion);
      }

      if (tilesets.FirstOrDefault(t => !tileset_names.Contains(t)) is string unknown)
      {
         throw new DocumentError($"the world has no tileset {JsonText.repr(unknown)}");
      }

      return add("maps", name, MAP_SCHEMA, new_map(name, tilesets), () =>
      {
         if (file.data.child("start") is null)
         {
            file.data["start"] = new JsonObject
            {
               ["map"] = name, ["x"] = NEW_START, ["y"] = NEW_START, ["facing"] = "down",
            };
         }

         if (group.Count > 0)
         {
            MapGroups.move_map(file.data, name, group);
         }

         WorldRegions.place_new_map(file.data, name, subregion);
      });
   }

   /// <summary>Lists a new file in the world and starts its document.</summary>
   /// <param name="kind">"maps" or "tilesets".</param>
   /// <param name="name">Its name.</param>
   /// <param name="schema">Its schema.</param>
   /// <param name="data">What it starts with.</param>
   /// <param name="also">Changes the world makes with it, or null.</param>
   private Document add(string kind, string name, string schema, JsonObject data, Action? also = null)
   {
      if (name.Length == 0 || name.Contains('/') || name.Contains(':') || name.Contains('\\'))
      {
         throw new DocumentError("names have no '/', '\\' or ':'");
      }

      if (names(kind).Contains(name))
      {
         throw new DocumentError($"the world already has a {kind[..^1]} {JsonText.repr(name)}");
      }

      string relative = $"{kind}/{name}.json";
      string path = resolve(relative);

      if (documents.ContainsKey(path) || File.Exists(path))
      {
         throw new DocumentError($"{relative} already exists");
      }

      file.edit($"Add {kind[..^1]}", () =>
      {
         file.data.child_or_new(kind)[name] = relative;
         also?.Invoke();
      });

      return start(path, schema, data);
   }

   /// <summary>Starts the document of a map or tileset the world lists already, with what it holds.</summary>
   /// <exception cref="DocumentError">Its file exists.</exception>
   internal Document adopt(string kind, string name, JsonObject data)
   {
      string path = path_of(kind, name);
      return is_taken(path) ? throw new DocumentError($"{Path.GetFileName(path)} already exists")
                            : start(path, kind == "maps" ? MAP_SCHEMA : TILESET_SCHEMA, data);
   }

   /// <summary>Starts the document of a file that is written with the next save.</summary>
   private Document start(string path, string schema, JsonObject data)
   {
      Document document = new(data, path, schema);
      document.mark_unsaved();
      EditGroup.current?.on_rollback(() =>
      {
         documents.Remove(path);
         workspace?.forget(document);
      });
      return keep(path, workspace?.adopt(document, this) ?? document);
   }

   private Document keep(string path, Document document)
   {
      // A change to a tileset may renumber the maps that use all of it: they are undone together.
      document.groups_edits |= document.schema == TILESET_SCHEMA;
      return documents[path] = document;
   }

   private static JsonObject new_map(string name, IEnumerable<string> tilesets)
   {
      return new JsonObject
      {
         ["schema"] = MAP_SCHEMA,
         ["id"] = name,
         ["tilesets"] = new JsonArray(tilesets),
         ["layers"] = new JsonArray(DEFAULT_LAYERS.Select(layer => new JsonObject
         {
            ["bg"] = (long)layer.bg,
            ["priority"] = (long)layer.priority,
            ["content"] = LAYER_CONTENT,
            ["purpose"] = layer.purpose,
         })),
         ["metatiles"] = new JsonArray(),
         ["chunks"] = new JsonArray(),
         ["border"] = new JsonObject
         {
            ["size"] = new JsonArray([1L, 1L]),
            ["layers"] = new JsonArray(DEFAULT_LAYERS.Select(_ => new JsonArray([null]))),
         },
      };
   }

   private List<string> names(string kind) => file.data.child(kind)?.Keys.ToList() ?? [];

   private string resolve(string relative)
   {
      return Path.GetFullPath(Path.Combine(Path.GetDirectoryName(file.path)!, relative));
   }

   private Document document(string kind, string name, string schema)
   {
      string relative = file.data.child(kind)?.text(name) ??
                        throw new DocumentError($"the world has no {kind[..^1]} {JsonText.repr(name)}");
      string path = resolve(relative);

      if (documents.TryGetValue(path, out Document? found))
      {
         return found;
      }

      if (File.Exists(path))
      {
         return keep(path, workspace?.open(path, schema, this) ?? Document.open(path, schema));
      }

      // Listed but never written (an earlier save failed): it starts empty and is written with the next save.
      return start(path, schema, schema == MAP_SCHEMA ? new_map(name, []) : new_tileset(name));
   }

   // -- compiling -------------------------------------------------------------------------------------------------

   /// <summary>A tileset, compiled once per change of its manifest or its images.</summary>
   public Compiled<Tileset> compiled_tileset(string name)
   {
      // Only compiles that went through are kept, so the tileset's file could be read.
      if (tileset_cache.TryGetValue(name, out var hit) && hit.key == tileset_key(name, hit.result.value))
      {
         return hit.result;
      }

      Compiled<Tileset> result = attempt(
         () => TilesetCompiler.compile(name, tileset(name).path, tileset(name).data, tileset(name).pending));

      // A failed compile may be waiting for an image to be fixed, so it is not kept.
      if (result.value is null)
      {
         tileset_cache.Remove(name);
      }
      else
      {
         tileset_cache[name] = (tileset_key(name, result.value), result);
      }

      return result;
   }

   /// <summary>
   /// A map as the compilers read it: with the rules its levels give it when the world has a worlds tree, else its
   /// manifest as it is.
   /// </summary>
   /// <exception cref="ManifestError">The tree, or a value of the map only the tree reads, breaks a rule.</exception>
   public JsonObject resolved_map(string name)
   {
      if (tree_cache is not { } kept || kept.revision != file.revision)
      {
         kept = (file.revision, WorldTree.read(file.data, map_names));
         tree_cache = kept;
      }

      Document source = map(name);
      return kept.tree?.resolved_map(name, source.data, source.path, Path.GetFullPath(file.path)) ?? source.data;
   }

   /// <summary>A map, compiled against the tilesets it draws from.</summary>
   public Compiled<CompiledMap> compiled_map(string name)
   {
      Document source = map(name);
      List<Compiled<Tileset>> compiled = tilesets_of(source.data).Distinct().Select(compiled_tileset).ToList();

      if (compiled.Find(c => c.error is not null) is { } failed)
      {
         // The engine resolves the tree before it reads a tileset, so the tree's errors come first.
         return new Compiled<CompiledMap>(null, attempt(() => resolved_map(name)).error ?? failed.error);
      }

      Dictionary<string, Tileset> tilesets = compiled.ToDictionary(c => c.value!.name, c => c.value!);
      string key = string.Join('|', tilesets.Values.Select(t => tileset_key(t.name, t))
                                            .Append($"{source.revision}").Append($"{file.revision}"));

      if (map_cache.TryGetValue(name, out var hit) && hit.key == key)
      {
         return hit.result;
      }

      Compiled<CompiledMap> result = attempt(
         () => MapCompiler.compile(name, resolved_map(name), tilesets, MapCompiler.rules_of(file.data)));
      map_cache.Remove(name);
      map_cache.Add(name, (key, result));

      if (map_cache.Count > MAP_CACHE_SIZE)
      {
         map_cache.RemoveAt(0);
      }

      return result;
   }

   /// <summary>
   /// A map without cells whose dictionary is every metatile of a tileset, for pickers. A fixed tileset's metatiles
   /// may draw tiles other tilesets place, so it is compiled with the tilesets the edited map loads.
   /// </summary>
   public Compiled<CompiledMap> compiled_preview(string name, IReadOnlyList<string> context)
   {
      Compiled<Tileset> own = compiled_tileset(name);

      if (own.value is not Tileset wanted)
      {
         return new Compiled<CompiledMap>(null, own.error);
      }

      List<Tileset> loaded = [wanted];

      if (wanted.place is not null)
      {
         loaded = context.Append(name).Distinct().Select(t => compiled_tileset(t).value).OfType<Tileset>()
                         .Where(t => t.place is not null).ToList();
      }

      JsonObject preview = new()
      {
         ["schema"] = MAP_SCHEMA,
         ["tilesets"] = new JsonArray(loaded.Select(t => t.name)),
         ["metatiles"] = new JsonArray(wanted.metatiles.Keys.Select(m => $"{name}/{m}")),
      };

      return attempt(() => MapCompiler.compile($"{name} preview", preview, loaded.ToDictionary(t => t.name),
                                               MapCompiler.rules_of(file.data)));
   }

   /// <summary>What a tileset's pictures depend on: it changes whenever they may have to be drawn again.</summary>
   public string tileset_key(string name)
   {
      return compiled_tileset(name) is { value: Tileset compiled } ? tileset_key(name, compiled) : $"{name}: broken";
   }

   /// <summary>What a tileset's compile depends on: its revision and its images' file times.</summary>
   private string tileset_key(string name, Tileset? compiled)
   {
      IEnumerable<long> times = compiled?.files.Select(path => File.GetLastWriteTimeUtc(path).Ticks) ?? [];
      return $"{name}:{tileset(name).revision}:{string.Join(',', times)}";
   }

   /// <summary>Runs a compile, turning a broken manifest into a message.</summary>
   private static Compiled<T> attempt<T>(Func<T> compile) where T : class
   {
      try
      {
         return new Compiled<T>(compile(), null);
      }
      catch (Exception e) when (e is ManifestError or DocumentError or JsonException or IOException or
                                     UnauthorizedAccessException)
      {
         return new Compiled<T>(null, e.Message);
      }
   }
}
