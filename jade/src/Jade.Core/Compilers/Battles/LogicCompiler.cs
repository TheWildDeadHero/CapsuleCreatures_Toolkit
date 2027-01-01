using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Compiles the effect logic of a battle: the sources and what the manifests' fields stand for.</summary>
/// <param name="battle">The battle so far.</param>
/// <param name="sources">The effect sources.</param>
/// <param name="where">The battle's name, for messages.</param>
internal sealed class LogicCompiler(BattleInfo battle, LogicSources sources, string where)
{
   /// <summary>The number of the first text of the running condition.</summary>
   public const int CONDITION_TEXT = 0x8000;

   private const string HANDLERS = "handlers";
   private const string TEMPLATE_SUFFIX = " (template)";
   private static readonly IReadOnlyList<string> text_arguments = ["user", "target"];

   private const string STANDARD_HIT =
      """
      move "standard" {
         hit {
            if target.alive and user.alive {
               damage;
               yield;
            }
            yield;
         }
      }
      """;

   private readonly List<JsonObject> nodes = [];
   private readonly List<LogicOwner?> owners = [];

   /// <summary>A battle's texts for logic: their names and codes.</summary>
   public static (List<string> names, List<List<int>> codes) texts_of(JsonObject manifest, string where,
                                                                      BattleTexts texts)
   {
      if (manifest.get("texts", new JsonObject()) is not JsonObject given || given.Count >= CONDITION_TEXT)
      {
         throw new ManifestError($"{where}: texts must map names to texts (at most {CONDITION_TEXT - 1})");
      }

      return (given.Keys.ToList(),
              given.Select(one => texts.text(one.Value, $"{where}: texts.{one.Key}", text_arguments)).ToList());
   }

   /// <summary>A list of different names.</summary>
   public static List<string> names_list(JsonObject manifest, string key, int most, string where)
   {
      return manifest.get(key, new JsonArray()) is JsonArray given && given.All(name => name is string) &&
         given.Distinct().Count() == given.Count && given.Count <= most
            ? given.Cast<string>().ToList()
            : throw new ManifestError($"{where}: {key} must be a list of distinct names (at most {most})");
   }

   /// <summary>The names the logic of a battle can use.</summary>
   /// <param name="battle">The battle so far.</param>
   /// <param name="stages">The names of its stages.</param>
   /// <param name="texts">The names of its texts.</param>
   /// <param name="cues">Its cues.</param>
   /// <param name="own_texts">The numbers of the conditions' own texts, by the kind and name of their owner.</param>
   public static EffectCatalog catalog_of(BattleInfo battle, IReadOnlyList<string> stages, IReadOnlyList<string> texts,
                                          IReadOnlyList<string> cues,
                                          IReadOnlyDictionary<(string kind, string name), JsonObject> own_texts)
   {
      BattleNames names = battle.names;
      JsonObject lists = names.chosen([
         "types", "categories", "moves", "items", "passives", "stats", "move_flags", "tags", "species_fields",
         "delayed_hits", "forms", "field_effects", "step_effects", "combine_methods", "combine_slots", "combine_items",
         "encounter_methods", "map_kinds", "battle_kinds", "times_of_day",
      ], stages);
      lists["species"] = new JsonArray(names["species"].OrderBy(name => asset_key($"species:{name}", battle.name)));
      lists["texts"] = new JsonArray(texts);
      lists["cues"] = new JsonArray(cues);
      lists["messages"] = new JsonArray(battle.names.messages.Select(name => name ?? BattleMessages.ABSENT));
      lists["roles"] = new JsonArray(battle.layout.ids.Select(role => role_entry(battle.layout, role.Key, role.Value)));
      lists["resources"] = new JsonArray(names["resources"].Select(
         name => new JsonObject { ["name"] = name, ["scope"] = "battler" }));
      lists["points"] = new JsonArray(battle.ruleset.points.OrderBy(one => one.Value.id).Select(one => new JsonObject
      {
         ["name"] = one.Key,
         ["range"] = new JsonArray([PipelineContracts.POINT_VALUE_RANGE.low, PipelineContracts.POINT_VALUE_RANGE.high]),
      }));
      add_conditions(lists, battle, own_texts);
      return new EffectCatalog(lists);
   }

   private static JsonObject role_entry(RecordLayout layout, string name, int id)
   {
      JsonObject entry = new() { ["name"] = name, ["id"] = (long)id };

      if (layout.unstored.Any(role => role.name == name))
      {
         entry["stored"] = false;
      }

      return entry;
   }

   private static void add_conditions(JsonObject lists, BattleInfo battle,
                                      IReadOnlyDictionary<(string kind, string name), JsonObject> own_texts)
   {
      static JsonObject numbers(OrderedDictionary<string, List<int>?> texts)
      {
         return new JsonObject(texts.Index().Where(one => one.Item.Value is not null).Select(
            one => KeyValuePair.Create(one.Item.Key, (object?)(long)(CONDITION_TEXT + one.Index))));
      }

      JsonObject own(string kind, string name) => own_texts.GetValueOrDefault((kind, name)) ?? [];
      lists["statuses"] = new JsonArray(battle.statuses.Select(
         one => new JsonObject { ["name"] = one.source_name, ["texts"] = numbers(one.texts) }));
      lists["weathers"] = new JsonArray(battle.weathers.Select(one => new JsonObject
      {
         ["name"] = one.source_name, ["texts"] = numbers(one.texts), ["turns"] = (long)one.turns,
      }));
      lists["volatiles"] = new JsonArray(battle.volatiles.Select(one => new JsonObject
      {
         ["name"] = one.source_name, ["counter"] = one.counter != NONE8, ["word"] = one.word != NONE8,
         ["texts"] = own("volatile", one.source_name),
      }));
      lists["side_conditions"] = new JsonArray(battle.side_conditions.Select(one => new JsonObject
      {
         ["name"] = one.source_name, ["turns"] = (long)one.turns, ["texts"] = own("side_condition", one.source_name),
      }));
      lists["field_conditions"] = new JsonArray(battle.field_conditions.Select(one => new JsonObject
      {
         ["name"] = one.source_name, ["turns"] = (long)one.turns, ["texts"] = own("field_condition", one.source_name),
      }));
   }

   /// <summary>Compiles everything into one bank and numbers the owners.</summary>
   /// <param name="catalog">The names the logic can use.</param>
   /// <param name="handlers">The point handlers of the owners.</param>
   public EffectBank compile(EffectCatalog catalog, IReadOnlyList<HandlerRef> handlers)
   {
      foreach ((string kind, string name) in sources.logic.Keys.Where(key => key.kind != EffectHooks.GLOBAL))
      {
         if (!battle.names[LogicSources.KINDS[kind]].Contains(name))
         {
            throw new ManifestError($"{where}: .ceffect logic of an unknown {kind} {quote(name)} (not in the " +
                                    $"manifest's {LogicSources.KINDS[kind]})");
         }
      }

      battle.moves.ForEach(add_move);
      battle.passives.ForEach(one => add_holder("passive", one));
      battle.items.ForEach(one => add_holder("item", one));
      battle.statuses.ForEach(one => add_condition("status", one, ConditionLogic.of(one)));
      battle.weathers.ForEach(one => add_condition("weather", one, ConditionLogic.of(one)));
      battle.volatiles.ForEach(one => add_condition("volatile", one, ConditionLogic.of(one)));
      battle.side_conditions.ForEach(one => add_texts("side_condition", one));
      battle.field_conditions.ForEach(one => add_texts("field_condition", one));

      foreach (JsonObject node in sources.logic.Where(one => one.Key.kind == EffectHooks.GLOBAL).Select(one =>
                                                                                                        one.Value))
      {
         add(node, null);
      }

      EffectCompiler compiler = EffectCompiler.compile(nodes, catalog, where, sources.positions, sources.files);

      if (compiler.errors.Count > 0)
      {
         throw new ManifestError(string.Join("; ", compiler.errors));
      }

      add_points(compiler, handlers);
      check_pauses(compiler);
      return new EffectBank(compiler);
   }

   private void add_points(EffectCompiler compiler, IReadOnlyList<HandlerRef> handlers)
   {
      foreach ((int i, LogicOwner? owner) in owners.Index())
      {
         if (owner is not null)
         {
            owner.owner = i;
            compiler.owners[i].handlers.AddRange(
               handlers.Skip(owner.first_handler).Take(owner.handler_count).Select(
                  one => new EffectHandler(one.hook - PointHandlers.POINT_BASE, EffectHandler.POINT, one.first)));
         }
      }
   }

   private void check_pauses(EffectCompiler compiler)
   {
      EffectProgram? pausing = compiler.programs.Find(
         one => EffectHooks.CONDITION_KINDS.Contains(compiler.owners[one.owner].kind) &&
            EffectHooks.YIELD_HOOKS.Contains(one.hook) && (one.flags & EffectProgram.YIELDS) != 0);

      if (pausing is not null)
      {
         throw new ManifestError($"{where}: {pausing.label}: residual phases cannot yield or ask in this engine yet");
      }
   }

   private void add(JsonObject node, LogicOwner? owner)
   {
      nodes.Add(node);
      owners.Add(owner);
   }

   private void add_move(MoveInfo move)
   {
      JsonObject? node = sources.logic.GetValueOrDefault((EffectHooks.MOVE, move.source_name));
      bool hits = battle.categories[move.category].is_damaging && move.power != 0;

      if (node is null)
      {
         node = hits ? standard_hit(move.source_name) : empty(EffectHooks.MOVE, move.source_name);
      }
      else if (hits && !node.array(HANDLERS)!.objects().Any(one => one.text("phase") == "hit"))
      {
         JsonObject hit = new()
         {
            ["phase"] = "hit", ["body"] = new JsonArray([new JsonObject { ["stmt"] = "damage" }]),
         };
         node = new JsonObject(node) { [HANDLERS] = new JsonArray(node.array(HANDLERS)!.Append(hit)) };
      }

      add(node, move);
   }

   private void add_holder(string kind, HolderInfo holder)
   {
      JsonObject node = sources.logic.GetValueOrDefault((kind, holder.source_name)) ?? empty(kind, holder.source_name);
      add(holder.announce ? new JsonObject(node) { ["announce"] = true } : node, holder);
   }

   private void add_texts(string kind, ConditionInfo one) =>
      add_condition(kind, one, ConditionLogic.of_texts(kind, one));

   private void add_condition(string kind, LogicOwner owner, string template)
   {
      string name = owner.source_name;
      JsonObject own = sources.logic.GetValueOrDefault((kind, name)) ?? empty(kind, name);

      if (template.Length == 0 && owner.tags.Count == 0)
      {
         add(own, owner);
         return;
      }

      JsonArray generated = template.Length > 0
         ? first_owner(EffectParser.parse(template, $"{kind} {name}{TEMPLATE_SUFFIX}")).array(HANDLERS)!
         : [];
      JsonObject merged = new(own) { [HANDLERS] = new JsonArray(generated.Concat(own.array(HANDLERS) ?? [])) };
      List<object?> tags = [.. owner.tags, .. (own.array("tags") ?? []).Where(tag =>
                                                                              !owner.tags.Contains(tag as string))];

      if (tags.Count > 0)
      {
         merged["tags"] = new JsonArray(tags);
      }

      add(merged, owner);
   }

   private static JsonObject first_owner(JsonObject tree) => tree.array("owners")!.objects().First();

   private static JsonObject standard_hit(string name)
   {
      JsonObject node = first_owner(EffectParser.parse(STANDARD_HIT));
      node.child("owner")!["name"] = name;
      return node;
   }

   private static JsonObject empty(string kind, string name)
   {
      return new JsonObject
      {
         ["owner"] = new JsonObject { ["kind"] = kind, ["name"] = name }, [HANDLERS] = new JsonArray(),
      };
   }
}
