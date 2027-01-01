/// The names effect code may use, from the manifests as they are now with unsaved changes.
public enum LogicNames
{
   private typealias Entry = EffectCatalog.Entry

   static let MOVE_SCOPE = BattleResources.SCOPES[1]

   /// The lists whose entries' names are taken as they are.
   private static let ENTRY_LISTS = ["types", "categories", "statuses", "weathers", "moves", "items", "passives",
                                     "species"]
   private static let CONDITION_LISTS = ["volatiles", "side_conditions", "field_conditions"]
   private static let LATER_LISTS = ["species_fields", "delayed_hits", "ai_profiles", "field_effects", "step_effects",
                                     CombineRecord.COMBINE_KEY]

   private static func texts(_ project: BattleProject, _ key: String) -> [String]
   {
      return project.data_of(key).array(key)?.texts ?? []
   }

   private static func given_messages(_ project: BattleProject) -> [String?]
   {
      return BattleMessages.declared_messages(project.section("messages") ?? JsonObject())
   }

   // -- combinations -------------------------------------------------------------------------------------------------

   private typealias Slot = (method: String, role: String, record: Int?, index: Int)

   private static func slots(_ project: BattleProject) -> [[Slot]]
   {
      return ExpressionPlaces.methods(project.merged()).map { method in
         var records = 0

         return ExpressionPlaces.slots(of: method).enumerated().map { index, slot in
            let is_item = slot.has(CombineRecord.ITEM_KEY)
            records += is_item ? 0 : 1
            return (method["name"].words, slot.get("role", missing: "").words, is_item ? nil : records - 1, index)
         }
      }
   }

   /// The slots of creatures by role; nil when two methods give a role different places.
   private static func record_roles(_ project: BattleProject) -> OrderedMap<String, Int?>
   {
      return CombineRecord.slot_roles(places: slots(project).map { slots in
         OrderedMap(slots.compactMap { slot in slot.record.map { (slot.role, $0) } })
      })
   }

   private static func item_roles(_ project: BattleProject) -> OrderedMap<String, Int?>
   {
      return CombineRecord.item_roles(slots: slots(project).flatMap { slots in
         slots.filter { $0.record == nil }.map { ($0.method, $0.role, $0.index) }
      })
   }

   // -- the lists ----------------------------------------------------------------------------------------------------

   /// Every list of names, by the effect compiler's word for it.
   public static func lists(_ project: BattleProject) -> OrderedMap<String, [String]>
   {
      var lists = OrderedMap((ENTRY_LISTS + [BattleResources.RESOURCES_KEY]).map { ($0, project.names_of($0)) })
      lists["stats"] = project.stat_names
      lists["stages"] = StageEdits.names(project)
      CONDITION_LISTS.forEach { lists[$0] = project.names_of($0) }

      let volatiles = condition_entries(project)["volatiles"] ?? []
      lists["counters"] = volatiles.filter(\.has_counter).map(\.name)
      lists["words"] = volatiles.filter(\.has_word).map(\.name)
      lists["move_flags"] = texts(project, "move_flags")
      lists["texts"] = project.section("texts")?.keys ?? []
      lists["tags"] = texts(project, "tags")
      lists["cues"] = texts(project, "cues")
      lists["messages"] = given_messages(project).compactMap { $0 }
      lists["points"] = PipelineEdits.point_names(project)
      lists["roles"] = RecordEdits.role_names(project)
      LATER_LISTS.forEach { lists[$0] = project.names_of($0) }
      lists["combine_slots"] = record_roles(project).keys
      lists["combine_items"] = item_roles(project).entries.filter { $0.1 != nil }.map(\.0)
      lists["forms"] = GrowthSpecies.form_names(project.rows("species").map(Json.object))
      BattleContext.LISTS.forEach { lists[$0] = BattleContextEdits.names(project, $0) }
      return lists
   }

   /// The resources each move has a pool of its own of.
   static func move_resources(_ project: BattleProject) -> [String]
   {
      return project.rows(BattleResources.RESOURCES_KEY).filter { $0.text("scope") == MOVE_SCOPE }
         .compactMap { $0.text("name") }
   }

   /// The conditions with what the effect compiler asks about them.
   private static func condition_entries(_ project: BattleProject) -> [String: [Entry]]
   {
      var number = 0

      let entries = { (key: String, moments: [String]?, make: (inout Entry, JsonObject) -> Void) -> [Entry] in
         project.rows(key).filter { $0.text("name") != nil }.map { row in
            var entry = Entry(row.text("name")!)

            for (moment, text) in row.child("texts").map({ Array($0.entries) }) ?? []
               where !text.is_null && moments?.contains(moment) != false
            {
               entry.texts[moment] = number
               number += 1
            }

            make(&entry, row)
            return entry
         }
      }
      let turns = { (entry: inout Entry, row: JsonObject) in entry.turns = row.integer("turns") ?? 0 }

      return ["statuses": entries("statuses", BattleConditions.STATUS_TEXTS) { _, _ in },
              "weathers": entries("weathers", BattleConditions.WEATHER_TEXTS, turns),
              "volatiles": entries("volatiles", nil) { entry, row in
                 entry.has_counter = row["counter"].is_truthy || row.array("duration") != nil || row.has("chain")
                 entry.has_word = row["word"].is_truthy
              },
              "side_conditions": entries("side_conditions", nil, turns),
              "field_conditions": entries("field_conditions", nil, turns)]
   }

   /// The names as the effect compiler takes them.
   static func catalog(_ project: BattleProject) throws -> EffectCatalog
   {
      let lists = lists(project)
      var names = BattleNamesTable()
      names.lists = lists
      names.messages = given_messages(project)
      let qualified = slots(project).flatMap { slots in
         slots.compactMap { slot in slot.record.map { ("\(slot.method).\(slot.role)", Optional($0)) } }
      }
      names.combine_slots = record_roles(project).entries.map { ($0, $1) } + Array(OrderedMap(qualified).entries)
      names.combine_items = item_roles(project).entries.map { ($0, $1) }

      return try BattleCatalog.of_logic(names, entries: condition_entries(project),
                                        try? project.compiled_layout(), points: lists["points"] ?? [],
                                        texts: lists["texts"] ?? [], cues: lists["cues"] ?? [])
   }
}
