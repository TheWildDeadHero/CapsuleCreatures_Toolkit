using System.Text.RegularExpressions;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>A counter box a manifest declares.</summary>
internal sealed record ScriptCounter(string variable, string label);

/// <summary>What a scripts manifest says about the game.</summary>
internal sealed partial record ScriptGame
{
   /// <summary>Key of the record layout file of a game without battle data.</summary>
   public const string LAYOUT_KEY = "record_layout";

   private const string HISTORY_KEY = "save_history";
   private const string HISTORY_FORMAT = "capsule.save_history/1";
   private const int VAR_FIELDS = 4;
   private const int RANGED_FIELDS = 6;

   /// <summary>The variant built.</summary>
   public string variant { get; private init; } = "base";

   /// <summary>The known variants, or null when any name is one.</summary>
   public IReadOnlyList<string>? variants { get; private init; }

   /// <summary><see cref="stack_depth"/> as the manifest writes it.</summary>
   public string stack_depth_text { get; private init; } = "";

   /// <summary>The scripts a build can have running inside each other.</summary>
   public int stack_depth { get; private init; } = ScriptLanguage.DEFAULT_STACK_DEPTH;

   /// <summary>The number of a map's first object.</summary>
   public int first_object { get; private init; }

   /// <summary>The kinds of names besides the engine's.</summary>
   public IReadOnlyList<string> name_kinds { get; private init; } = [];

   /// <summary>The counter boxes.</summary>
   public OrderedDictionary<string, ScriptCounter> counters { get; private init; } = [];

   /// <summary>The statistics, each with its variable or null.</summary>
   public OrderedDictionary<string, string?> stats { get; private init; } = [];

   /// <summary>Whether to warn about flags and variables nothing uses.</summary>
   public bool warns_unused { get; private init; } = true;

   /// <summary>The imported game's glitches, and whether each is kept.</summary>
   public IReadOnlyDictionary<string, bool> glitches { get; private init; } = new Dictionary<string, bool>();

   /// <summary>The battle data, or null without any.</summary>
   public ScriptBattle? battle { get; private init; }

   /// <summary>The bestiary's names, or null without one.</summary>
   public BestiaryNames? bestiary { get; private init; }

   /// <summary>The placeholders and terms.</summary>
   public FieldTexts texts { get; private init; } = null!;

   /// <summary>The creatures' record.</summary>
   public RecordLayout layout => battle?.layout ?? own_layout ?? RecordLayout.engine;

   /// <summary>The creatures' record of a game without battle data, or null.</summary>
   private RecordLayout? own_layout { get; init; }

   /// <summary>Reads a manifest.</summary>
   /// <param name="given">The manifest.</param>
   /// <param name="inputs">What else is known.</param>
   /// <param name="vm">The script machine's table.</param>
   /// <param name="files">Gets the files read.</param>
   /// <exception cref="ScriptError">It breaks a rule.</exception>
   public static ScriptGame read(JsonObject given, ScriptInputs inputs, ScriptVmTable vm, List<string> files)
   {
      JsonObject manifest = given;
      object? wanted = manifest.get("game", "base");
      string variant = wanted as string ?? JsonText.repr(wanted);
      List<string>? variants = manifest.get("games") is not object given_variants ? null
         : (given_variants as JsonArray ?? []).OfType<string>().ToList();

      if (variants is not null && (wanted is not string || !variants.Contains(variant)))
      {
         throw new ScriptError($"game {JsonText.repr(wanted)} is not in games");
      }

      int deepest = vm.constant("kMaxStack");
      ScriptGame found = new()
      {
         variant = variant, variants = variants,
         stack_depth = manifest.get("stack_depth") is true ? 1
            : number(manifest, "stack_depth", ScriptLanguage.DEFAULT_STACK_DEPTH, 1, deepest),
         stack_depth_text = JsonText.repr(manifest.get("stack_depth", (long)ScriptLanguage.DEFAULT_STACK_DEPTH)),
         first_object = number(manifest, "object_base", 0, 0, ScriptLanguage.MAX_OBJECT_BASE),
         name_kinds = read_name_kinds(manifest.get("name_kinds", new JsonArray()), vm),
         counters = read_counters(manifest.get("counters", new JsonObject()), vm),
         stats = read_stats(manifest, vm),
         warns_unused = read_switches(manifest),
         glitches = read_glitches(manifest.get("glitches", new JsonObject())),
         battle = read_battle(manifest, inputs.folder, files),
      };

      string? named = manifest.text("bestiary");

      if (named is null && manifest.get("bestiary") is not null)
      {
         throw new ScriptError("bestiary must name the game's bestiary manifest");
      }

      string? path = inputs.bestiary ?? (named is { Length: > 0 } ? ManifestFiles.join(inputs.folder, named) : null);

      if (path is not null)
      {
         found = found with { bestiary = read_bestiary(path) };
         files.Add(path);
      }

      if (found.battle is null)
      {
         found = found with { own_layout = read_layout(manifest, inputs.folder, files) };
      }

      found = found with { texts = new FieldTexts(manifest, inputs.page, found.layout) };
      check_history(manifest, inputs.folder, files);
      return found;
   }

   /// <summary>The sources a manifest names.</summary>
   /// <exception cref="ScriptError">The manifest is none of scripts, or names them another way.</exception>
   public static List<string> sources_of(JsonObject manifest, IReadOnlySet<string> keys)
   {
      if (manifest.Keys.FirstOrDefault(key => key != "editor" && !keys.Contains(key)) is string unknown)
      {
         throw new ScriptError($"unknown manifest key {JsonText.repr(unknown)}");
      }

      if (manifest.text("schema") != ScriptLanguage.SCHEMA)
      {
         throw new ScriptError($"schema must be '{ScriptLanguage.SCHEMA}'");
      }

      return manifest.get("sources", new JsonArray()) is JsonArray list && list.All(source => source is string)
         ? list.Cast<string>().ToList()
         : throw new ScriptError("sources must be a list of file paths");
   }

   private static int number(JsonObject manifest, string key, long missing, long lowest, long highest)
   {
      return manifest.get(key, missing) is long value && value >= lowest && value <= highest
         ? (int)value
         : throw new ScriptError($"{key} must be {lowest}-{highest}");
   }

   private static List<string> read_name_kinds(object? given, ScriptVmTable vm)
   {
      int most = vm.constant("kMaxGameNameKinds");

      if (given is not JsonArray list || !list.All(kind => kind is string name && lower_name().IsMatch(name)))
      {
         throw new ScriptError("name_kinds must be a list of lower-case names");
      }

      List<string> kinds = list.Cast<string>().ToList();
      IReadOnlyList<string> engine = vm.words("NameKind");

      if (kinds.Distinct().Count() != kinds.Count || kinds.Intersect(engine).Any())
      {
         throw new ScriptError($"name_kinds: each kind once, none of the engine's ({string.Join(", ", engine)})");
      }

      return kinds.Count <= most ? kinds : throw new ScriptError($"name_kinds: at most {most}");
   }

   private static OrderedDictionary<string, ScriptCounter> read_counters(object? given, ScriptVmTable vm)
   {
      int most = vm.constant("kMaxCounters");
      JsonObject all = given as JsonObject ??
         throw new ScriptError("counters must be an object of name -> {\"var\": ..., \"label\": ...}");
      OrderedDictionary<string, ScriptCounter> found = [];

      foreach ((string name, object? value) in all)
      {
         JsonObject? counter = value as JsonObject;

         if (!lower_name().IsMatch(name) || counter?.text("var") is not string variable ||
             counter.get("label", name) is not string label || counter.Keys.Except(["var", "label"]).Any())
         {
            throw new ScriptError($"counters: {JsonText.repr(name)} needs a lower-case name and {{\"var\": NAME}} " +
                                  "(and an optional label)");
         }

         found[name] = new ScriptCounter(variable, label);
      }

      return found.Count <= most ? found : throw new ScriptError($"counters: at most {most}");
   }

   private static OrderedDictionary<string, string?> read_stats(JsonObject manifest, ScriptVmTable vm)
   {
      int most = vm.constant("kMaxStats");
      JsonObject all = manifest.get("stats", new JsonObject()) as JsonObject ??
         throw new ScriptError("stats must be an object of name -> {\"var\": ...}, {\"max\": ...} or {}");

      if (manifest.get("stats_port", false) is not bool)
      {
         throw new ScriptError("stats_port must be true or false");
      }

      OrderedDictionary<string, string?> found = [];

      foreach ((string name, object? value) in all)
      {
         JsonObject? stat = value as JsonObject;

         if (!lower_name().IsMatch(name) || stat is null || stat.Keys.Except(["var", "max"]).Any() ||
             stat.get("var", "") is not string)
         {
            throw new ScriptError($"stats: {JsonText.repr(name)} needs a lower-case name and {{\"var\": NAME}}, " +
                                  "{\"max\": N} or {}");
         }

         if (stat.ContainsKey("max") &&
             (stat.ContainsKey("var") || stat.integer("max", 0) is < 1 or > uint.MaxValue))
         {
            throw new ScriptError($"stats: {JsonText.repr(name)}'s max must be 1 to {uint.MaxValue} on a stat " +
                                  "without a variable (a variable keeps its own range)");
         }

         found[name] = stat.text("var");
      }

      return found.Count <= most ? found : throw new ScriptError($"stats: at most {most}");
   }

   /// <summary>Checks the script machine's switches.</summary>
   /// <param name="given">The manifest's "vm".</param>
   /// <exception cref="ScriptError">There is no such switch or value.</exception>
   public static void check_switches(object? given)
   {
      string known = string.Join(", ", ScriptLanguage.VM_OPTIONS.Keys);
      JsonObject switches = given as JsonObject ??
         throw new ScriptError($"vm must be an object ({known})");

      foreach ((string key, object? value) in switches)
      {
         if (!ScriptLanguage.VM_OPTIONS.TryGetValue(key, out IReadOnlyDictionary<string, int>? options))
         {
            throw new ScriptError($"unknown vm key {JsonText.repr(key)} ({known})");
         }

         if (value is not string word || !options.ContainsKey(word))
         {
            throw new ScriptError($"vm {key} must be {string.Join(" or ", options.Keys)}");
         }
      }
   }

   /// <summary>Checks the script machine's switches, then reads whether to warn about unused names.</summary>
   private static bool read_switches(JsonObject manifest)
   {
      check_switches(manifest.get("vm", new JsonObject()));
      return manifest.get("warn_unused", true) as bool? ??
         throw new ScriptError("warn_unused must be true or false");
   }

   private static Dictionary<string, bool> read_glitches(object? given)
   {
      return given is JsonObject all && all.Values.All(value => value is bool)
         ? all.ToDictionary(glitch => glitch.Key, glitch => (bool)glitch.Value!)
         : throw new ScriptError("glitches must map each glitch id to true (on) or false (off)");
   }

   private static ScriptBattle? read_battle(JsonObject manifest, string folder, List<string> files)
   {
      if (manifest.get("battle") is null)
      {
         return null;
      }

      string named = manifest.text("battle") ?? throw new ScriptError("battle must name the game's battle manifest");

      if (manifest.get(LAYOUT_KEY) is not null)
      {
         throw new ScriptError("a record layout is for a game without battle data: this manifest names \"battle\"");
      }

      ScriptBattle found = ScriptBattle.load(ManifestFiles.join(folder, named));
      files.AddRange(found.files);
      return found;
   }

   private static RecordLayout? read_layout(JsonObject manifest, string folder, List<string> files)
   {
      if (manifest.get(LAYOUT_KEY) is null)
      {
         return null;
      }

      string path = ManifestFiles.join(folder, manifest.text(LAYOUT_KEY) ??
         throw new ScriptError("record_layout must name the game's record layout file"));
      RecordLayout found = ScriptBattle.layout_file(path);
      files.Add(path);
      return found;
   }

   private static BestiaryNames read_bestiary(string path)
   {
      try
      {
         return BestiaryNames.load(path);
      }
      catch (ManifestError e)
      {
         throw new ScriptError($"bestiary: {e.Message}");
      }
   }

   /// <summary>Checks the save shapes recorded for older builds.</summary>
   private static void check_history(JsonObject manifest, string folder, List<string> files)
   {
      if (manifest.get(HISTORY_KEY) is not (null or string))
      {
         throw new ScriptError($"{HISTORY_KEY} must name the save history file");
      }

      string path = ManifestFiles.join(folder, manifest.text(HISTORY_KEY) ??
                                               (manifest.ContainsKey(HISTORY_KEY) ? "None" : $"{HISTORY_KEY}.json"));

      if (!Path.Exists(path))
      {
         return;
      }

      object? given;

      try
      {
         given = ManifestFiles.json(path);
      }
      catch (UnreadableFile e)
      {
         throw new ScriptError($"{path}: {e.Message}");
      }

      if (given is not JsonObject history || history.text("format") != HISTORY_FORMAT ||
          history.array("shapes") is not JsonArray shapes)
      {
         throw new ScriptError($"{path}: not a {HISTORY_FORMAT} file");
      }

      string[] lifetimes = ["permanent", "daily", "area", "map"];
      List<string> banks = [.. lifetimes.Select(life => $"flags.{life}"), .. lifetimes.Select(life => $"vars.{life}"),
                            "names"];

      foreach ((int i, object? entry) in shapes.Index())
      {
         if (entry is not JsonObject shape || shape.text("bank") is not string bank || !banks.Contains(bank) ||
             shape.array("entries") is not JsonArray entries)
         {
            throw new ScriptError($"{path}: shapes[{i}]: a bank ({string.Join(", ", banks)}) and its entries");
         }

         if (bank.StartsWith("vars", StringComparison.Ordinal) &&
             !entries.All(variable => variable is JsonArray { Count: VAR_FIELDS or RANGED_FIELDS }))
         {
            throw new ScriptError($"{path}: shapes[{i}]: variables are [name, offset, width, signed] or [..., lo, hi]");
         }
      }

      files.Add(path);
   }

   [GeneratedRegex(@"\A[a-z_][a-z0-9_]*\z")]
   private static partial Regex lower_name();
}
