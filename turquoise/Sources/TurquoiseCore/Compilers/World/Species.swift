import Foundation

/// The species of a battle manifest, numbered as the battle compiler does.
public struct Species
{
   private static let DEFAULT_LEVEL_MAX = 255
   private static let LEVEL_LIMITS = 2...255
   private static let NAME_SPACE = "species"

   /// Their names, by number.
   public let names: [String]

   /// The rules' highest level.
   public let level_max: Int

   /// The battle manifest's battle_context section, or an empty one.
   let context: JsonObject

   private let file: String
   private let numbers: [UInt32: Int]

   /// Reads a battle manifest's species, without compiling its battles.
   public init(battle path: String, _ sources: ManifestSources) throws
   {
      let full_path = Files.full_path(path)
      file = Files.name(of: full_path)

      guard try sources.load(full_path, "world battle").object?.text("schema") == BattleManifest.SCHEMA else
      {
         throw ManifestError("world battle: \(file) is not a \(BattleManifest.SCHEMA) manifest")
      }

      let battle: JsonObject

      do
      {
         battle = try BattleManifest.read(full_path, sources)
      }
      catch let error as ManifestError
      {
         throw ManifestError("world battle: \(error.message)")
      }

      let given = battle.objects("species").map { $0.text("name") ?? "" }

      guard given.allSatisfy({ !$0.isEmpty }) else
      {
         throw ManifestError("world battle: \(file): every species needs a name")
      }

      // The battle compiler reports a wrong highest level; levels here are then checked against the default.
      let highest = battle.child("rules")?.integer("level_max") ?? Species.DEFAULT_LEVEL_MAX
      level_max = Species.LEVEL_LIMITS.contains(highest) ? highest : Species.DEFAULT_LEVEL_MAX
      context = battle.child("battle_context") ?? JsonObject()

      let keyed = try given.map { name in
         (key: try Manifests.asset_key(Species.NAME_SPACE, name, "battle species \(JsonText.repr(name))"), name: name)
      }.sorted { ($0.key, $0.name) < ($1.key, $1.name) }

      names = keyed.map(\.name)
      numbers = Dictionary(keyed.enumerated().map { ($1.key, $0) }, uniquingKeysWith: { _, last in last })
   }

   /// A species' number. Capitals and spacing of the name do not matter.
   public func number(of value: Json, _ where_: String) throws -> Int
   {
      guard let name = value.text, !name.is_blank else
      {
         throw ManifestError("\(where_): species needs a name")
      }

      guard let number = numbers[try Manifests.asset_key(Species.NAME_SPACE, name, where_)] else
      {
         throw ManifestError("\(where_): unknown species \(JsonText.repr(name)) (not in \(file))")
      }

      return number
   }
}

extension String
{
   /// Whether it is empty or only spaces.
   var is_blank: Bool { allSatisfy(\.isWhitespace) }
}
