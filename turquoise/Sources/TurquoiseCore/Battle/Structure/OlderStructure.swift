import Foundation

/// Battle data written for older engines, whose stages were fixed and whose chart held multipliers. The editor offers
/// to bring it up to date as one undo step; the changes run inside `BattleProject.edit`.
public enum OlderStructure
{
   private static let NAMES_KEY = "stage_names"
   private static let STAT_FLAG = "stage"
   private static let RULES_KEY = "rules"

   /// The stages every battle had, in their order: the name and the kind.
   private static let FIXED = [("accuracy", "accuracy"), ("evasion", "evasion"), ("critical", "crit")]

   /// The rules that held a kind's multipliers. Evasion used accuracy's without saying so.
   private static let TABLES = [("stat_stages", "stat"), ("accuracy_stages", "accuracy"), ("crit_odds", "crit")]
   private static let CRIT_KIND = "crit"
   private static let RANGE: Json = [-6, 6]
   private static let CRIT_RANGE: Json = [0, 4]

   private static func stats(_ project: BattleProject) -> [JsonObject] { project.rows("stats") }

   /// The file that holds the stages' older names: data never split has them in the battle manifest.
   private static func names_holder(_ project: BattleProject) -> JsonObject?
   {
      return [project.battle.data, project.structure.data].first { $0.has(NAMES_KEY) }
   }

   private static func has_older_stages(_ project: BattleProject) -> Bool
   {
      let rules = project.data_of(RULES_KEY).child(RULES_KEY)

      return names_holder(project) != nil || TABLES.contains { rules?.has($0.0) == true } ||
             stats(project).contains { $0.has(STAT_FLAG) }
   }

   /// Whether the stages or the type chart have an older form.
   public static func needs_migration(_ project: BattleProject) -> Bool
   {
      return has_older_stages(project) || ChartEdits.needs_migration(project)
   }

   /// Takes a member out of an object.
   private static func taken(_ key: String, from object: JsonObject?) -> Json?
   {
      guard let object, object.has(key) else
      {
         return .none
      }

      let value = object[key]
      object.remove(key)
      return .some(value)
   }

   /// Writes the older stages as the list the engine takes now: accuracy, evasion, critical hits, then a stage for
   /// every stat that had one. Says whether they had an older form.
   @discardableResult
   static func migrate_stages(_ project: BattleProject) -> Bool
   {
      guard has_older_stages(project) else
      {
         return false
      }

      let rules = project.data_of(RULES_KEY).child(RULES_KEY)
      let names = taken(NAMES_KEY, from: names_holder(project))?.object
      let tables = Dictionary(uniqueKeysWithValues: TABLES.map { ($0.1, taken($0.0, from: rules)?.array) })
      let made = JsonArray(project.data_of(StageEdits.STAGES_KEY).array(StageEdits.STAGES_KEY)?.items ?? [])
      let kinds = Set(made.items.compactMap(\.object).compactMap(StageEdits.kind))

      func stage(_ parts: [(String, Json)], _ kind: String)
      {
         let entry = JsonObject(parts)
         entry["range"] = (kind == CRIT_KIND ? CRIT_RANGE : RANGE).copy()

         if let table = tables[kind] ?? nil
         {
            entry["table"] = Json.array(table).copy()
         }

         made.items.append(.object(entry))
      }

      for (name, kind) in FIXED where !kinds.contains(kind)
      {
         let label = names?.text(name).map { [("label", Json.string($0))] } ?? []
         stage([("name", .string(name)), ("kind", .string(kind))] + label, kind)
      }

      for stat in stats(project)
      {
         let is_staged = taken(STAT_FLAG, from: stat) ?? .bool(stat["pool"] != true)
         let is_there = made.items.contains { $0.object.map { $0["stat"] == stat["name"] } == true }

         if is_staged == true && !is_there
         {
            stage([("stat", stat["name"])], StageEdits.STAT_KIND)
         }
      }

      project.data_of(StageEdits.STAGES_KEY)[StageEdits.STAGES_KEY] = .array(made)
      return true
   }

   /// Brings the stages and the chart up to date. Returns what had an older form: "stages", "chart".
   @discardableResult
   public static func migrate(_ project: BattleProject) -> [String]
   {
      let stages = migrate_stages(project)
      let chart = ChartEdits.migrate(project)
      return (stages ? ["stages"] : []) + (chart ? ["chart"] : [])
   }
}
