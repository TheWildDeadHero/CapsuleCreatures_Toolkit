using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>A name in effect logic.</summary>
/// <param name="list">The list it belongs to, or null when that is not clear.</param>
/// <param name="name">The name.</param>
/// <param name="where">Where it stands, in words.</param>
/// <param name="set">Puts another name there.</param>
internal sealed record NameUse(string? list, string name, string where, Action<string> set);

/// <summary>Finds every name an owner's logic uses, and what each names.</summary>
/// <param name="lists">The battle's names.</param>
/// <param name="label">Words for the place of a node; empty for a node without a place.</param>
internal sealed class LogicWalker(OrderedDictionary<string, List<string>> lists, Func<JsonObject, string> label)
{
   private static readonly HashSet<string> passing = ["min", "max", "clamp", "pick"];
   private static readonly HashSet<string> comparisons = ["==", "!=", "<", "<=", ">", ">="];

   private static readonly Dictionary<(string action, string field), string> expected = new()
   {
      [("set_item", "item")] = "item", [("set_passive", "passive")] = "passive", [("use_move", "move")] = "move",
      [("set_types", "types")] = "type",
   };

   private static readonly Dictionary<string, string> declaring =
      new() { ["let"] = "name", ["for"] = "var", ["ask"] = "into" };

   private readonly HashSet<string> locals = [];

   /// <summary>What was found.</summary>
   public List<NameUse> uses { get; } = [];

   /// <summary>Walks an owner.</summary>
   public void owner(JsonObject node)
   {
      JsonObject head = node.child("owner")!;
      add(LogicSources.KINDS.GetValueOrDefault(head.text("kind") ?? ""), head, "name", node);
      JsonArray tags = node.array("tags") ?? [];

      for (int i = 0; i < tags.Count; i++)
      {
         int at = i;
         uses.Add(new NameUse("tags", tags[i] as string ?? "", label(node), name => tags[at] = name));
      }

      foreach (JsonObject handler in node.objects("handlers").Where(one => one.text("stmt") != "comment"))
      {
         locals.Clear();
         declare(handler.array("body"));

         if (handler.ContainsKey("point"))
         {
            add("points", handler, "point", handler);
         }

         expression(handler.get("when"), handler, null);
         block(handler.array("body"), handler);
      }
   }

   private void add(string? list, JsonObject holder, string key, JsonObject at)
   {
      if (holder.text(key) is string name)
      {
         uses.Add(new NameUse(list, name, label(at), changed => holder[key] = changed));
      }
   }

   private void declare(JsonArray? body)
   {
      foreach (JsonObject statement in body?.objects() ?? [])
      {
         if (declaring.TryGetValue(statement.text("stmt") ?? "", out string? field) &&
             statement.text(field) is string name)
         {
            locals.Add(name);
         }

         declare(statement.array("body"));
         declare(statement.array("then"));
         declare(statement.array("else"));
      }
   }

   private static RefSpec? spec_of(JsonObject node)
   {
      string[] parts = (node.text("ref") ?? "").Split('.', 2);
      return parts.Length == 1 ? EffectRefs.GLOBAL.GetValueOrDefault(parts[0])
         : EffectRefs.table_of(parts[0]).GetValueOrDefault(parts[1]);
   }

   private static string? kind_of(object? node)
   {
      return node is not JsonObject entry ? null
         : entry.ContainsKey("ref") ? spec_of(entry)?.kind
         : passing.Contains(entry.text("call") ?? "") && entry.array("args") is [object first, ..] ? kind_of(first)
         : null;
   }

   private void expression(object? value, JsonObject at, string? wanted)
   {
      if (value is not JsonObject node)
      {
         return;
      }

      JsonObject here = label(node).Length > 0 ? node : at;
      JsonArray args = node.array("args") ?? [];

      if (node.ContainsKey("name"))
      {
         bare_name(node, here, wanted);
      }
      else if (node.ContainsKey("ref"))
      {
         reference(node, here);
      }
      else if (comparisons.Contains(node.text("op") ?? "") && args.Count == Checks.PAIR)
      {
         expression(args[0], here, kind_of(args[1]));
         expression(args[1], here, kind_of(args[0]));
      }
      else
      {
         string? passed = passing.Contains(node.text("call") ?? "") ? wanted : null;
         args.ForEach(one => expression(one, here, passed));
      }
   }

   private void bare_name(JsonObject node, JsonObject at, string? wanted)
   {
      string name = node.text("name") ?? "";

      if (locals.Contains(name))
      {
         return;
      }

      if (wanted is not null && EffectRefs.VALUE_KINDS.TryGetValue(wanted, out string? list))
      {
         add(list, node, "name", at);
         return;
      }

      List<string> having = EffectRefs.VALUE_KINDS.Values.Where(key => holds(key, name)).ToList();
      add(having.Count == 1 ? having[0] : null, node, "name", at);
   }

   private void reference(JsonObject node, JsonObject at)
   {
      if (spec_of(node) is not RefSpec spec || node.text("arg") is not string name)
      {
         return;
      }

      if (spec.has == EffectRefs.ANY)
      {
         add(EffectRefs.HAS_LISTS.Select(one => one.list).FirstOrDefault(key => holds(key, name)), node, "arg", at);
      }
      else if (spec.argument is not (null or "index"))
      {
         add(spec.argument is "counters" or "words" ? "volatiles" : spec.argument, node, "arg", at);
      }
   }

   private bool holds(string list, string name) => lists.GetValueOrDefault(list)?.Contains(name) == true;

   private void block(JsonArray? body, JsonObject at)
   {
      foreach (JsonObject one in body?.objects() ?? [])
      {
         statement(one, label(one).Length > 0 ? one : at);
      }
   }

   private void statement(JsonObject node, JsonObject at)
   {
      string kind = node.text("stmt") ?? "";

      switch (kind)
      {
         case "let":
            expression(node.get("value"), at, null);
            break;

         case "assign":
            expression(node.get("target"), at, null);
            expression(node.get("value"), at, kind_of(node.get("target")));
            break;

         case "if":
            expression(node.get("cond"), at, null);
            break;

         case "chance":
            expression(node.get("n"), at, null);
            expression(node.get("m"), at, null);
            break;

         case "repeat":
            expression(node.get("count"), at, null);
            break;

         case "for":
            break;

         default:
            if (EffectActions.ALL.TryGetValue(kind, out ActionSpec? action))
            {
               read_action(node, action, at);
            }

            return;
      }

      block(node.array("then"), at);
      block(node.array("body"), at);
      block(node.array("else"), at);
   }

   private void read_action(JsonObject node, ActionSpec action, JsonObject at)
   {
      foreach (ActionPart part in action.parts.Where(part => node.ContainsKey(part.field)))
      {
         string? wanted = expected.GetValueOrDefault((action.name, part.field));

         switch (part.kind)
         {
            case PartKind.Id or PartKind.OptionalId or PartKind.IdAfterWord:
               add(part.list, node, part.field, at);
               break;

            case PartKind.Expression or PartKind.OptionalExpression or PartKind.ValueAfterWord:
               expression(node[part.field], at, wanted);
               break;

            case PartKind.Expressions:
               node.array(part.field)?.ForEach(one => expression(one, at, wanted));
               break;
         }
      }
   }
}
