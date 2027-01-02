import Foundation

/// The places in the game's saved scenarios that name a condition or a resource, for the pages that rename or remove
/// one.
public enum ScenarioUses
{
   private static let BATTLERS_KEY = "pokes"
   private static let RESOURCES_KEY = "resources"

   /// Most places shown of one scenario.
   private static let SHOWN = 8

   /// The saved scenarios that can be read, with their names.
   private static func scenarios(_ project: BattleProject) -> [(name: String, content: JsonObject)]
   {
      return BenchScenario.paths(project).compactMap { path in
         (try? JsonText.load(path)).map { (BenchScenario.relative_name(project, path), $0) }
      }
   }

   /// Whether a list or an object of names has one.
   private static func has(_ names: Json, _ name: String) -> Bool
   {
      return names.object?.has(name) ?? names.array?.items.contains(.string(name)) ?? false
   }

   /// The places naming a status, a volatile or a weather; other kinds have none.
   public static func of_condition(_ project: BattleProject, _ kind: String, _ name: String) -> [String]
   {
      return scenarios(project).flatMap { scenario, content -> [String] in
         let places = content.objects(BATTLERS_KEY).enumerated().compactMap { index, battler -> String? in
            switch kind
            {
               case "volatile" where has(battler["volatiles"], name) || has(battler["counters"], name):
                  return "\(BATTLERS_KEY)[\(index)]"

               case "status" where battler.text("status") == name:
                  return "\(BATTLERS_KEY)[\(index)].status"

               default:
                  return nil
            }
         }
         let is_weather = kind == "weather" && content.child("field")?.text("weather") == name
         return (places + (is_weather ? ["field.weather"] : [])).prefix(SHOWN).map { "\(scenario): \($0)" }
      }
   }

   /// The battlers and party members that start with an amount of a resource.
   public static func of_resource(_ project: BattleProject, _ name: String) -> [String]
   {
      func users(_ list: JsonArray?, _ word: String) -> [String]
      {
         return (list?.items ?? []).enumerated().compactMap { index, entry in
            entry.object.map { has($0[RESOURCES_KEY], name) } == true ? "\(word) \(index)" : nil
         }
      }

      return scenarios(project).flatMap { scenario, content -> [String] in
         let members = (content.array("parties")?.items ?? []).enumerated().flatMap { index, party in
            users(party.object?.array("members"), "party \(index) member")
         }
         return (members + users(content.array(BATTLERS_KEY), "poke")).map { "bench \(scenario) \($0)" }
      }
   }
}
