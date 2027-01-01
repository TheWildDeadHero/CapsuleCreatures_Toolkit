using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>The logic of a battle's effect sources.</summary>
internal sealed class LogicSources
{
   /// <summary>The kinds of owners a battle's sources hold, with their lists.</summary>
   public static readonly OrderedDictionary<string, string> KINDS = new()
   {
      ["move"] = "moves", ["passive"] = "passives", ["item"] = "items", ["status"] = "statuses",
      ["weather"] = "weathers", ["volatile"] = "volatiles", ["side_condition"] = "side_conditions",
      ["field_condition"] = "field_conditions",
   };

   /// <summary>The hooks of the game's own rules a battle runs.</summary>
   public static readonly IReadOnlyList<string> GLOBAL_HOOKS =
   [
      EffectHooks.ENCOUNTER, EffectHooks.ENCOUNTER_MADE, EffectHooks.STEPS, EffectHooks.COMBINE, "hatch",
   ];

   private const string HANDLERS = "handlers";

   /// <summary>Every owner's hooks and phases, by its kind and name.</summary>
   public OrderedDictionary<(string kind, string name), JsonObject> logic { get; } = [];

   /// <summary>Every owner's point handlers, by its kind and name.</summary>
   public Dictionary<(string kind, string name), List<JsonObject>> points { get; } = [];

   /// <summary>Where the nodes stand.</summary>
   public Dictionary<object, (int line, int column)> positions { get; } = new(ReferenceEqualityComparer.Instance);

   /// <summary>The files the handlers are from.</summary>
   public Dictionary<object, string> files { get; } = new(ReferenceEqualityComparer.Instance);

   /// <summary>Reads the sources a battle lists.</summary>
   /// <param name="paths">The list.</param>
   /// <param name="folder">The battle's folder.</param>
   /// <param name="where">The battle's name, for messages.</param>
   /// <param name="source">Reads the texts.</param>
   public static LogicSources load(object? paths, string folder, string where, BattleSource source)
   {
      LogicSources found = new();
      List<JsonObject> owners = [];

      if (paths is not null)
      {
         JsonArray listed = paths as JsonArray is { } given && given.All(path => path is string)
            ? given
            : throw new ManifestError($"{where}: effects must be a list of .ceffect paths");

         foreach (string name in listed.Cast<string>())
         {
            string path = PathText.real(Path.Combine(folder, name));
            owners.AddRange(found.read(source.read_effects(path, name, where), name, where));
         }
      }

      owners.ForEach(found.split);
      return found;
   }

   private IEnumerable<JsonObject> read(string text, string name, string where)
   {
      JsonObject tree;

      try
      {
         (tree, Dictionary<object, (int line, int column)> own) = EffectParser.parse_with_positions(text, name);

         foreach ((object node, (int line, int column) place) in own)
         {
            positions[node] = place;
         }
      }
      catch (EffectError error)
      {
         throw new ManifestError($"{where}: {error.Message}");
      }

      List<JsonObject> owners = tree.array("owners")!.objects().Where(owner => owner.ContainsKey("owner")).ToList();

      foreach (JsonObject owner in owners)
      {
         check(owner, name);

         foreach (JsonObject handler in (owner.array(HANDLERS) ?? []).objects())
         {
            files[handler] = name;
         }
      }

      return owners;
   }

   private static void check(JsonObject owner, string file)
   {
      (string kind, string name) = key_of(owner);

      if (kind != EffectHooks.GLOBAL && !KINDS.ContainsKey(kind))
      {
         throw new ManifestError($"{file}: {kind} {quote(name)}: a battle's .ceffect holds " +
                                 $"{string.Join(", ", KINDS.Keys.Append(EffectHooks.GLOBAL))} owners");
      }

      if (kind == EffectHooks.GLOBAL &&
          (owner.array(HANDLERS) ?? []).objects().Any(handler => position(GLOBAL_HOOKS, handler.get("on")) < 0))
      {
         throw new ManifestError($"{file}: global {quote(name)}: a battle runs a global owner's " +
                                 $"{string.Join(", ", GLOBAL_HOOKS)} handlers only (no other hook, point or sub)");
      }
   }

   private static (string kind, string name) key_of(JsonObject owner)
   {
      return (owner.child("owner")!.text("kind")!, owner.child("owner")!.text("name")!);
   }

   private void split(JsonObject owner)
   {
      (string kind, string name) = key_of(owner);

      if (logic.ContainsKey((kind, name)))
      {
         throw new ManifestError($"{kind} {quote(name)} has logic twice");
      }

      List<JsonObject> members = (owner.array(HANDLERS) ?? []).objects().ToList();
      points[(kind, name)] = members.Where(one => one.ContainsKey("point")).ToList();

      if (points[(kind, name)].Count > 0 && kind == "field_condition")
      {
         throw new ManifestError($"{kind} {quote(name)}: {kind.Replace('_', ' ')}s have no point source (point " +
                                 "handlers belong to passives, items, statuses, weathers, moves, volatiles and side " +
                                 "conditions)");
      }

      logic[(kind, name)] = new JsonObject(owner)
      {
         [HANDLERS] = new JsonArray(members.Where(one => !one.ContainsKey("point"))),
      };
   }
}
