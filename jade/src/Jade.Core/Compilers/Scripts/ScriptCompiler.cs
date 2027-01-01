using System.Numerics;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Scripts;

/// <summary>What a compile knows besides the manifest.</summary>
internal sealed record ScriptInputs
{
   /// <summary>The manifest's folder.</summary>
   public string folder { get; init; } = ".";

   /// <summary>Texts of sources that are not saved yet, by the names in the manifest.</summary>
   public IReadOnlyDictionary<string, string> sources { get; init; } = new Dictionary<string, string>();

   /// <summary>The game's assets, or null to leave names of assets unchecked.</summary>
   public ScriptAssets? assets { get; init; }

   /// <summary>The game's world, or null without one.</summary>
   public ScriptWorld? world { get; init; }

   /// <summary>The characters of the texts.</summary>
   public CodePage page { get; init; } = CodePage.DEFAULT;

   /// <summary>The opcodes the game leaves out of its build.</summary>
   public IReadOnlySet<string> excluded { get; init; } = new HashSet<string>();

   /// <summary>The bestiary manifest, or null for the one the scripts manifest names.</summary>
   public string? bestiary { get; init; }
}

/// <summary>A variable as declared.</summary>
internal sealed record VariableRange(BigInteger lowest, BigInteger highest, int width);

/// <summary>
/// Compiles a game's scripts, the same as the engine's tools/script_compiler.py: every message and every byte. This
/// file holds the manifest, the declarations and the operands.
/// </summary>
internal sealed partial class ScriptCompiler
{
   /// <summary>The number that names no variable.</summary>
   private const int NO_VARIABLE = 0xFFFF;

   private const int DEFAULT_LAST_OBJECT = 63;
   private const int MAX_ROUTE_STEPS = 256;

   private static readonly HashSet<string> manifest_keys =
   [
      "schema", "sources", "game", "games", "stack_depth", "assets", "world", "placeholders", "terms", "battle",
      "save_history", "object_base", "warn_unused", "glitches", "vm", "name_kinds", "counters", "stats", "stats_port",
      "bestiary", "record_layout",
   ];

   private readonly ScriptVmTable vm = ScriptVmTable.of_engine();
   private readonly JsonObject manifest;
   private readonly ScriptInputs inputs;
   private readonly List<ScriptMessage> found = [];
   private readonly List<string> read = [];
   private readonly HashSet<(string op, string file, int line)> excluded_sites = [];
   private readonly HashSet<(string kind, string name)> used = [];
   private readonly Dictionary<string, ScriptNode> upper_names = [];
   private readonly List<int> text_pool = [];
   private readonly Dictionary<string, int> text_offsets = [];

   private ScriptGame game = new();
   private ScriptNode? at_statement;
   private bool uses_self;

   /// <summary>Prepares a compile.</summary>
   /// <param name="manifest">The scripts manifest.</param>
   /// <param name="inputs">What else is known.</param>
   public ScriptCompiler(JsonObject manifest, ScriptInputs inputs)
   {
      this.manifest = manifest;
      this.inputs = inputs;
   }

   /// <summary>The messages, in the order they were found.</summary>
   public IReadOnlyList<ScriptMessage> messages => found;

   /// <summary>The files read.</summary>
   public IReadOnlyList<string> files => read;

   /// <summary>The compiled scripts, or null when the compile could not run to its end.</summary>
   public CompiledScripts? result { get; private set; }

   /// <summary>The declared flags.</summary>
   public OrderedDictionary<string, ScriptNode> flags { get; } = [];

   /// <summary>The declared flags in the order of their numbers.</summary>
   public OrderedDictionary<string, ScriptNode> flag_order { get; } = [];

   /// <summary>The declared variables.</summary>
   public OrderedDictionary<string, ScriptNode> variables { get; } = [];

   /// <summary>The variables' ranges.</summary>
   public Dictionary<string, VariableRange> ranges { get; } = [];

   /// <summary>The declared constants.</summary>
   public OrderedDictionary<string, ScriptNode> constants { get; } = [];

   /// <summary>The declared natives.</summary>
   public OrderedDictionary<string, ScriptNode> natives { get; } = [];

   /// <summary>The declared scripts.</summary>
   public OrderedDictionary<string, ScriptNode> scripts { get; } = [];

   /// <summary>What maps run.</summary>
   public OrderedDictionary<string, ScriptNode> maps { get; } = [];

   /// <summary>The named routes.</summary>
   public OrderedDictionary<string, ScriptNode> movements { get; } = [];

   /// <summary>The marts.</summary>
   public OrderedDictionary<string, ScriptNode> marts { get; } = [];

   /// <summary>The game's own route steps.</summary>
   public OrderedDictionary<string, ScriptNode> steps { get; } = [];

   /// <summary>The world's sets of changed cells.</summary>
   public IReadOnlyList<string> override_sets => inputs.world?.field?.override_sets ?? [];

   /// <summary>Where every name is declared.</summary>
   private Dictionary<string, ScriptNode> declared { get; } = [];

   /// <summary>Compiles the scripts a manifest file names.</summary>
   /// <param name="path">The manifest.</param>
   /// <param name="given">What else is known.</param>
   /// <exception cref="UnreadableFile">The manifest cannot be read.</exception>
   public static ScriptCompiler compile(string path, ScriptInputs? given = null)
   {
      JsonObject manifest = ManifestFiles.json(path) as JsonObject ?? [];
      ScriptInputs inputs = (given ?? new ScriptInputs()) with { folder = Path.GetDirectoryName(path) ?? "" };
      return compile(manifest, inputs, (kind, reason) => $"cannot read {kind} manifest: {reason}");
   }

   /// <summary>Compiles the scripts of a manifest.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="inputs">What else is known; the assets and world the manifest names are added.</param>
   /// <param name="unreadable">The message for one of them that cannot be read, from its kind and the reason.</param>
   public static ScriptCompiler compile(JsonObject manifest, ScriptInputs inputs,
                                        Func<string, string, string> unreadable)
   {
      string kind = "assets";

      try
      {
         if (file_of(manifest, "assets") is string assets)
         {
            inputs = inputs with { assets = ScriptAssets.load(ManifestFiles.join(inputs.folder, assets)) };
         }

         kind = "world";

         if (file_of(manifest, "world") is string world)
         {
            inputs = inputs with { world = ScriptWorld.load(ManifestFiles.join(inputs.folder, world)) };
         }
      }
      catch (Exception e) when (e is UnreadableFile or ManifestError)
      {
         ScriptCompiler failed = new(manifest, inputs);
         failed.error(unreadable(kind, e.Message));
         return failed;
      }

      ScriptCompiler compiler = new(manifest, inputs);

      try
      {
         inputs.world?.check(Path.GetFileName(manifest.text("world")!));
      }
      catch (ScriptError e)
      {
         compiler.error(e.Message);
      }

      compiler.run();
      compiler.read.AddRange(new[] { "assets", "world" }.Select(manifest.text).Where(name => name is { Length: > 0 })
                                                         .Select(name => ManifestFiles.join(inputs.folder, name!)));
      compiler.read.AddRange(inputs.world?.files ?? []);
      compiler.read.AddRange(inputs.assets?.files ?? []);
      return compiler;
   }

   private static string? file_of(JsonObject manifest, string key)
   {
      return manifest.get(key) switch
      {
         null or "" or false or 0L or JsonArray { Count: 0 } or JsonObject { Count: 0 } => null,
         string name => name,
         _ => throw new ManifestError($"{key} must be a file name"),
      };
   }

   // -- messages --------------------------------------------------------------------------------------------------

   private void error(string message, ScriptNode? node = null) => report(true, message, node);

   private void warn(string message, ScriptNode? node = null) => report(false, message, node);

   private void report(bool is_error, string message, ScriptNode? node)
   {
      found.Add(new ScriptMessage(is_error, message, node?.file ?? "", node?.line ?? 0, node?.column ?? 0));
   }

   // -- sources ---------------------------------------------------------------------------------------------------

   private List<List<ScriptNode>> parse(IEnumerable<string> sources)
   {
      List<List<ScriptNode>> files = [];

      foreach (string source in sources)
      {
         try
         {
            if (!inputs.sources.TryGetValue(source, out string? text))
            {
               string path = ManifestFiles.join(inputs.folder, source);
               text = ManifestFiles.text(path);
               read.Add(path);
            }

            files.Add(new ScriptParser(vm, text, source).declarations());
         }
         catch (UnreadableFile e)
         {
            string message = e.is_refused ? $"cannot read {source}: {e.reason}" : $"{source} is {e.reason}";
            found.Add(new ScriptMessage(true, message, source, 0, 0));
         }
         catch (ScriptError e)
         {
            found.Add(new ScriptMessage(true, e.Message, e.file, e.line, e.column));
         }
      }

      return files;
   }

   private bool is_selected(ScriptNode node)
   {
      bool negate = node.on("negate");

      if (node.text("glitch") is string glitch)
      {
         if (game.glitches.TryGetValue(glitch, out bool is_on))
         {
            return is_on != negate;
         }

         error($"unknown glitch {JsonText.repr(glitch)} (the manifest's glitches list each glitch the sources name)",
               node);
         return !negate;
      }

      List<string> variants = (List<string>)node["games"]!;

      foreach (string variant in variants.Where(name => game.variants?.Contains(name) == false))
      {
         error($"unknown game {JsonText.repr(variant)} (games: {string.Join(", ", game.variants!)})", node);
      }

      return variants.Contains(game.variant) != negate;
   }

   private IReadOnlyList<ScriptNode> selected_body(ScriptNode node)
   {
      return node.nodes(is_selected(node) ? "body" : "other");
   }

   private void declare(IEnumerable<ScriptNode> items)
   {
      foreach (ScriptNode item in items)
      {
         if (item.kind == "when")
         {
            declare(selected_body(item));
         }
         else if (item.kind == "map_scripts")
         {
            declare_map(item);
         }
         else if (is_new_name(item))
         {
            declare(item);
         }
      }
   }

   private void declare_map(ScriptNode item)
   {
      if (maps.ContainsKey(item.name))
      {
         error($"map_scripts {JsonText.repr(item.name)} appears twice", item);
         return;
      }

      if (inputs.world?.map_names.Contains(item.name) == false)
      {
         error($"map {JsonText.repr(item.name)} is not in the world", item);
      }

      maps[item.name] = item;
   }

   private bool is_new_name(ScriptNode item)
   {
      string shown = JsonText.repr(item.name);
      string upper = item.name.ToUpperInvariant();

      if (declared.TryGetValue(item.name, out ScriptNode? other))
      {
         error($"{shown} is already declared at {other.file}:{other.line}", item);
         return false;
      }

      if (upper_names.TryGetValue(upper, out other))
      {
         error($"{shown} differs from {JsonText.repr(other.name)} ({other.file}:{other.line}) only in case; the IDs " +
               $"header names both {upper}", item);
         return false;
      }

      upper_names[upper] = item;
      declared[item.name] = item;
      return true;
   }

   private void declare(ScriptNode item)
   {
      switch (item.kind)
      {
         case "flag":
            flags[item.name] = item;
            break;

         case "var":
            declare_variable(item);
            break;

         case "const":
            if (!fits(item.number("value")))
            {
               error("constants must fit 32 bits", item);
            }

            constants[item.name] = item;
            break;

         case "native":
            int most = vm.constant("kMaxNativeArgs");

            if (((List<string>)item["params"]!).Count > most)
            {
               error($"a native takes at most {most} arguments", item);
            }

            natives[item.name] = item;
            break;

         case "script":
            scripts[item.name] = item;
            break;

         case "movement":
            movements[item.name] = item;
            break;

         case "mart":
            if (item.nodes("items").Count > ushort.MaxValue)
            {
               error($"a mart lists at most {ushort.MaxValue} items", item);
            }

            marts[item.name] = item;
            break;

         case "step":
            if (steps.Count == MAX_ROUTE_STEPS)
            {
               error($"at most {MAX_ROUTE_STEPS} game route steps", item);
            }

            steps[item.name] = item;
            break;
      }
   }

   private void declare_variable(ScriptNode item)
   {
      (int width, long highest) = ScriptLanguage.TYPES[item.text("type")!];
      VariableRange range = new(0, highest, width);

      if (item.has("from"))
      {
         range = range with { lowest = item.number("from"), highest = item.number("to") };

         if (range.lowest < 0 || range.lowest > range.highest || range.highest > highest)
         {
            error($"range {range.lowest}..{range.highest} does not fit {item.text("type")} (0..{highest})", item);
         }
      }

      ranges[item.name] = range;
      variables[item.name] = item;
   }

   // -- operands --------------------------------------------------------------------------------------------------

   private static bool fits(BigInteger value) => value >= int.MinValue && value <= int.MaxValue;

   /// <summary>The value of a constant operand; null for one read while the script runs.</summary>
   private BigInteger? value(ScriptNode node)
   {
      switch (node.kind)
      {
         case "num":
            return fits(node.number("value")) ? node.number("value") : refused("values must fit 32 bits", node);

         case "constname":
            return constants.TryGetValue(node.name, out ScriptNode? constant) ? constant.number("value")
               : game.bestiary?.constants.TryGetValue(node.name, out int number) == true ? number
               : refused($"unknown constant {JsonText.repr(node.name)}", node);

         case "ref":
            return unchecked((int)key_of(node.text("ref")!, "reference", node));

         case "mapref":
            return inputs.world?.field is not ScriptField field
               ? refused("map(...) needs the world manifest (its map order)", node)
               : number_of(field.maps, node.name) ?? refused($"unknown map {JsonText.repr(node.name)}", node);

         case "levelref":
            return level_value(node);

         case "scriptref":
            if (!scripts.ContainsKey(node.name))
            {
               return refused($"unknown script {JsonText.repr(node.name)}", node);
            }

            used.Add(("script", node.name));
            return scripts.IndexOf(node.name);

         default:
            return null;
      }
   }

   private BigInteger level_value(ScriptNode node)
   {
      string level = node.text("level")!;

      if (inputs.world?.field is not ScriptField field)
      {
         return refused($"{level}(...) needs the world manifest (its worlds tree)", node);
      }

      IReadOnlyDictionary<string, int> names = field.levels[level];
      return names.TryGetValue(node.name, out int index) ? index : refused(
         $"unknown {level} {JsonText.repr(node.name)} (the world's worlds tree names {listed(names.Keys, "none")})",
         node);
   }

   private BigInteger refused(string message, ScriptNode node)
   {
      error(message, node);
      return 0;
   }

   private static BigInteger? number_of(IEnumerable<string> names, string name)
   {
      int index = ScriptVmTable.index_of(names, name);
      return index >= 0 ? index : null;
   }

   private static string listed(IReadOnlyCollection<string> names, string missing)
   {
      return names.Count > 0 ? string.Join(", ", names) : missing;
   }

   private static string listed(IEnumerable<string> names, string missing) => listed(names.ToList(), missing);

   /// <summary>The number of an asset reference; 0 with a message when it is none.</summary>
   private uint key_of(string reference, string what, ScriptNode node)
   {
      try
      {
         return ScriptAssets.key(reference, what);
      }
      catch (ManifestError e)
      {
         error(e.Message, node);
         return 0;
      }
   }

   private static uint map_key(string map) => ScriptAssets.key($"map:{map}", "map");

   /// <summary>Checks an object operand a constant names.</summary>
   private void check_object(ScriptNode target, ScriptNode node, bool may_be_last = false)
   {
      if (value(target) is BigInteger number)
      {
         check_object(number, target, node, may_be_last);
      }
   }

   private void check_object(BigInteger number, ScriptNode target, ScriptNode node, bool may_be_last = false)
   {
      string? word = target.text("obj");

      if (word == "last" && !may_be_last)
      {
         error("last names the object last given a route only in wait_moves", node);
      }

      int first = game.first_object;

      if (word is null && (number < first || number > first + DEFAULT_LAST_OBJECT))
      {
         error($"object {number} is not a local ID ({first}-{first + DEFAULT_LAST_OBJECT}); use self or player for " +
               "those", node);
      }
   }

   private int variable_id(string name, ScriptNode node)
   {
      return id_of("var", "variable", variables, name, node);
   }

   private int flag_id(string name, ScriptNode node)
   {
      return id_of("flag", "flag", flag_order, name, node);
   }

   private int id_of(string kind, string word, OrderedDictionary<string, ScriptNode> all, string name,
                     ScriptNode node)
   {
      int index = all.IndexOf(name);

      if (index < 0)
      {
         error($"unknown {word} {JsonText.repr(name)}", node);
         return 0;
      }

      used.Add((kind, name));
      return index;
   }

   /// <summary>Writes the variable a result goes to, or none.</summary>
   private void emit_result(ScriptEmitter to, ScriptNode node, string part = "result")
   {
      to.u16(node.text(part) is string name ? variable_id(name, node) : NO_VARIABLE);
   }

   private void emit_operand(ScriptEmitter to, ScriptNode node)
   {
      if (node.kind == "query")
      {
         emit_query(to, node);
         return;
      }

      // Constants take the smallest form that holds them.
      switch (value(node))
      {
         case null:
            to.u8(vm.constant("kOpVar"));
            to.u16(variable_id(node.name, node));
            break;

         case BigInteger number when number >= 0 && number <= byte.MaxValue:
            to.u8(vm.constant("kOpConst8"));
            to.u8(number);
            break;

         case BigInteger number when number >= short.MinValue && number <= short.MaxValue:
            to.u8(vm.constant("kOpConst16"));
            to.u16(number);
            break;

         case BigInteger number:
            to.u8(vm.constant("kOpConst32"));
            to.u32(number);
            break;
      }
   }

   private void emit_query(ScriptEmitter to, ScriptNode node)
   {
      to.u8(vm.constant("kOpQuery"));
      to.u8(vm.word("Query", node.text("query")!));

      if (node.node("obj") is not ScriptNode target)
      {
         to.u8(0);
         return;
      }

      BigInteger? number = value(target);

      if (number is null)
      {
         error("a query names its object with self, player or a constant local ID", node);
      }

      check_object(number ?? 0, target, node);
      to.u8(number ?? 0);
   }

   private int pool_text(IReadOnlyList<int> codes)
   {
      string key = string.Join(' ', codes);

      if (!text_offsets.TryGetValue(key, out int offset))
      {
         offset = text_pool.Count;
         text_offsets[key] = offset;
         text_pool.AddRange(codes);
      }

      return offset;
   }

   /// <summary>The codes of a text without placeholders; a message and an empty text when one has no code.</summary>
   private List<int> encode(string text, string what, string where)
   {
      try
      {
         return inputs.page.encode(text, what, new TextRules { markup = false });
      }
      catch (ManifestError e)
      {
         error($"{where}: {e.Message}");
         return [TextCodes.END];
      }
   }

   private void emit_text(ScriptEmitter to, ScriptNode node)
   {
      switch (node.kind)
      {
         case "textbuffer":
            BigInteger index = node.number("index");

            if (index < 0 || index > uint.MaxValue)
            {
               error($"buffer({index}) is past a text buffer's index", node);
            }

            to.u8(vm.constant("kTextBuffer"));
            to.u32(index);
            break;

         case "inline":
            to.u8(vm.constant("kTextInline"));
            to.u32(pool_text(inline_codes(node)));
            break;

         default:
            uint key = key_of(node.text("ref")!, "text", node);

            if (inputs.assets is not null && inputs.assets.kind_of(key) != "text")
            {
               error($"{node.text("ref")} is not a text asset of the game", node);
            }

            to.u8(vm.constant("kTextAsset"));
            to.u32(key);
            break;
      }
   }

   private List<int> inline_codes(ScriptNode node)
   {
      const string WHERE = "text";

      try
      {
         return game.texts.is_declared ? game.texts.encode(node.text("text")!, WHERE)
            : inputs.page.encode(node.text("text"), WHERE, new TextRules { markup = false });
      }
      catch (ManifestError e)
      {
         error(e.Message.Replace($"{WHERE}: ", ""), node);
         return [TextCodes.END];
      }
   }

   // -- conditions ------------------------------------------------------------------------------------------------

   /// <summary>What a condition reads: flags, variables, and what can change without either.</summary>
   private static void add_reads(ScriptNode condition, HashSet<(string kind, string name)> reads)
   {
      switch (condition.kind)
      {
         case "flagc":
            reads.Add(("flag", condition.name));
            break;

         case "selfc":
            reads.Add(("dynamic", "self switches"));
            break;

         case "varop":
            reads.Add(("var", condition.name));
            break;

         case "query":
            reads.Add(("dynamic", condition.text("query")!));
            break;

         case "and" or "or" or "not" or "cmp":
            foreach (ScriptNode part in condition.children)
            {
               add_reads(part, reads);
            }

            break;
      }
   }

   /// <summary>Branches to a label when a condition is met, or when it is not.</summary>
   private void jump(ScriptEmitter to, ScriptNode condition, string label, bool when)
   {
      switch (condition.kind)
      {
         case "not":
            jump(to, condition.node("a")!, label, !when);
            break;

         case "and" or "or":
            // Both parts must agree for "and" to be met and for "or" not to be.
            bool needs_both = condition.kind == "and" == when;
            string end = needs_both ? to.new_label() : label;
            jump(to, condition.node("a")!, end, when != needs_both);
            jump(to, condition.node("b")!, label, when);

            if (needs_both)
            {
               to.place(end);
            }

            break;

         case "flagc":
            to.op(when ? "IfFlagSet" : "IfFlagClear");
            to.u16(flag_id(condition.name, condition));
            to.target(label, condition);
            break;

         case "selfc":
            to.op(when ? "IfSelfSet" : "IfSelfClear");
            to.u8(condition.text("letter")![0] - 'A');
            to.target(label, condition);
            uses_self = true;
            break;

         default:
            compare(to, condition, label, when);
            break;
      }
   }

   private void compare(ScriptEmitter to, ScriptNode condition, string label, bool when)
   {
      string symbol = condition.text("op")!;
      string test = when ? symbol : symbol switch
      {
         "==" => "!=", "!=" => "==", "<" => ">=", "<=" => ">", ">" => "<=", _ => "<",
      };
      ScriptNode left = condition.node("a")!;
      ScriptNode right = condition.node("b")!;
      (BigInteger? a, BigInteger? b) = (value(left), value(right));

      if (a is not null && b is not null)
      {
         bool holds = test switch
         {
            "==" => a == b, "!=" => a != b, "<" => a < b, "<=" => a <= b, ">" => a > b, _ => a >= b,
         };

         if (holds)
         {
            to.op("Goto");
            to.target(label, condition);
         }

         return;
      }

      to.op("IfCompare");
      to.u8(vm.word("Compare", test));
      emit_operand(to, left);
      emit_operand(to, right);
      to.target(label, condition);
   }
}
