using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A point's handler.</summary>
/// <param name="label">What tools call it.</param>
/// <param name="point">The point.</param>
/// <param name="node">Its syntax tree.</param>
/// <param name="function">What it does.</param>
/// <param name="owner_list">The list its owner is in.</param>
/// <param name="owner">Its owner.</param>
internal sealed record PointEntry(string label, string point, JsonObject node, PureHandler function, string owner_list,
                                  string owner);

/// <summary>Compiles the handlers of a ruleset's points.</summary>
/// <param name="points">The points.</param>
/// <param name="catalog">The names the handlers can use.</param>
/// <param name="sources">The point handlers of the effect sources, by the kind and name of their owner.</param>
internal sealed class PointHandlers(IReadOnlyDictionary<string, RulePoint> points, EffectCatalog catalog,
                                    IReadOnlyDictionary<(string kind, string name), List<JsonObject>> sources)
{
   /// <summary>The number of the first point among the hooks.</summary>
   public const int POINT_BASE = 16;

   private const string POINT = "point";
   private static readonly HashSet<string> handler_keys = [POINT, "code"];

   /// <summary>What a point calls the owners of a list as its source, and their kind.</summary>
   private static readonly OrderedDictionary<string, (string source, string kind)> owner_words = new()
   {
      ["passives"] = ("passive", "passive"), ["items"] = ("item", "item"), ["statuses"] = ("status", "status"),
      ["weathers"] = ("weather", "weather"), ["moves"] = ("move", "move"), ["volatiles"] = ("volatile", "volatile"),
      ["side_conditions"] = ("side", "side_condition"),
   };

   /// <summary>The handlers, owner by owner.</summary>
   public List<HandlerRef> handlers { get; } = [];

   /// <summary>What they do, by number.</summary>
   public List<PointEntry> entries { get; } = [];

   /// <summary>Compiles passives or items.</summary>
   /// <param name="given">Their entries.</param>
   /// <param name="list">Their list.</param>
   /// <param name="where">The manifest's name.</param>
   /// <param name="texts">Encodes their names.</param>
   public List<HolderInfo> compile_holders(JsonArray given, string list, string where, BattleTexts texts)
   {
      IReadOnlySet<string> keys = list == "items" ? InventoryCompiler.ITEM_KEYS : PASSIVE_KEYS;
      List<HolderInfo> found = [];

      foreach ((int i, JsonObject entry) in given.objects().Index())
      {
         string place = $"{where}: {list}[{i}] ({shown(entry.get("name"))})";
         string name = (string)entry["name"]!;
         check_keys(entry, keys, place);
         int first = handlers.Count;
         add_all(entry, list, name, place);
         HolderInfo holder = new()
         {
            name = texts.text(name, $"{place}.name"), source_name = name,
               announce = is_true(entry.get("announce", true)),
         };
         give(holder, first);
         holder.first_handler = first;
         found.Add(holder);
      }

      return found;
   }

   /// <summary>The keys of a passive.</summary>
   public static readonly IReadOnlySet<string> PASSIVE_KEYS = new HashSet<string> { "name", "handlers", "announce" };

   /// <summary>Compiles the handlers of statuses or weathers.</summary>
   public void compile_conditions(JsonArray given, string list, IReadOnlyList<LogicOwner> owners, string where)
   {
      foreach ((int i, JsonObject entry) in given.objects().Index())
      {
         int first = handlers.Count;
         add_all(entry, list, (string)entry["name"]!, $"{where}: {list}[{i}] ({shown(entry.get("name"))})");
         give(owners[i], first);
      }
   }

   /// <summary>Compiles the handlers owners have in effect sources alone.</summary>
   public void compile_sources(string list, IEnumerable<LogicOwner> owners, string where)
   {
      foreach (LogicOwner owner in owners)
      {
         int first = handlers.Count;
         add_sources(list, owner.source_name, $"{where}: {owner_words[list].kind} {owner.source_name}");
         give(owner, first);
      }
   }

   private void give(LogicOwner owner, int first)
   {
      owner.handler_count = handlers.Count - first;
      owner.first_handler = owner.handler_count > 0 ? first : 0;
      owner.point_mask = handlers.Skip(first).Aggregate(0, (mask, one) => mask | (1 << (one.hook - POINT_BASE)));
   }

   private void add_all(JsonObject entry, string list, string name, string place)
   {
      JsonArray given = entry.get("handlers", new JsonArray()) as JsonArray ??
         throw new ManifestError($"{place}.handlers must be a list");

      foreach ((int i, object? one) in given.Index())
      {
         add_written(one, list, name, $"{place}.handlers[{i}]");
      }

      add_sources(list, name, place);
   }

   private void add_sources(string list, string name, string place)
   {
      foreach (JsonObject node in sources.GetValueOrDefault((owner_words[list].kind, name)) ?? [])
      {
         add(node, list, name, $"{place}: .ceffect point {node.text(POINT)}");
      }
   }

   private void add_written(object? given, string list, string name, string where)
   {
      if (given is not JsonObject handler || !handler.ContainsKey(POINT))
      {
         throw new ManifestError($"{where}: a manifest handler is a point handler {{\"point\": name, \"code\": " +
                                 $"text}} " +
                                 "(other logic belongs in the owner's .ceffect source)");
      }

      check_keys(handler, handler_keys, where);
      string point = handler.text(POINT) ?? throw new ManifestError($"{where}: a point handler names its point");
      string code = handler.text("code") ??
         throw new ManifestError($"{where}.code must be effect-language text (\"[when EXPR] {{ modify by 1.5; }}\")");
      string text = $"{owner_words[list].kind} {ConditionLogic.quoted(name)} {{\n   point {point} {code}\n}}\n";
      JsonObject node;

      try
      {
         node = (JsonObject)((JsonObject)EffectParser.parse(text, where).array("owners")![0]!).array("handlers")![0]!;
      }
      catch (EffectError error)
      {
         throw new ManifestError($"{where}: {error.Message}");
      }

      add(node.ContainsKey(POINT) ? node : throw new ManifestError($"{where}: not a point handler: {quote(code)}"),
          list,
          name, where);
   }

   private void add(JsonObject node, string list, string name, string where)
   {
      string point = node.text(POINT)!;
      (string source, string kind) = owner_words[list];

      if (!points.TryGetValue(point, out RulePoint? rule))
      {
         throw new ManifestError($"{where}: unknown point {quote(point)} (the ruleset's points: " +
                                 $"{listed(points.Keys)})");
      }

      if (!rule.sources.Any(one => one == source || one.EndsWith("." + source, StringComparison.Ordinal)))
      {
         throw new ManifestError($"{where}: point {point} has no {source} source (its sources: " +
                                 $"{listed(rule.sources)}), so this handler would never run");
      }

      try
      {
         entries.Add(new PointEntry($"{kind} {name}: point {point}", point, node,
                                    EffectCompiler.point_function(node, catalog), list, name));
      }
      catch (EffectError error)
      {
         throw new ManifestError($"{where}: {error.Message}");
      }

      handlers.Add(new HandlerRef(POINT_BASE + rule.id, 0, entries.Count - 1));
   }
}
