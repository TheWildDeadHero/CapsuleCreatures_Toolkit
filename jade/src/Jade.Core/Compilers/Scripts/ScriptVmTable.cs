using System.Collections.Concurrent;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Scripts;

/// <summary>
/// The table of the engine's script machine (src/script/script_vm.json): the opcodes, the words of each kind and the
/// constants. The compiler reads all of them from it, so it follows the engine's version.
/// </summary>
internal sealed class ScriptVmTable
{
   private const string FILE = "src/script/script_vm.json";

   private static readonly ConcurrentDictionary<(string path, DateTime changed), ScriptVmTable> loaded = [];

   private readonly Dictionary<string, byte> codes = [];
   private readonly Dictionary<string, List<JsonObject>> enums = [];
   private readonly Dictionary<string, IReadOnlyList<string>> words_by_enum = [];
   private readonly Dictionary<string, long> constants = [];

   private ScriptVmTable(JsonObject raw)
   {
      ops = raw.array("ops")!.objects().OrderBy(op => op.integer("id", 0)).Select(op => op.text("name")!).ToList();

      for (int i = 0; i < ops.Count; i++)
      {
         codes[ops[i]] = (byte)i;
      }

      foreach (JsonObject entry in raw.array("enums")!.objects())
      {
         enums[entry.text("name")!] = entry.array("values")!.objects().ToList();
         words_by_enum[entry.text("name")!] = enums[entry.text("name")!].Select(v => v.text("word") ?? "").ToList();
      }

      foreach (JsonObject item in raw.array("constants")!.objects().SelectMany(g => g.array("items")!.objects()))
      {
         constants[item.text("name")!] = (long)PythonText.parse_integer(item.text("value")!)!.Value;
      }

      keywords = ScriptLanguage.WORDS.Concat(words("Lifetime")).Concat(ScriptLanguage.TYPES.Keys).ToHashSet();
      queries = with_values("Query", "object").ToDictionary(e => e.word, e => e.value is true);
   }

   /// <summary>The opcodes' names, by their numbers.</summary>
   public IReadOnlyList<string> ops { get; }

   /// <summary>The words that cannot name anything.</summary>
   public IReadOnlySet<string> keywords { get; }

   /// <summary>The game queries, and whether each takes an object.</summary>
   public IReadOnlyDictionary<string, bool> queries { get; }

   /// <summary>How long flags and variables may live; the last kind is never saved.</summary>
   public IReadOnlyList<string> lifetimes => words("Lifetime");

   /// <summary>The table of the engine in use.</summary>
   /// <exception cref="DocumentError">There is no engine, or its table cannot be read.</exception>
   public static ScriptVmTable of_engine()
   {
      string path = Path.Combine(EngineFolder.required, FILE);

      try
      {
         return loaded.GetOrAdd((path, File.GetLastWriteTimeUtc(path)), key => new ScriptVmTable(
                                   JsonText.load(key.path)));
      }
      catch (Exception e) when (e is IOException or System.Text.Json.JsonException or NullReferenceException)
      {
         throw new DocumentError($"cannot read {path}: {e.Message}");
      }
   }

   /// <summary>The number of an opcode.</summary>
   public byte op(string name) => codes[name];

   /// <summary>Whether the engine in use has an operation.</summary>
   public bool has_op(string name) => codes.ContainsKey(name);

   /// <summary>The words of a kind, by their numbers.</summary>
   public IReadOnlyList<string> words(string name) => words_by_enum[name];

   /// <summary>The number of a word of a kind.</summary>
   public int word(string name, string word) => index_of(words_by_enum[name], word);

   /// <summary>A constant.</summary>
   public int constant(string name) => (int)constants[name];

   /// <summary>The words of a kind with one of their values.</summary>
   public IReadOnlyList<(string word, object? value)> with_values(string name, string key)
   {
      return enums[name].Select(v => (v.text("word") ?? "", v.get(key))).ToList();
   }

   /// <summary>The place of a name in a list, or -1.</summary>
   public static int index_of(IEnumerable<string> names, string? name)
   {
      int i = 0;

      foreach (string entry in names)
      {
         if (entry == name)
         {
            return i;
         }

         i++;
      }

      return -1;
   }
}
