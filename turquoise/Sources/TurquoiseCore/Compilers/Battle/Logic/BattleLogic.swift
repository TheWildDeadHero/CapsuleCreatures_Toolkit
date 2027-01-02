/// The code of everything that owns some: moves, passives, items, conditions and the game's own rules, as one
/// program bank (parts of the engine's tools/battlec/logic.py).
public struct BattleLogic
{
   /// Most of a battle's own texts, cues and tags.
   static let MAX_TEXTS = 0x7FFF
   static let MAX_CUES = 0xFF
   static let MAX_TAGS = EffectLanguage.MAX_TAGS

   /// Placeholders of a battle's own texts.
   private static let TEXT_ARGS: Set = ["user", "target"]

   private static let STANDARD_NAME = "standard"

   /// The hit of a damaging move without code: once per target, while both are there.
   private static let STANDARD_HIT = """
      move "\(STANDARD_NAME)" {
         hit {
            if target.alive and user.alive {
               damage;
               yield;
            }
            yield;
         }
      }

      """

   /// What an error calls the code a condition's fields stand for.
   private static let TEMPLATE_SUFFIX = " (template)"

   /// The code of every owner.
   public let bank: EffectBank

   /// Who each owner of the bank is.
   public let owners: [OwnerKey]

   /// What the code belongs to.
   struct Content
   {
      let names: BattleNamesTable
      let moves: [BattleMoves.Move]
      let categories: [BattleStats.Category]
      let conditions: BattleCatalog.ConditionLists

      /// Whether each passive and each item is announced when its code runs.
      let announced: [String: [Bool]]

      /// The point handlers of each owner.
      let spans: [OwnerKey: PointHandlers.Span]
   }

   /// The battle's own texts by name.
   static func texts(_ battle: JsonObject, _ where_: String,
                     _ texts: BattleTexts) throws -> [(name: String, codes: [Int])]
   {
      guard let given = battle.get("texts", missing: .object(JsonObject())).object, given.keys.count <= MAX_TEXTS else
      {
         throw ManifestError("\(where_): texts must map names to texts (at most \(MAX_TEXTS))")
      }

      return try given.entries.map { ($0, try texts.text($1, "\(where_): texts.\($0)", TEXT_ARGS)) }
   }

   /// A list of plain names: cues or tags.
   static func names(_ battle: JsonObject, _ key: String, _ most: Int, _ where_: String) throws -> [String]
   {
      guard let given = battle.get(key, missing: []).array, given.texts.count == given.count,
            Set(given.texts).count == given.count, given.count <= most else
      {
         throw ManifestError("\(where_): \(key) must be a list of distinct names (at most \(most))")
      }

      return given.texts
   }

   private static func empty(_ key: OwnerKey) -> JsonObject
   {
      let own: JsonObject = JsonObject([("kind", .string(key.kind)), ("name", .string(key.name))])
      return JsonObject([("owner", .object(own)), ("handlers", [])])
   }

   private static func standard_hit(_ name: String) throws -> JsonObject
   {
      let node = try EffectParser.owner(of: STANDARD_HIT)
      node.child("owner")?["name"] = .string(name)
      return node
   }

   private static func with(_ key: String, _ value: Json, in owner: JsonObject) -> JsonObject
   {
      let made = owner.shallow_copy()
      made[key] = value
      return made
   }

   /// A move's code; a damaging one that says nothing about its hit has the usual one.
   private static func move(_ name: String, _ own: JsonObject?, is_damaging: Bool) throws -> JsonObject
   {
      guard let own else
      {
         return is_damaging ? try standard_hit(name) : empty(OwnerKey("move", name))
      }

      let handlers = own.objects("handlers")

      guard is_damaging, !handlers.contains(where: { $0.text("phase") == "hit" }) else
      {
         return own
      }

      let damage = JsonObject([("stmt", "damage")])
      let hit = JsonObject([("phase", "hit"), ("body", EffectParser.objects([damage]))])
      return with("handlers", EffectParser.objects(handlers + [hit]), in: own)
   }

   /// A condition's code: first what its fields stand for, then its own.
   private static func condition(_ key: OwnerKey, _ own: JsonObject?, template: String,
                                 tags: [String]) throws -> JsonObject
   {
      let own = own ?? empty(key)

      guard !template.isEmpty || !tags.isEmpty else
      {
         return own
      }

      let file = "\(key.kind) \(key.name)\(TEMPLATE_SUFFIX)"
      let generated = template.isEmpty ? [] : try EffectParser.owner(of: template, file).objects("handlers")
      let made = with("handlers", EffectParser.objects(generated + own.objects("handlers")), in: own)
      let all_tags = tags + own.texts("tags").filter { !tags.contains($0) }

      if !all_tags.isEmpty
      {
         made["tags"] = .array(JsonArray(all_tags.map(Json.string)))
      }

      return made
   }

   /// Refuses code of an owner the battle does not list.
   private static func check_known(_ logic: OrderedMap<OwnerKey, JsonObject>, _ names: BattleNamesTable,
                                   _ where_: String) throws
   {
      for key in logic.keys
      {
         guard let list = LogicSources.LOGIC_KINDS[key.kind], !names[list].contains(key.name) else
         {
            continue
         }

         throw ManifestError("\(where_): .ceffect logic of an unknown \(key.kind) \(JsonText.repr(key.name)) (not in " +
                             "the manifest's \(list))")
      }
   }

   /// Every owner with its code, in the order of the engine's numbers.
   private static func nodes(_ logic: OrderedMap<OwnerKey, JsonObject>,
                             _ content: Content) throws -> [(OwnerKey, JsonObject)]
   {
      var found = try zip(content.names["moves"], content.moves).map { name, move in
         let key = OwnerKey("move", name)
         let is_damaging = content.categories[move.category].is_damaging && move.power != 0
         return (key, try self.move(name, logic[key], is_damaging: is_damaging))
      }

      for (kind, list) in [("passive", "passives"), ("item", "items")]
      {
         found += zip(content.names[list], content.announced[list] ?? []).map { name, is_announced in
            let key = OwnerKey(kind, name)
            let own = logic[key] ?? empty(key)
            return (key, is_announced ? with("announce", true, in: own) : own)
         }
      }

      let conditions = content.conditions
      let templates =
         conditions.statuses.map { (OwnerKey("status", $0.source_name), ConditionTemplates.status($0), $0.tags) } +
         conditions.weathers.map { (OwnerKey("weather", $0.source_name), ConditionTemplates.weather($0), $0.tags) } +
         conditions.volatiles.map { (OwnerKey("volatile", $0.source_name), ConditionTemplates.volatile($0), $0.tags) } +
         shown("side_condition", conditions.side_conditions) + shown("field_condition", conditions.field_conditions)

      found += try templates.map { key, template, tags in
         (key, try condition(key, logic[key], template: template, tags: tags))
      }

      // The game's own rules come last, so that they move no other owner's number.
      return found + logic.entries.filter { $0.0.kind == LogicSources.GLOBAL_KIND }
   }

   private static func shown(_ kind: String,
                             _ conditions: [BattleConditions.Condition]) -> [(OwnerKey, String, [String])]
   {
      return conditions.map { (OwnerKey(kind, $0.source_name), ConditionTemplates.condition(kind, $0), $0.tags) }
   }

   /// Compiles all code.
   init(_ sources: LogicSources, _ content: Content, _ catalog: EffectCatalog, _ handlers: PointHandlers,
        _ where_: String) throws
   {
      try BattleLogic.check_known(sources.logic, content.names, where_)
      let nodes = try BattleLogic.nodes(sources.logic, content)
      let compiler = EffectCompiler(nodes.map(\.1), catalog, where_, sources.places).run()
      let errors = compiler.errors

      guard errors.isEmpty else
      {
         throw ManifestError(errors.map(\.message).joined(separator: "; "))
      }

      for (index, (key, _)) in nodes.enumerated()
      {
         let span = content.spans[key] ?? PointHandlers.Span()

         compiler.owners[index].handlers += handlers.table[span.range].map {
            EffectOwner.Handler(hook: $0.hook - PointHandlers.POINT_BASE, flags: EffectOwner.HANDLER_POINT,
                                program: $0.first)
         }
      }

      for program in compiler.programs
         where EffectLanguage.CONDITION_KINDS.contains(compiler.owners[program.owner].kind) &&
               EffectHooks.YIELD_HOOKS.contains(program.hook) && program.flags & EffectProgram.YIELDS != 0
      {
         throw ManifestError("\(where_): \(program.label): residual phases cannot yield or ask in this engine yet")
      }

      bank = EffectBank(compiler)
      owners = nodes.map(\.0)
   }

   /// The hooks each passive or item has code for.
   func hooks(of kind: String) -> [Set<String>]
   {
      return owners.indices.filter { owners[$0].kind == kind }.map(bank.hooks)
   }

   /// Whether some code waits, which the end of a turn must land.
   var has_delays: Bool
   {
      return EffectAssembler.instructions(bank.code).contains { BattleLogic.DELAYS.contains($0.operation.name) }
   }

   private static let DELAYS: Set = ["Delay", "DelayHit"]
}
