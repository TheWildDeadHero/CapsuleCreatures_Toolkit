/// Tells the ruleset's own problems with the battle data from those of the other manifests: its pipelines and points
/// name stats, stages, statuses and moves of the data.
enum RulesetBinding
{
   /// Lists of the structure whose entries matter by name only.
   private static let RECORD_LISTS = ["statuses", "weathers", "volatiles", "side_conditions", "field_conditions"]

   /// Sections of the structure the engine's defaults, or the Blank template's, stand in for.
   private static let DROPPED = ["terms", "passive_slots"]
   private static let BLANK = ["formats", "learn", "exp_policy"]

   /// The fields of a move the pipelines take ranges of, with plain values.
   private static let MOVE_FIELDS = [("power", BattleEntries.NEW_POWER), ("accuracy", BattleChecks.PERCENT),
                                     ("crit_stage", 0)]

   private static let KEPT = ["schema", "id", BattleProject.RULESET_KEY, BattleManifest.STRUCTURE_KEY]

   /// A content manifest with only what binding the ruleset reads.
   /// - Parameter plain: whether the moves' numbers and the messages are replaced by ones that are never wrong.
   private static func content(_ content: JsonObject, _ structure: JsonObject, plain: Bool) -> JsonObject
   {
      let made = JsonObject()
      KEPT.filter(content.has).forEach { made[$0] = content[$0] }

      let types = content.objects("types").compactMap { $0.text("name") }
      made["types"] = .array(JsonArray(types.map { ["name": .string($0), "color": 0] }))

      let bases = structure.objects("resources").filter { $0.text("scope") == "move" }.compactMap { $0.text("base") }

      let moves = content.objects("moves").filter { $0.text("name") != nil }.map { move in
         let kept = JsonObject([("name", move["name"])])
         kept.set("type", (move.text("type").flatMap { types.contains($0) ? $0 : nil } ?? types.first).map(Json.string))
         kept.set("category", move.text("category").map(Json.string))

         for (key, value) in MOVE_FIELDS where move.has(key)
         {
            kept[key] = plain ? .int(value) : move[key]
         }

         for base in bases
         {
            kept[base] = plain ? .int(BattleEntries.NEW_RESOURCE_BASE)
                               : move.get(base, missing: .int(BattleEntries.NEW_RESOURCE_BASE))
         }

         return Json.object(kept)
      }

      made["moves"] = .array(JsonArray(moves))
      let messages = content.child("messages")

      if let messages, !plain
      {
         made["messages"] = .object(messages)
      }
      else
      {
         let keys = BattleMessages.REQUIRED_MESSAGES + (messages?.keys ?? [])
         let named = JsonObject()
         keys.forEach { named[$0] = .string($0) }
         made["messages"] = .object(named)
      }

      return made
   }

   /// A structure manifest without the sections whose own problems are not the ruleset's.
   private static func structure(_ structure: JsonObject) -> JsonObject
   {
      let made = structure.copy()

      for key in RECORD_LISTS where made.array(key) != nil
      {
         let named = made.objects(key).compactMap { $0.text("name") }.map { name in
            let entry = BattleEntries.new_entry(key)
            entry["name"] = .string(name)
            return Json.object(entry)
         }
         made[key] = .array(JsonArray(named))
      }

      DROPPED.forEach(made.remove)
      let blank = BlankBattle.structure()
      BLANK.forEach { made[$0] = blank[$0] }
      return made
   }

   /// The ruleset's own problem with the structure, whatever is wrong elsewhere.
   private static func own_problem(_ project: BattleProject) -> String?
   {
      let prefix = "\(Files.name(of: project.ruleset.path)):"
      let given = project.structure.data
      let attempts = [(false, given), (true, given), (true, structure(given))]

      for (plain, structure) in attempts
      {
         var inputs = project.inputs()
         inputs.sources.documents[project.structure.path] = .object(structure)
         inputs.sources.documents[project.battle.path] = .object(content(project.battle.data, structure, plain: plain))

         do
         {
            _ = try CompiledBattle(project.battle.path, inputs)
            return nil
         }
         catch
         {
            let problem = words(for: error)

            if problem.hasPrefix(prefix)
            {
               return problem
            }
         }
      }

      return nil
   }

   /// The problem the ruleset has with the data as the documents hold it now, or nil.
   static func problem(_ project: BattleProject) -> String?
   {
      let problem = project.problem_now()
      let is_own = problem?.hasPrefix("\(Files.name(of: project.ruleset.path)):") ?? true
      return is_own ? problem : own_problem(project)
   }

   /// Refuses a removal the ruleset does not take. Call it after the removal, inside the edit.
   /// - Parameter before: the problem before the removal.
   static func check_kept(_ project: BattleProject, _ what: String, _ before: String?) throws
   {
      if let after = problem(project), after != before
      {
         throw DocumentError("\(what) is still needed by the ruleset: \(after)")
      }
   }
}
