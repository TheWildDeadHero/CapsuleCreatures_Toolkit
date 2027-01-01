using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>What a rename means for the data of the game's plugins.</summary>
/// <param name="kind">The kind of the entry, or a list of the battle context.</param>
/// <param name="old">Its name.</param>
/// <param name="name">Its new name, or null to only look for uses.</param>
/// <param name="label">The label of edits.</param>
/// <returns>What uses it.</returns>
internal delegate IReadOnlyList<string> PluginFollower(string kind, string old, string? name, string label);

/// <summary>A battle manifest still in one file: its structure has to move to a file of its own first.</summary>
internal sealed class NeedsSplitException(string path, IReadOnlyList<string> keys) : DocumentError(
   $"{Path.GetFileName(path)}: single-file battle data (the structure keys {string.Join(", ", keys)} are inline); " +
   $"split it into {Path.GetFileName(path)} + {BattleSource.structure_file_for(Path.GetFileName(path))} " +
   $"(capsule-studio battle {path} split) to open it")
{
   /// <summary>The manifest.</summary>
   public string path { get; } = path;
}

/// <summary>A game's battle data open for editing: content, structure, ruleset and effect sources.</summary>
internal sealed class BattleProject
{
   public const string RULESET_FILE = "ruleset.json";
   public const string STRUCTURE_FILE = "structure.json";
   public const string EFFECTS = "effects";
   public const string EFFECT_SCHEMA = "capsule.effect-source/1";
   public const string EFFECT_SUFFIX = ".ceffect";

   private static readonly HashSet<string> structure_keys = [.. BattleSource.STRUCTURE_KEYS];

   private readonly object owner;
   private readonly Dictionary<string, (string revisions, BattleInfo? battle, string? problem)> compiled = [];

   private BattleProject(Document battle, Document ruleset, Document structure,
                         OrderedDictionary<string, Document> effects, Workspace workspace, object owner)
   {
      this.battle = battle;
      this.ruleset = ruleset;
      this.structure = structure;
      this.effects = effects;
      this.workspace = workspace;
      this.owner = owner;
      battle.partners.Clear();
      battle.partners.Add(structure);
      structure.partners.Clear();
      structure.partners.Add(battle);

      foreach (Document document in new[] { battle, ruleset, structure })
      {
         document.groups_edits = true;
      }
   }

   /// <summary>Lets the plugins' data follow renames; null in a game without plugins.</summary>
   public PluginFollower? plugins { get; init; }

   /// <summary>The game's documents.</summary>
   public Workspace workspace { get; }

   /// <summary>Other files of the game that followed a rename.</summary>
   public OrderedDictionary<string, Document> followers { get; } = [];

   /// <summary>The content: types, moves, creatures, parties.</summary>
   public Document battle { get; }

   /// <summary>The formulas and pipelines.</summary>
   public Document ruleset { get; }

   /// <summary>The structure: the stats, the record, the chart, the turn.</summary>
   public Document structure { get; }

   /// <summary>The effect sources by the paths the battle lists.</summary>
   public OrderedDictionary<string, Document> effects { get; internal set; }

   /// <summary>The bench scenarios that are open, by path.</summary>
   public OrderedDictionary<string, Document> scenarios { get; } = [];

   /// <summary>The battle's own files.</summary>
   public IReadOnlyList<Document> documents => [battle, ruleset, structure, .. effects.Values];

   /// <summary>Everything edited with the battle.</summary>
   public IReadOnlyList<Document> edited_documents => [.. documents, .. scenarios.Values, .. followers.Values];

   /// <summary>The names of the growth curves.</summary>
   public List<string> growth_names => structure.data.child("growth")?.Keys.ToList() ?? [];

   /// <summary>A text that differs when a document changed.</summary>
   public string revisions => string.Join(' ', documents.Select(one => one.revision)) + " " + effects.Count;

   /// <summary>The scripts manifest of the game, if it has one.</summary>
   public string? scripts_file => game_file("scripts");

   /// <summary>Opens a battle.</summary>
   /// <param name="path">Its manifest.</param>
   /// <param name="workspace">The files the pages share.</param>
   /// <param name="owner">Who holds them.</param>
   /// <param name="plugins">Lets the plugins' data follow renames, or null.</param>
   public static BattleProject open(string path, Workspace workspace, object owner, PluginFollower? plugins = null)
   {
      Document battle = workspace.open(path, BattleSource.SCHEMA, owner);

      if (battle.data.text(BattleSource.RULESET) is not string rules)
      {
         throw new DocumentError($"{path}: ruleset must name a {Compilers.Rulesets.RulesetCompiler.SCHEMA} file");
      }

      string rules_path = PathText.real(Path.Combine(battle.folder, rules));
      Document ruleset = File.Exists(rules_path) || workspace.find(rules_path) is not null
         ? workspace.open(rules_path, Compilers.Rulesets.RulesetCompiler.SCHEMA, owner)
         : started(new Document(BlankBattle.ruleset, rules_path, Compilers.Rulesets.RulesetCompiler.SCHEMA));
      Document structure = open_structure(battle, path, open);
      OrderedDictionary<string, Document> effects = [];

      if (battle.data.ContainsKey(EFFECTS) && battle.data.array(EFFECTS) is null)
      {
         throw new DocumentError($"{path}: {EFFECTS} must list effect sources (paths ending in {EFFECT_SUFFIX})");
      }

      foreach (object? listed in battle.data.array(EFFECTS) ?? [])
      {
         string file = named_file(battle, listed, EFFECTS);
         string name = (string)listed!;

         if (!name.EndsWith(EFFECT_SUFFIX, StringComparison.Ordinal))
         {
            throw new DocumentError($"{path}: effect sources end in {EFFECT_SUFFIX}, got {JsonText.repr(name)}");
         }

         effects[name] = !effects.ContainsKey(name) ? open(file, EFFECT_SCHEMA)
            : throw new DocumentError($"{path}: {name} is listed twice");
      }

      return new BattleProject(battle, ruleset, structure, effects, workspace, owner) { plugins = plugins };

      Document open(string file, string schema)
      {
         return File.Exists(file) || workspace.find(file) is not null
            ? workspace.open(file, schema, owner, schema == EFFECT_SCHEMA ? open_source : null)
            : started(schema == EFFECT_SCHEMA ? Document.of_text(file, schema, "") : Document.create(file, schema));
      }

      Document started(Document made)
      {
         made.mark_unsaved();
         return workspace.adopt(made, owner);
      }
   }

   /// <summary>Starts battle data: writes a neutral battle, its structure and its ruleset beside each other.</summary>
   /// <param name="path">The battle manifest to write.</param>
   /// <param name="name">The battle's name.</param>
   public static void create(string path, string name = "battle")
   {
      string folder = Path.GetDirectoryName(Path.GetFullPath(path))!;
      string structure = Path.Combine(folder, STRUCTURE_FILE);
      string ruleset = Path.Combine(folder, RULESET_FILE);

      if (new[] { path, structure, ruleset }.FirstOrDefault(File.Exists) is string taken)
      {
         throw new DocumentError($"{taken} already exists");
      }

      Directory.CreateDirectory(folder);
      JsonObject battle = BlankBattle.battle;
      battle["id"] = name;
      JsonText.save(structure, BlankBattle.structure);
      JsonText.save(ruleset, BlankBattle.ruleset);
      JsonText.save(path, battle);
   }

   /// <summary>The document that holds a key: the structure or the content.</summary>
   public Document part_of(string key) => structure_keys.Contains(key) ? structure : battle;

   /// <summary>The data that holds a key.</summary>
   public JsonObject data_of(string key) => part_of(key).data;

   /// <summary>Everything the content and the structure say, in one object; the values are the live ones.</summary>
   public JsonObject merged() => BattleSource.merge(battle.data, structure.data);

   /// <summary>Changes the battle as one step to undo.</summary>
   public void edit(string label, Action change) => EditGroup.run(label, () => battle.edit(label, change));

   /// <summary>The names of a kind's entries.</summary>
   public List<string> names(string kind)
   {
      return data_of(kind).objects(kind).Select(one => one.text(Given.NAME) ?? "?").ToList();
   }

   /// <summary>An effect source.</summary>
   public Document effect_source(string name)
   {
      return effects.TryGetValue(name, out Document? found) ? found
         : throw new DocumentError($"no effect source {JsonText.repr(name)} (sources: " +
                                   $"{(effects.Count > 0 ? string.Join(", ", effects.Keys) : "none")})");
   }

   /// <summary>Opens an effect source that is not written yet.</summary>
   internal Document start_source(string name)
   {
      Document source = Document.of_text(PathText.real(Path.Combine(battle.folder, name)), EFFECT_SCHEMA, "");
      source.mark_unsaved();
      return workspace.adopt(source, owner);
   }

   /// <summary>A bench scenario, opened with the battle.</summary>
   public Document scenario(string path, Func<string, string, Document> opener)
   {
      string full = PathText.real(path);

      if (!scenarios.TryGetValue(full, out Document? found))
      {
         scenarios[full] = found = workspace.open(full, "capsule.bench/1", owner, opener);
      }

      return found;
   }

   /// <summary>Another file of the game that follows the battle's renames; saved with the battle.</summary>
   public Document follower(string path, string schema)
   {
      string full = PathText.real(path);

      if (!followers.TryGetValue(full, out Document? found))
      {
         followers[full] = found = workspace.open(full, schema, owner);
      }

      return found;
   }

   /// <summary>Holds a file that followed a rename, so it is saved with the battle and undone with it.</summary>
   public void follow(Document changed) => followers[changed.path] = workspace.adopt(changed, owner);

   /// <summary>One of the game's files, by its key in the project manifest.</summary>
   public string? game_file(string key)
   {
      try
      {
         return Projects.GameProject.find(battle.path) is string project &&
                Pages.ProjectManifest.files_of(Pages.ProjectManifest.open(project)).TryGetValue(key,
                                                                                                out string? file) &&
                File.Exists(file) ? file : null;
      }
      catch (DocumentError)
      {
         return null;
      }
   }

   /// <summary>Compiles the battle as it is now; the result is kept until something changes.</summary>
   /// <param name="platform">The platform whose limits hold, or null.</param>
   /// <returns>The battle, or what is wrong with it.</returns>
   public (BattleInfo? battle, string? problem) compile(string? platform = null)
   {
      string now = revisions;

      if (!compiled.TryGetValue(platform ?? "", out (string revisions, BattleInfo? battle, string? problem) kept) ||
          kept.revisions != now)
      {
         kept = (now, null, null);

         try
         {
            kept.battle = compile_with(options_for(platform));
         }
         catch (ManifestError error)
         {
            kept.problem = error.Message;
         }

         compiled[platform ?? ""] = kept;
      }

      return (kept.battle, kept.problem);
   }

   /// <summary>The compiled battle.</summary>
   /// <exception cref="DocumentError">It does not compile.</exception>
   public BattleInfo compiled_or_throw() => compile() is (BattleInfo good, _) ? good
      : throw new DocumentError(compile().problem ?? "");

   /// <summary>What is wrong with the battle in the middle of an edit, or null.</summary>
   public string? problem_now() => problem_of(options_for(null));

   /// <summary>What is wrong with the battle on each of the game's platforms.</summary>
   public List<string> target_problems()
   {
      try
      {
         return targets().Select(one => (platform: one, compile(one).problem)).Where(one => one.problem is not null)
                         .Select(one => $"{one.platform}: {one.problem}").ToList();
      }
      catch (DocumentError error)
      {
         return [error.Message];
      }
   }

   /// <summary>The platforms the game is made for.</summary>
   public List<string> targets() => Structure.Targets.of(battle.path);

   /// <summary>What is wrong with a changed copy of the battle.</summary>
   internal string? problem_of(BattleOptions options)
   {
      try
      {
         compile_with(options);
         return null;
      }
      catch (ManifestError error)
      {
         return error.Message;
      }
   }

   /// <summary>How the battle compiles: with the open documents instead of their files.</summary>
   internal BattleOptions options_for(string? platform, JsonObject? content = null,
                                      JsonObject? changed_structure = null)
   {
      Dictionary<string, object?> sources = new()
      {
         [PathText.real(battle.path)] = content ?? battle.data,
         [PathText.real(ruleset.path)] = ruleset.data,
         [PathText.real(structure.path)] = changed_structure ?? structure.data,
      };

      foreach (Document source in effects.Values)
      {
         sources[PathText.real(source.path)] = source.data.text("text") ?? "";
      }

      Text.CodePage page = Projects.GameTexts.page_for(battle.path);
      return new BattleOptions { sources = sources, platform = platform, page = page, scripts = scripts_file };
   }

   /// <summary>Encodes texts as the battle does: with the game's code page, its words and its placeholders.</summary>
   internal BattleTexts texts()
   {
      Text.CodePage page = Projects.GameTexts.page_for(battle.path);
      JsonObject terms;
      IReadOnlyDictionary<string, int>? placeholders = null;

      try
      {
         terms = BattleMessages.compile_terms(data_of("terms").get("terms", new JsonObject()), "terms");
      }
      catch (ManifestError)
      {
         terms = BattleMessages.compile_terms(new JsonObject(), "terms");
      }

      try
      {
         placeholders = new OpenFiles(workspace).reading(
            () => BattleCompiler.placeholders_of(scripts_file, page, Path.GetFileName(battle.path)));
      }
      catch (ManifestError)
      {
         // The compile says what is wrong with them.
      }

      return new BattleTexts(page, terms, placeholders);
   }

   private BattleInfo compile_with(BattleOptions options)
   {
      return new OpenFiles(workspace).reading(() => BattleCompiler.compile(battle.path, options));
   }

   private static Document open_source(string path, string schema)
   {
      try
      {
         return Document.of_text(path, schema, File.ReadAllText(path, new System.Text.UTF8Encoding(false, true)));
      }
      catch (System.Text.DecoderFallbackException error)
      {
         throw new DocumentError($"{path}: not UTF-8 text ({error.Message})");
      }
   }

   private static Document open_structure(Document battle, string path, Func<string, string, Document> open)
   {
      if (battle.data.get(BattleSource.STRUCTURE) is null)
      {
         List<string> inline = BattleSource.STRUCTURE_KEYS.Where(battle.data.ContainsKey).ToList();
         throw inline.Count > 0 ? new NeedsSplitException(battle.path, inline)
            : new DocumentError($"{path}: {BattleSource.STRUCTURE} must name a {BattleSource.STRUCTURE_SCHEMA} file");
      }

      return open(named_file(battle, battle.data[BattleSource.STRUCTURE], BattleSource.STRUCTURE),
                  BattleSource.STRUCTURE_SCHEMA);
   }

   private static string named_file(Document battle, object? relative, string what)
   {
      return relative is string text && Given.is_filled(text) && !text.StartsWith('/') && !Path.IsPathRooted(text)
         ? PathText.real(Path.Combine(battle.folder, text))
         : throw new DocumentError($"{Path.GetFileName(battle.path)}: {what} must be a path relative to it, got " +
                                   JsonText.repr(relative));
   }
}
