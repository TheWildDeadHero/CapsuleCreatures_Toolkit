using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>Changes the statements and expressions of an owner's syntax tree.</summary>
internal static class LogicTree
{
   private const string STATEMENT = "stmt";

   /// <summary>The node a path leads to.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static object? node_at(object? tree, NodePath path)
   {
      object? node = tree;

      foreach (object step in path.steps)
      {
         node = (node, step) switch
         {
            (JsonObject one, string key) when one.TryGetValue(key, out object? value) => value,
            (JsonArray list, int at) when at >= -list.Count && at < list.Count => list[at < 0 ? at + list.Count : at],
            _ => throw new DocumentError($"no node at {path} (stopped at " + $"{shown(step)})"),
         };
      }

      return node;
   }

   /// <summary>Puts a statement into a block.</summary>
   /// <returns>Its place.</returns>
   public static int insert(JsonObject tree, NodePath block_path, int? index, JsonObject statement)
   {
      JsonArray block = block_at(tree, block_path);

      if (!statement.ContainsKey(STATEMENT))
      {
         throw new DocumentError("a statement node has \"stmt\"");
      }

      int at = Math.Clamp(index ?? block.Count, 0, block.Count);
      block.Insert(at, JsonValues.copy_object(statement));
      return at;
   }

   /// <summary>Takes a statement out.</summary>
   public static object? remove(JsonObject tree, NodePath path)
   {
      (JsonArray block, int at) = place_of(tree, path);
      object? taken = block[at];
      block.RemoveAt(at);
      return taken;
   }

   /// <summary>Moves a statement within its block.</summary>
   /// <returns>Whether there was room.</returns>
   public static bool move(JsonObject tree, NodePath path, int by)
   {
      (JsonArray block, int at) = place_of(tree, path);
      int to = at + by;

      if (to < 0 || to >= block.Count)
      {
         return false;
      }

      (block[at], block[to]) = (block[to], block[at]);
      return true;
   }

   /// <summary>Moves a statement into another block.</summary>
   /// <returns>Where it is now.</returns>
   public static NodePath move_to(JsonObject tree, NodePath path, NodePath block_path, int? index)
   {
      if (block_path.is_in(path))
      {
         throw new DocumentError("a statement cannot go into its own blocks");
      }

      (JsonArray source, int from) = place_of(tree, path);
      JsonArray target = block_at(tree, block_path);
      int at = Math.Clamp(index ?? target.Count, 0, target.Count);

      if (ReferenceEquals(source, target) && from < at)
      {
         at--;
      }

      object? node = source[from];
      source.RemoveAt(from);
      target.Insert(at, node);
      return path_of(tree, node!, new NodePath("")) ?? block_path.then(at);
   }

   /// <summary>Replaces an expression; null takes an optional one away.</summary>
   public static void set_expression(JsonObject tree, NodePath path, string? text)
   {
      if (path.count == 0)
      {
         throw new DocumentError("an expression's path ends with its key");
      }

      object? holder = node_at(tree, path.parent);
      object? value = text is null ? null : LogicParts.expression(text);

      switch (holder, path.last)
      {
         case (JsonObject node, string key) when text is null:
            node.Remove(key);
            break;
         case (JsonObject node, string key):
            node[key] = value;
            break;
         case (JsonArray, _) when text is null:
            throw new DocumentError("only an optional key can be removed");
         case (JsonArray list, int at) when at >= 0 && at < list.Count:
            list[at] = value;
            break;
         case (JsonArray, _):
            throw new DocumentError($"no element {shown(path.last!)} at {path.parent}");
         default:
            throw new DocumentError($"no node at {path.parent}");
      }
   }

   private static string shown(object step) => step is string key ? JsonText.repr(key) : $"{step}";

   private static JsonArray block_at(JsonObject tree, NodePath path)
   {
      return node_at(tree, path) as JsonArray ?? throw new DocumentError($"{path} is not a block");
   }

   private static (JsonArray block, int at) place_of(JsonObject tree, NodePath path)
   {
      if (path.last is not int at)
      {
         throw new DocumentError($"{path} is not a statement's path (it ends with its index in a block)");
      }

      return node_at(tree, path.parent) is JsonArray block && at >= 0 && at < block.Count ? (block, at)
         : throw new DocumentError($"no statement at {path}");
   }

   private static NodePath? path_of(object tree, object wanted, NodePath path)
   {
      if (ReferenceEquals(tree, wanted))
      {
         return path;
      }

      IEnumerable<(object step, object? value)> inside = tree switch
      {
         JsonObject node => node.Select(one => ((object)one.Key, one.Value)),
         JsonArray list => list.Index().Select(one => ((object)one.Index, one.Item)),
         _ => [],
      };
      return inside.Where(one => one.value is JsonObject or JsonArray)
         .Select(one => path_of(one.value!, wanted, path.then(one.step))).FirstOrDefault(one => one is not null);
   }
}
