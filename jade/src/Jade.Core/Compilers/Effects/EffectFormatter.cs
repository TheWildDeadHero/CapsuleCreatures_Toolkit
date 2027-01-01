using System.Text.RegularExpressions;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectHooks;

namespace Jade.Core.Compilers.Effects;

/// <summary>Writes a syntax tree as effect source in its canonical form.</summary>
internal sealed partial class EffectFormatter
{
   /// <summary>One step of indentation.</summary>
   public const string INDENT = "   ";
   private const string COMMENT = "comment";
   private const int UNARY = 8;

   private static readonly Dictionary<string, int> precedence = new()
   {
      ["or"] = 1, ["and"] = 2, ["=="] = 3, ["!="] = 3, ["<"] = 4, ["<="] = 4, [">"] = 4, [">="] = 4, ["<<"] = 5,
      [">>"] = 5, ["+"] = 6, ["-"] = 6, ["*"] = 7, ["/"] = 7, ["%"] = 7,
   };

   private readonly List<string> lines = [];

   private EffectFormatter()
   {
   }

   /// <summary>The source of a file's tree or of one owner.</summary>
   public static string format(JsonObject tree)
   {
      EffectFormatter formatter = new();
      JsonObject? previous = null;

      foreach (JsonObject item in tree.array("owners")?.objects() ?? [tree])
      {
         bool is_comment = item.text("stmt") == COMMENT;
         bool sticks = previous?.text("stmt") == COMMENT && !is_set(previous, "trailing") && !is_set(previous, "gap");

         if (previous is not null && !(is_comment && is_set(item, "trailing")) && !sticks)
         {
            formatter.lines.Add("");
         }

         if (is_comment)
         {
            formatter.comment(item, 0);
         }
         else
         {
            formatter.owner(item);
         }

         previous = item;
      }

      return formatter.lines.Count > 0 ? string.Join('\n', formatter.lines) + "\n" : "";
   }

   /// <summary>The source of some statements, one level in.</summary>
   public static string format_body(IEnumerable<JsonObject> body)
   {
      EffectFormatter formatter = new();

      foreach (JsonObject statement in body)
      {
         formatter.statement(statement, 0);
      }

      return string.Join('\n', formatter.lines);
   }

   /// <summary>A name in an expression; quoted when it would mean something else.</summary>
   public static string format_name(string name)
   {
      bool plain = identifier().IsMatch(name) && !EffectRefs.BATTLERS.Contains(name) &&
         !EffectRefs.GLOBAL.ContainsKey(name) && name is not ("field" or "side" or "and" or "or" or "not") &&
         !EffectActions.FUNCTIONS.ContainsKey(name);
      return plain ? name : JsonText.format_flat(name);
   }

   /// <summary>A name where only a name can be.</summary>
   public static string format_id(string name) => identifier().IsMatch(name) ? name : JsonText.format_flat(name);

   /// <summary>The source of an expression.</summary>
   /// <param name="node">Its tree.</param>
   /// <param name="level">How tight the operator around it is.</param>
   public static string format_expression(object? node, int level = 0)
   {
      if (EffectNumbers.of(node) is System.Numerics.BigInteger number)
      {
         return number < 0 && level > UNARY ? $"({number})" : number.ToString();
      }

      if (node is not JsonObject entry)
      {
         throw new EffectError($"not an expression: {JsonText.repr(node)}");
      }

      return entry.text("dec") ?? (entry.text("name") is string name ? format_name(name) : null) ??
         entry.text("subject") ?? (entry.ContainsKey("ref") ? format_ref(entry) : null) ??
         (entry.text("call") is string function
            ? $"{function}({string.Join(", ", entry.array("args")!.Select(one => format_expression(one)))})"
            : format_operator(entry, level));
   }

   private static string format_ref(JsonObject entry)
   {
      string name = entry.text("ref")!;
      string text = entry.text("of") is string of ? $"side({of}).{name[(name.IndexOf('.') + 1)..]}" : name;

      if (!entry.TryGetValue("arg", out object? argument))
      {
         return text;
      }

      string shown = argument is string id ? format_id(id) : argument!.ToString()!;
      return entry.ContainsKey("index") ? $"{text}({shown}, {entry["index"]})" : $"{text}({shown})";
   }

   private static string format_operator(JsonObject entry, int level)
   {
      string op = entry.text("op")!;
      JsonArray values = entry.array("args")!;

      if (op is "not" or "neg")
      {
         string inner = format_expression(values[0], UNARY);
         string text = op == "not" ? $"not {inner}" : $"-{inner}";
         return level > UNARY ? $"({text})" : text;
      }

      int own = precedence[op];
      string both = $"{format_expression(values[0], own)} {op} {format_expression(values[1], own + 1)}";
      return level > own ? $"({both})" : both;
   }

   private static bool is_set(JsonObject node, string key) => node.get(key) is true;

   private static string lead(int depth) => string.Concat(Enumerable.Repeat(INDENT, depth));

   private void comment(JsonObject node, int depth)
   {
      string words = node.text("text")!;
      string text = words.Length > 0 ? "# " + words : "#";

      if (is_set(node, "trailing") && lines.Count > 0)
      {
         lines[^1] += INDENT + text;
      }
      else
      {
         lines.Add(lead(depth) + text);
      }
   }

   private void block(string head, JsonArray body, int depth)
   {
      lines.Add(lead(depth) + head);
      open_block(body, depth);
   }

   /// <summary>Adds a body to the last line.</summary>
   private void open_block(JsonArray body, int depth)
   {
      if (body.Count == 0)
      {
         lines[^1] += " {}";
         return;
      }

      lines[^1] += " {";

      foreach (JsonObject one in body.objects())
      {
         statement(one, depth + 1);
      }

      lines.Add(lead(depth) + "}");
   }

   private void if_chain(JsonObject node, int depth, string head)
   {
      string opener = $"{head} {format_expression(node["cond"])}";

      if (head == "if")
      {
         lines.Add(lead(depth) + opener);
      }
      else
      {
         lines[^1] += " " + opener;
      }

      open_block(node.array("then")!, depth);

      if (node.array("else") is not JsonArray other)
      {
         return;
      }

      if (other is [JsonObject inner] && inner.text("stmt") == "if")
      {
         if_chain(inner, depth, "else if");
         return;
      }

      lines[^1] += " else";
      open_block(other, depth);
   }

   private void statement(JsonObject node, int depth)
   {
      string? kind = node.text("stmt");

      switch (kind)
      {
         case COMMENT:
            comment(node, depth);
            break;

         case "if":
            if_chain(node, depth, "if");
            break;

         case "chance":
            int divided = precedence["/"];
            block($"chance {format_expression(node["n"], divided)}/{format_expression(node["m"], divided + 1)}",
                  node.array("body")!, depth);

            if (node.array("else") is JsonArray other)
            {
               lines[^1] += " else";
               open_block(other, depth);
            }

            break;

         case "repeat":
            block($"repeat {format_expression(node["count"])} max {node["max"]}", node.array("body")!, depth);
            break;

         case "for":
            block($"for {node["var"]} in {node["set"]}({node["of"]})", node.array("body")!, depth);
            break;

         default:
            lines.Add($"{lead(depth)}{simple(node, kind)};");
            break;
      }
   }

   private static string simple(JsonObject node, string? kind)
   {
      return kind switch
      {
         "let" => $"let {node["name"]} = {format_expression(node["value"])}",
         "assign" => $"{format_expression(node["target"])} {node["op"]} {format_expression(node["value"])}",
         "call" => $"call {node["sub"]}",
         "yield" or "stop" or "fail" or "return" => kind,
         "ask" => $"ask {node["kind"]} {node["who"]} into {node["into"]}",
         _ when kind is not null && EffectActions.ALL.ContainsKey(kind) => action(node, kind),
         _ => throw new EffectError($"unknown statement {JsonText.repr(kind)}"),
      };
   }

   private static string action(JsonObject node, string kind)
   {
      List<string> words = [kind];

      foreach (ActionPart part in EffectActions.ALL[kind].parts)
      {
         if (part.kind == PartKind.Flags)
         {
            words.AddRange(part.choices!.Where(flag => is_set(node, flag)));
         }
         else if (node.TryGetValue(part.field, out object? value))
         {
            words.AddRange(part.word.Length > 0 ? [part.word, shown(part.kind, value)] : [shown(part.kind, value)]);
         }
      }

      return string.Join(' ', words);
   }

   private static string shown(PartKind kind, object? value)
   {
      return kind switch
      {
         PartKind.Subject or PartKind.Mode or PartKind.SubjectAfterWord => (string)value!,
         PartKind.Side => $"side({value})",
         PartKind.Id or PartKind.OptionalId or PartKind.IdAfterWord => format_id((string)value!),
         PartKind.Expressions => string.Join(", ", ((JsonArray)value!).Select(one => format_expression(one))),
         _ => format_expression(value),
      };
   }

   private void handler(JsonObject node)
   {
      if (node.text("stmt") == COMMENT)
      {
         comment(node, 1);
         return;
      }

      string head = node.text("sub") is string sub ? $"sub {sub}"
         : node.text("on") is string hook ? $"on {hook}{(is_set(node, PER_FOE) ? " " + PER_FOE : "")}"
         : node.text("point") is string point ? $"point {point}" : node.text("phase")!;
      string when = node.ContainsKey("when") ? $" when {format_expression(node["when"])}" : "";
      block(head + when, node.array("body")!, 1);
   }

   private void owner(JsonObject node)
   {
      JsonObject name = node.child("owner")!;
      string head = $"{name["kind"]} {JsonText.format_flat(name["name"])}";
      Queue<JsonObject> members = new(node.array("handlers")?.objects() ?? []);

      if (members.Count == 0 && !node.ContainsKey("tags") && !is_set(node, "announce"))
      {
         lines.Add(head + " {}");
         return;
      }

      lines.Add(head + " {");

      while (members.TryPeek(out JsonObject? first) && first.text("stmt") == COMMENT && is_set(first, "trailing"))
      {
         comment(members.Dequeue(), 1);
      }

      if (node.array("tags") is JsonArray tags)
      {
         lines.Add($"{INDENT}tags [{string.Join(", ", tags.Cast<string>().Select(format_id))}];");
      }

      if (is_set(node, "announce"))
      {
         lines.Add(INDENT + "announce;");
      }

      foreach (JsonObject member in members)
      {
         handler(member);
      }

      lines.Add("}");
   }

   [GeneratedRegex(@"^[A-Za-z_][A-Za-z0-9_]*\z")]
   private static partial Regex identifier();
}
