using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Extensions;

/// <summary>Reads and checks manifests of commands (the engine's tools/vm_ext.py).</summary>
internal static partial class VmManifestReader
{
   private const string SCHEMA = "capsule.vm-ext/1";
   private const string ANIM = "anim";
   private const string GENERIC = "generic";
   private const string NATIVE = "native";
   private const string ARGS = "args";
   private const long OPCODE_MAX = 0xFF;
   private const long NATIVE_ID_MAX = 0xFFFF;
   private const int FIRST_ANIM_OPCODE = 0x40;
   private const string DEFAULT_REF = "variable";

   private static readonly string[] machines = [VmManifest.SCRIPT, "battle", ANIM, "effect", "seq", "screen-task"];
   private static readonly string[] kinds = [GENERIC, "alias", NATIVE];
   private static readonly string[] parities = ["pending", "proven"];
   private static readonly string[] ref_kinds = ["code", DEFAULT_REF, "table", "value"];

   private static readonly Dictionary<string, int> operand_bytes = new()
   {
      ["u8"] = 1, ["s8"] = 1, ["u16"] = 2, ["s16"] = 2, ["u32"] = 4, ["code"] = 4, ["ref"] = 4, ["battler"] = 1,
      ["string"] = 2, ["template"] = 2, ["task"] = 2, ["sound_task"] = 2, ["callback"] = 2, ["data"] = 2, [ARGS] = 0,
   };

   /// <summary>Reads manifests that are used together.</summary>
   /// <exception cref="ManifestError">One is wrong, or two want the same numbers.</exception>
   public static List<VmManifest> read_all(IEnumerable<string> paths)
   {
      List<VmManifest> all = paths.Select(read).ToList();

      for (int i = 0; i < all.Count; i++)
      {
         foreach (VmManifest other in all.Skip(i + 1).Where(one => one.key == all[i].key))
         {
            check_apart(all[i], other);
         }
      }

      return all;
   }

   /// <summary>A command's number as it is shown.</summary>
   public static string shown(long id) => $"0x{id:x2}";

   /// <summary>A reference's number, checked.</summary>
   /// <exception cref="ManifestError">It is no reference.</exception>
   public static void check_ref(JsonObject given)
   {
      const long PAYLOADS = 1L << 28;
      const long MOST_ID = 0xFFF;
      const long MOST_OFFSET = 0xFFFF;
      object? kind = given.get("kind", DEFAULT_REF);
      long id = whole(given.get("id", 0L), "id");
      long offset = whole(given.get("offset", 0L), "offset");
      long at = kind is long number ? number : Checks.position(ref_kinds, kind);

      if (at < 0 && kind is not long)
      {
         throw new ManifestError(JsonText.repr(kind));
      }

      if (at == 0 || at == ref_kinds.Length - 1)
      {
         if (id is < 0 or >= PAYLOADS)
         {
            throw new ManifestError($"reference payload {id} out of range");
         }
      }
      else if (id is < 0 or > MOST_ID || offset is < 0 or > MOST_OFFSET)
      {
         throw new ManifestError($"reference id {id} or offset {offset} out of range");
      }
   }

   private static void check_apart(VmManifest a, VmManifest b)
   {
      long first = Math.Max(a.space.first, b.space.first);
      long last = Math.Min(a.space.last, b.space.last);

      if (first <= last)
      {
         throw new ManifestError($"{a.file} and {b.file} both claim {a.vm} opcodes {shown(first)}-{shown(last)}");
      }

      foreach (int id in a.ops.Keys.Where(b.ops.ContainsKey))
      {
         throw new ManifestError($"{a.file} and {b.file} both declare {a.vm} opcode {shown(id)}");
      }
   }

   private static VmManifest read(string path)
   {
      JsonObject raw = JsonText.load(path);
      string where = Path.GetFileName(path);

      if (raw.text("schema") != SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be {SCHEMA}");
      }

      if (raw.text("vm") is not string vm || !machines.Contains(vm))
      {
         throw new ManifestError($"{where}: vm must be one of {string.Join(", ", machines)}");
      }

      string table = Checks.shown(raw.get("table", VmManifest.MAIN_TABLE));
      VmManifest made = new()
      {
         path = path, vm = vm, table = table, name = Checks.shown(raw.get("name",
                                                                          Path.GetFileNameWithoutExtension(path))),
         space = space_of(raw, most_id(vm, table), where), refs = refs_of(raw, where),
         dispatch = part(raw, "dispatch", where),
      };

      foreach (object? entry in items(raw, "ops", where))
      {
         add(made, raw, given_op(entry, where), where);
      }

      foreach (VmOp one in made.ops.Values.Where(one => one.steps.Count > 0))
      {
         VmSteps.check(one, made);
      }

      return made;
   }

   private static (long first, long last) space_of(JsonObject raw, long most, string where)
   {
      JsonObject space = part(raw, "space", where);
      long first = whole(space.get("first", 0L), "first");
      long last = whole(space.get("last", most), "last");
      return first >= 0 && first <= last && last <= most ? (first, last)
         : throw new ManifestError($"{where}: opcode space {first}-{last} out of range");
   }

   private static HashSet<string> refs_of(JsonObject raw, string where)
   {
      JsonObject refs = part(raw, "refs", where);

      foreach (object? one in refs.Values)
      {
         if (one is JsonObject made)
         {
            check_ref(made);
         }
         else
         {
            whole(one, "refs");
         }
      }

      return [.. refs.Keys];
   }

   private static void add(VmManifest made, JsonObject manifest, JsonObject entry, string where)
   {
      VmOp op = read_op(entry, manifest, made, where);
      string called = $"{where}: op {op.name} ({shown(op.id)})";
      bool is_generic = made.vm == ANIM && op.id < FIRST_ANIM_OPCODE;

      if (made.ops.ContainsKey(op.id) || made.ops.Values.Any(one => one.name == op.name))
      {
         throw new ManifestError($"{called} is a duplicate id or name");
      }

      if (is_generic && !op.overrides)
      {
         throw new ManifestError($"{called} is a generic opcode: mark it override");
      }

      if (!is_generic && (op.id < made.space.first || op.id > made.space.last))
      {
         throw new ManifestError($"{called} lies outside the space {shown(made.space.first)}-{shown(made.space.last)}");
      }

      made.ops[op.id] = op;

      if (entry.get("sub_ops") is not null)
      {
         add_inner(made, manifest, op, part(entry, "sub_ops", where), where);
      }
   }

   private static void add_inner(VmManifest made, JsonObject manifest, VmOp op, JsonObject inner, string where)
   {
      object? selector = inner.get("selector");

      if (!op.operands.Any(one => one.name == selector as string))
      {
         throw new ManifestError(
            $"{where}: op {op.name}: sub_ops selector {JsonText.repr(selector)} is not one of its operands");
      }

      HashSet<int> seen = [];

      foreach (object? entry in items(inner, "ops", where))
      {
         VmOp child = read_op(given_op(entry, where), manifest, made, $"{where}: {op.name}");

         if (!seen.Add(child.id))
         {
            throw new ManifestError($"{where}: {op.name}: sub-op id {child.id} twice");
         }

         made.sub_ops.Add(child);
      }
   }

   private static VmOp read_op(JsonObject raw, JsonObject manifest, VmManifest owner, string where)
   {
      long most = most_id(owner.vm, owner.table);

      if (raw.text("name") is not { Length: > 0 } name || raw.get("id") is not long id || id < 0 || id > most)
      {
         throw new ManifestError($"{where}: an op needs a name and an id 0-{most} ({JsonText.repr(raw)})");
      }

      string label = $"{where}: op {name} ({shown(id)})";

      if (raw.text("kind") is not string kind || !kinds.Contains(kind))
      {
         throw new ManifestError($"{label}: kind must be one of {string.Join(", ", kinds)}");
      }

      (List<VmOperand> operands, int? size) = operands_of(raw, label);
      VmOp made = new()
      {
         id = (int)id, name = name, kind = kind, operands = operands, size = size, raw = raw,
         waits = Checks.is_true(raw.get("waits")), overrides = Checks.is_true(raw.get("override")),
         owner = Checks.shown(raw.get("owner", manifest.get("owner", ""))),
         tier = whole(raw.get("tier", manifest.get("tier", 0L)), "tier"),
         glitch = items(raw, "glitch", label).Select(Checks.shown).ToList(),
      };
      return kind switch
      {
         GENERIC => owner.vm == VmManifest.SCRIPT ? made
            : throw new ManifestError($"{label}: only the {VmManifest.SCRIPT} VM's manifests declare generic ops"),
         NATIVE => native(made, raw, owner.has_script_natives, label),
         _ => alias(made, raw, label),
      };
   }

   private static VmOp native(VmOp op, JsonObject raw, bool is_script, string label)
   {
      VmOp made = op with
      {
         symbol = raw.get("symbol", is_script ? op.name : null) as string ?? "",
         reason = Checks.shown(raw.get("reason", "")).Trim(),
         implemented = Checks.is_true(raw.get("implemented", true)),
      };

      if (!symbols().IsMatch(made.symbol))
      {
         throw new ManifestError($"{label}: a native needs its C++ symbol");
      }

      if (made.reason.Length == 0)
      {
         throw new ManifestError($"{label}: a native needs a reason (why no generic op or alias works)");
      }

      if (raw.get("candidate") is null)
      {
         return made;
      }

      JsonObject candidate = part(raw, "candidate", label);
      made = made with { steps = steps_of(candidate, label),
                        parity = candidate.get("parity", parities[0]) as string ?? "" };
      return parities.Contains(made.parity) ? made
         : throw new ManifestError($"{label}: candidate parity must be one of {string.Join(", ", parities)}");
   }

   private static VmOp alias(VmOp op, JsonObject raw, string label)
   {
      List<JsonObject> steps = steps_of(raw, label);

      if (steps.Count == 0)
      {
         throw new ManifestError($"{label}: an alias needs its steps (expands)");
      }

      return op.size is not null ? op with { steps = steps }
         : throw new ManifestError($"{label}: an alias needs a fixed operand layout (no args list)");
   }

   private static List<JsonObject> steps_of(JsonObject from, string label)
   {
      return items(from, "expands", label).Select(
         one => one as JsonObject ?? throw new ManifestError($"{label}: a step is an object")).ToList();
   }

   private static (List<VmOperand> operands, int? size) operands_of(JsonObject raw, string where)
   {
      List<VmOperand> made = [];
      int? at = 1;

      foreach (object? given in items(raw, "operands", where))
      {
         JsonObject? parts = given as JsonObject;
         string usual = $"op{made.Count + 1}";
         object? name = parts is null ? usual : parts.get("name", usual);
         object? type = parts is null ? given : parts.get("type");

         if (type is not string known || !operand_bytes.TryGetValue(known, out int bytes))
         {
            throw new ManifestError($"{where}: operand {JsonText.repr(name)} has an unknown type " +
                                    $"{JsonText.repr(type)}");
         }

         string called = Checks.shown(name);

         if (made.Any(one => one.name == called))
         {
            throw new ManifestError($"{where}: two operands are named {JsonText.repr(name)}");
         }

         made.Add(new VmOperand(called, known, at));
         at = known == ARGS ? null : at + bytes;
      }

      return (made, at);
   }

   /// <summary>An object of a manifest, empty when it is not stated.</summary>
   /// <exception cref="ManifestError">It is something else.</exception>
   public static JsonObject part(JsonObject from, string key, string where)
   {
      return from.get(key, new JsonObject()) as JsonObject ?? throw new ManifestError($"{where}: {key} must be an " +
                                                                                      $"object");
   }

   /// <summary>Texts of a manifest, none when they are not stated.</summary>
   /// <exception cref="ManifestError">It is something else.</exception>
   public static List<string> texts(JsonObject from, string key, string where)
   {
      return items(from, key, where).Select(
         one => one as string ?? throw new ManifestError($"{where}: {key} must be texts")).ToList();
   }

   private static JsonArray items(JsonObject from, string key, string where)
   {
      return from.get(key, new JsonArray()) switch
      {
         JsonArray made => made,
         "" or JsonObject { Count: 0 } => [],
         _ => throw new ManifestError($"{where}: {key} must be a list"),
      };
   }

   private static JsonObject given_op(object? entry, string where)
   {
      return entry as JsonObject ?? throw new ManifestError($"{where}: an op is an object");
   }

   private static long whole(object? value, string what)
   {
      return value is long number ? number : throw new ManifestError($"{what}: {JsonText.repr(value)} is no whole " +
                                                                     $"number");
   }

   private static long most_id(string vm, string table)
   {
      return vm == VmManifest.SCRIPT && table == VmManifest.NATIVE_TABLE ? NATIVE_ID_MAX : OPCODE_MAX;
   }

   [GeneratedRegex("^[A-Za-z_][A-Za-z0-9_:]*$")]
   private static partial Regex symbols();
}
