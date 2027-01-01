using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>Finds what effect logic names, in the sources and in the manifests' point handlers, and renames
/// it.</summary>
internal static class LogicReferences
{
   private const string FOLLOWS = " (logic)";
   private const string LINE = " line ";
   private const string HANDLERS = "handlers";
   private const string POINT = "point";
   private const string CODE = "code";

   /// <summary>The lists whose entries have point handlers in the manifests, and the owners' kinds.</summary>
   public static readonly IReadOnlyList<(string list, string kind)> POINT_OWNERS =
   [
      ("passives", "passive"), ("items", "item"), ("statuses", "status"), ("weathers", "weather"), ("moves", "move"),
      ("volatiles", "volatile"), ("side_conditions", "side_condition"),
   ];

   /// <summary>Finds the uses of a name, and gives them a new one.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="lists">The lists the name may belong to.</param>
   /// <param name="old">The name.</param>
   /// <param name="name">Its new name, or null to only look.</param>
   /// <param name="label">The label of the edits.</param>
   /// <returns>Where it is used.</returns>
   public static List<string> follow(BattleProject project, IReadOnlyList<string> lists, string old,
                                     string? name = null,
                                     string label = "Rename")
   {
      OrderedDictionary<string, List<string>> names = LogicNames.lists(project);
      List<string> found = [];

      foreach (IGrouping<PointCode, (PointCode code, NameUse use)> uses in in_manifests(project, names)
                  .Where(one => is_wanted(one.use)).GroupBy(one => one.code).ToList())
      {
         found.AddRange(uses.Select(one => one.use.where));

         if (name is not null)
         {
            uses.ToList().ForEach(one => one.use.set(name));
            uses.Key.write();
         }
      }

      foreach (LogicSource shared in LogicSource.all(project))
      {
         LogicSource source = name is null ? shared : shared.copy();
         Dictionary<int, string?> changed = [];

         foreach ((int owner, NameUse use) in in_source(source, names).Where(one => is_wanted(one.use)).ToList())
         {
            found.Add(use.where);

            if (name is not null)
            {
               use.set(name);
               changed[owner] = null;
            }
         }

         if (changed.Count > 0)
         {
            changed = changed.Keys.ToDictionary(i => i, i => (string?)LogicSource.format(source.owners[i].node));
            LogicOwners.write(source.document, source.splice(changed), label + FOLLOWS);
         }
      }

      if (name is not null)
      {
         // The bench scenarios follow in the same step; they are not counted, being no logic.
         foreach (string list in lists)
         {
            Bench.ScenarioFiles.follow(project, list, old, name, label);
         }
      }

      return found;

      bool is_wanted(NameUse use) => use.list is not null && lists.Contains(use.list) && use.name == old;
   }

   /// <summary>The users of an entry of a list, one for each owner.</summary>
   public static List<string> users(BattleProject project, string list, string name)
   {
      return per_owner(follow(project, [list], name));
   }

   /// <summary>How often each name of a list is used.</summary>
   public static Dictionary<string, int> counts(BattleProject project, string list)
   {
      OrderedDictionary<string, List<string>> names = LogicNames.lists(project);
      return LogicSource.all(project).SelectMany(source => in_source(source, names)).Select(one => one.use)
                        .Concat(in_manifests(project, names).Select(one => one.use)).Where(use => use.list == list)
                        .GroupBy(use => use.name).ToDictionary(uses => uses.Key, uses => uses.Count());
   }

   /// <summary>Drops the lines from places, and what then stands twice.</summary>
   public static List<string> per_owner(IEnumerable<string> places)
   {
      return places.Select(place => place.LastIndexOf(LINE, StringComparison.Ordinal) is > 0 and int at
                              ? place[..at] : place).Distinct().ToList();
   }

   private static IEnumerable<(int owner, NameUse use)> in_source(LogicSource source,
                                                                  OrderedDictionary<string, List<string>> names)
   {
      foreach ((int i, (JsonObject node, OwnerSpan span)) in source.owners.Index())
      {
         LogicWalker walker = new(names, one => source.positions.TryGetValue(one, out (int line, int column) place)
                                     ? $"{source.file}: {span.kind} {span.name}{LINE}{place.line}" : "");
         walker.owner(node);

         foreach (NameUse use in walker.uses)
         {
            yield return (i, use);
         }
      }
   }

   private static IEnumerable<(PointCode code, NameUse use)> in_manifests(
      BattleProject project, OrderedDictionary<string, List<string>> names)
   {
      JsonObject data = project.merged();

      foreach ((string list, string kind) in POINT_OWNERS)
      {
         foreach (JsonObject entry in data.objects(list).Where(one => one.text(Given.NAME) is not null))
         {
            foreach (JsonObject handler in entry.objects(HANDLERS))
            {
               if (PointCode.read(kind, entry.text(Given.NAME)!, handler) is not PointCode code)
               {
                  continue;
               }

               string where = $"{kind} {entry[Given.NAME]} (point {handler[POINT]} handler)";
               LogicWalker walker = new(names, _ => where);
               walker.owner(code.owner);

               // The first use is the owner's own name.
               foreach (NameUse use in walker.uses.Skip(1))
               {
                  yield return (code, use);
               }
            }
         }
      }
   }

   /// <summary>A point handler of a manifest: its code read as an owner's only handler.</summary>
   private sealed record PointCode(JsonObject handler, JsonObject owner)
   {
      private JsonObject member => (JsonObject)owner.array(HANDLERS)![0]!;

      public static PointCode? read(string kind, string name, JsonObject handler)
      {
         if (handler.text(POINT) is not string point || handler.text(CODE) is not string code)
         {
            return null;
         }

         try
         {
            string text = $"{kind} {JsonText.format_flat(name)} {{\n   point {point} {code}\n}}\n";
            return EffectParser.parse(text).array("owners") is [JsonObject owner, ..] &&
                   owner.array(HANDLERS) is { Count: > 0 } ? new PointCode(handler, owner) : null;
         }
         catch (EffectError)
         {
            return null;
         }
      }

      public void write()
      {
         handler[POINT] = member[POINT];
         handler[CODE] = EffectFormatter.point_code(member);
      }
   }
}
