using Jade.Core.Battles.Logic;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Content;

/// <summary>A point handler of an entry: the point and what happens there.</summary>
internal sealed record PointHandler(string point, string code);

/// <summary>What an entry does at the points of the ruleset's pipelines. Some lists keep it in the manifest, beside
/// the entry; for the others it is in the effect logic.</summary>
internal static class PointHandlers
{
   /// <summary>The key of an entry's handlers.</summary>
   public const string KEY = "handlers";

   /// <summary>Whether using the entry is announced.</summary>
   public const string ANNOUNCE = "announce";

   /// <summary>What a new handler does.</summary>
   public const string NEW_CODE = "{ modify by 1; }";

   private const string POINT = "point";
   private const string CODE = "code";
   private const string SIDE_CONDITION = "side_condition";
   private const string SIDE = "side";
   private const string LABEL = "Point handler";

   /// <summary>The lists whose entries keep their handlers in the manifest.</summary>
   public static readonly IReadOnlyList<string> IN_MANIFEST = ["passives", "items", "statuses", "weathers"];

   /// <summary>Whether using an entry is announced.</summary>
   public static bool is_announced(BattleProject project, string list, string name)
   {
      return BattleEntries.entry(project, list, name).get(ANNOUNCE) is not false;
   }

   /// <summary>Sets whether using an entry is announced.</summary>
   public static void set_announced(BattleProject project, string list, string name, bool is_on)
   {
      BattleEntries.entry(project, list, name).put(ANNOUNCE, is_on ? null : false);
   }

   /// <summary>The points an entry of a list can handle.</summary>
   public static List<string> choices(BattleProject project, string list)
   {
      string kind = kind_of(list) == SIDE_CONDITION ? SIDE : kind_of(list);
      return (project.ruleset.data.child(Pipelines.POINTS) ?? [])
         .Where(one => (one.Value as JsonObject)?.texts(Pipelines.SOURCES)
                       .Any(source => source == kind || source.EndsWith("." + kind, StringComparison.Ordinal)) == true)
         .Select(one => one.Key).ToList();
   }

   /// <summary>The handlers of an entry.</summary>
   public static List<PointHandler> of(BattleProject project, string list, string name)
   {
      if (is_in_manifest(list))
      {
         return BattleEntries.entry(project, list, name).objects(KEY)
                             .Select(one => new PointHandler(one.text(POINT) ?? "", one.text(CODE) ?? "")).ToList();
      }

      check_entry(project, list, name);
      return !LogicOwners.has(project, kind_of(list), name) ? []
         : members(LogicOwners.tree_of(project, id_of(list, name)))
           .Select(one => new PointHandler(one.text(POINT)!, code_of(one))).ToList();
   }

   /// <summary>What is wrong with a handler's code, or null.</summary>
   public static string? problem_of(string list, string name, PointHandler handler)
   {
      try
      {
         member(list, name, handler);
         return null;
      }
      catch (DocumentError error)
      {
         return error.Message;
      }
   }

   /// <summary>Adds a handler.</summary>
   /// <returns>Its place.</returns>
   public static int add(BattleProject project, string list, string name, PointHandler handler, int? at = null)
   {
      JsonObject made = check(project, list, name, handler, true);

      if (is_in_manifest(list))
      {
         return BattleEntries.entry(project, list, name).array_or_new(KEY).insert(written(handler), at);
      }

      check_entry(project, list, name);

      if (!LogicOwners.has(project, kind_of(list), name))
      {
         LogicOwners.add(project, kind_of(list), name, label: LABEL);
      }

      int place = 0;
      LogicOwners.change(project, id_of(list, name), LABEL, tree =>
      {
         JsonArray all = tree.array_or_new(KEY);
         List<JsonObject> points = members(tree);
         place = Math.Clamp(at ?? points.Count, 0, points.Count);
         all.Insert(place < points.Count ? all.position_of(points[place]) : all.Count, made);
      });
      return place;
   }

   /// <summary>Changes a handler's point, its code or both.</summary>
   public static void set(BattleProject project, string list, string name, int index, string? point = null,
                          string? code = null)
   {
      PointHandler now = at(project, list, name, index);
      PointHandler next = new(point ?? now.point, code ?? now.code);
      JsonObject made = check(project, list, name, next, point is not null);

      if (is_in_manifest(list))
      {
         JsonObject given = (JsonObject)BattleEntries.entry(project, list, name).array(KEY)![index]!;
         given[POINT] = next.point;
         given[CODE] = next.code.Trim();
         return;
      }

      LogicOwners.change(project, id_of(list, name), LABEL, tree =>
      {
         JsonArray all = tree.array(KEY)!;
         all[all.position_of(members(tree)[index])] = made;
      });
   }

   /// <summary>Removes a handler.</summary>
   public static void remove(BattleProject project, string list, string name, int index)
   {
      at(project, list, name, index);

      if (!is_in_manifest(list))
      {
         LogicOwners.change(project, id_of(list, name), LABEL,
                            tree => tree.array(KEY)!.take(members(tree)[index]));
         return;
      }

      JsonObject entry = BattleEntries.entry(project, list, name);
      entry.array(KEY)!.RemoveAt(index);

      if (entry.array(KEY)!.Count == 0)
      {
         entry.Remove(KEY);
      }
   }

   /// <summary>Moves a handler up or down.</summary>
   /// <returns>Whether there was room.</returns>
   public static bool move(BattleProject project, string list, string name, int index, int by)
   {
      int count = of(project, list, name).Count;
      int to = index + by;

      if (index < 0 || index >= count || to < 0 || to >= count)
      {
         return false;
      }

      if (is_in_manifest(list))
      {
         JsonArray given = BattleEntries.entry(project, list, name).array(KEY)!;
         (given[index], given[to]) = (given[to], given[index]);
         return true;
      }

      LogicOwners.change(project, id_of(list, name), LABEL, tree =>
      {
         JsonArray all = tree.array(KEY)!;
         List<JsonObject> points = members(tree);
         int first = all.position_of(points[index]);
         int second = all.position_of(points[to]);
         (all[first], all[second]) = (all[second], all[first]);
      });
      return true;
   }

   private static bool is_in_manifest(string list)
   {
      position(list);
      return IN_MANIFEST.Contains(list);
   }

   private static int position(string list)
   {
      int at = LogicReferences.POINT_OWNERS.ToList().FindIndex(one => one.list == list);
      return at >= 0 ? at : throw new DocumentError(
         $"unknown list {JsonText.repr(list)} (lists with point handlers: " +
         $"{string.Join(", ", LogicReferences.POINT_OWNERS.Select(one => one.list))})");
   }

   private static string kind_of(string list) => LogicReferences.POINT_OWNERS[position(list)].kind;

   private static string id_of(string list, string name) => $"{kind_of(list)}:{name}";

   private static List<JsonObject> members(JsonObject tree)
   {
      return tree.objects(KEY).Where(one => one.ContainsKey(POINT)).ToList();
   }

   private static string code_of(JsonObject member)
   {
      string text = LogicParts.handler_text(member);
      string head = $"point {member[POINT]} ";
      return text.StartsWith(head, StringComparison.Ordinal) ? text[head.Length..] : text;
   }

   private static JsonObject written(PointHandler handler)
   {
      return new JsonObject { [POINT] = handler.point, [CODE] = handler.code.Trim() };
   }

   private static void check_entry(BattleProject project, string list, string name)
   {
      if (!project.merged().names(list).Contains(name))
      {
         throw new DocumentError($"no {kind_of(list)} {JsonText.repr(name)} in {list}");
      }
   }

   private static PointHandler at(BattleProject project, string list, string name, int index)
   {
      List<PointHandler> all = of(project, list, name);
      return index >= 0 && index < all.Count ? all[index]
         : throw new DocumentError($"{name} has no point handler {index}");
   }

   private static JsonObject check(BattleProject project, string list, string name, PointHandler handler,
                                   bool checks_point)
   {
      position(list);

      if (handler.point.Length == 0)
      {
         throw new DocumentError("a point handler names a point");
      }

      List<string> offered = checks_point ? choices(project, list) : [];

      if (checks_point && !offered.Contains(handler.point))
      {
         throw new DocumentError($"{JsonText.repr(handler.point)} is not a point a {kind_of(list)} handles (points: " +
                                 $"{NamedList.or_none(offered)})");
      }

      return handler.code.Trim().Length > 0 ? member(list, name, handler)
         : throw new DocumentError("a point handler has code ({ ... } after the point)");
   }

   private static JsonObject member(string list, string name, PointHandler handler)
   {
      string text = $"{kind_of(list)} {JsonText.format_flat(name)} {{\n   point {handler.point} " +
                    $"{handler.code.Trim()}\n}}\n";
      JsonObject tree = LogicParts.read(() => EffectParser.parse(text));
      return tree.objects("owners").FirstOrDefault()?.objects(KEY).FirstOrDefault() ??
             throw new DocumentError("a point handler has code ({ ... } after the point)");
   }
}
