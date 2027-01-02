/// Finds and renames the references to an entry of the battle data: in the manifests, the effect logic, and the files
/// the project's rename hooks follow.
public enum BattleReferences
{
   /// The lists whose entries effect code names.
   static let LOGIC_LISTS: Set = ["types", "categories", "moves", "species", "passives", "items", "statuses",
                                  "weathers"]

   /// The places that name an entry, in words.
   public static func users(_ project: BattleProject, _ kind: String, _ name: String) throws -> [String]
   {
      return try walk(project, kind, name, nil)
   }

   /// Renames an entry everywhere it is named, but not the entry itself, and says where that was. Runs inside
   /// `BattleProject.edit`.
   static func follow(_ project: BattleProject, _ kind: String, _ name: String, to new: String) throws -> [String]
   {
      return try walk(project, kind, name, new)
   }

   private static func members(_ data: JsonObject) -> [(place: String, member: JsonObject)]
   {
      return data.objects("parties").flatMap { party in
         party.objects("members").map { ("party \(party["name"].words)", $0) }
      }
   }

   private static func walk(_ project: BattleProject, _ kind: String, _ name: String, _ new: String?) throws -> [String]
   {
      let data = project.merged()
      var walk = ReferenceWalk(name, to: new)
      fields(data, kind, &walk)

      switch kind
      {
         case "types":
            types(data, &walk)

         case "moves":
            walk.found += try BestiaryReferences.follow_move(project, name, to: new)

         case "species":
            walk.found += try BestiaryReferences.follow_species(project, name, to: new)
            GrowthEdits.follow_species(data, &walk)

         case "items":
            GrowthEdits.follow_item(data, &walk)

            for party in data.objects("parties")
            {
               walk.items(party.array("items"), "party \(party["name"].words) items")
            }

            AiEdits.follow_item(data, &walk)

         case "statuses":
            RecruitEdits.follow_status(data, &walk)

         default:
            break
      }

      var found = walk.found

      switch kind
      {
         case "moves":
            found += FieldReferences.follow_move(data, name, to: new)

         case "passives":
            found += FieldReferences.follow_passive(data, name, to: new)

         case "items":
            found += FieldReferences.follow_item(data, name, to: new)

         default:
            break
      }

      found += CombineReferences.follow_entry(data, kind, name, to: new)

      if LOGIC_LISTS.contains(kind)
      {
         found += try LogicReferences.follow(project, [kind], name, to: new)
      }

      let label = "Rename \(BattleEntries.singular(kind)) \(name)"
      let change = BattleProject.Rename(kind: kind, old: name, new: new, label: label)
      return try found + project.rename_hooks.flatMap { try $0(project, change) }
   }

   /// The fields of the content and structure entries that name an entry of a list.
   private static func fields(_ data: JsonObject, _ kind: String, _ walk: inout ReferenceWalk)
   {
      let species = data.objects("species").map { ("species \($0["name"].words)", $0) }
      let forms = species.flatMap { place, entry in
         entry.objects("forms").map { ("\(place) form \($0["name"].words)", $0) }
      }

      switch kind
      {
         case "categories":
            data.objects("moves").forEach { walk.value($0, "category", "move \($0["name"].words)") }
            walk.value(data.child("rules")?.child("self_hit"), "category", "rules.self_hit.category")

            for key in BattleEntries.TYPE_TABLES
            {
               let table = data.child(key)
               table?.keys.forEach { walk.value(table, $0, "\(key) \($0)") }
            }

         case "moves":
            for (place, entry) in species
            {
               for learnt in entry.array("learnset")?.arrays ?? [] where learnt.count == BattleChecks.PAIR
               {
                  walk.items(JsonArray([learnt.items[1]]), "\(place) learnset")

                  if let new = walk.new, learnt.items[1].text == walk.old
                  {
                     learnt.items[1] = .string(new)
                  }
               }
            }

            members(data).forEach { walk.items($0.member.array("moves"), $0.place) }
            walk.value(data.child("rules"), "fallback_move", "rules.fallback_move")

            for key in [BattleEntries.TEACHABLE_KEY, BattleEntries.COMBINE_MOVES_KEY]
            {
               species.forEach { walk.items($1.array(key), "\($0) \(key)") }
            }

         case "species":
            members(data).forEach { walk.value($0.member, "species", $0.place) }

         case "passives":
            (species + forms).forEach { walk.items($1.array("passives"), $0) }

         case "items":
            members(data).forEach { walk.value($0.member, "item", $0.place) }

            for (place, entry) in species
            {
               entry.objects("unowned_items").forEach { walk.value($0, "item", "\(place) unowned_items") }
            }

            data.objects("shops").forEach { walk.items($0.array("items"), "shop \($0["name"].words)") }

         case "traits":
            members(data).forEach { walk.value($0.member, "trait", $0.place) }

         case "presenters":
            data.objects("parties").forEach { walk.items($0.array("presenters"), "party \($0["name"].words)") }

         default:
            break
      }
   }

   private static func types(_ data: JsonObject, _ walk: inout ReferenceWalk)
   {
      data.objects("moves").forEach { walk.value($0, "type", "move \($0["name"].words)") }

      for entry in data.objects("species")
      {
         let place = "species \(entry["name"].words)"
         walk.items(entry.array("types"), place)
         entry.objects("forms").forEach { walk.items($0.array("types"), "\(place) form \($0["name"].words)") }
      }

      for status in data.objects("statuses")
      {
         let place = "status \(status["name"].words)"
         walk.items(status.array("immune_types"), place)
         walk.value(status, "thawed_by_hit", place)
      }

      data.objects("weathers").forEach { walk.items($0.array("immune_types"), "weather \($0["name"].words)") }

      if ChartEdits.follow_type(data, walk.old, to: walk.new)
      {
         walk.found.append("chart")
      }

      // These tables name every type as a key.
      BattleEntries.TYPE_TABLES.forEach { walk.key(of: data.child($0), $0) }
   }
}
