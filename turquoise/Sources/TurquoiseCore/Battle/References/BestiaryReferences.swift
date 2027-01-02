/// Follows renames of moves and species into the game's bestiary: its entries, the values of its species parameters
/// and the moves its research tasks count.
enum BestiaryReferences
{
   static let SCHEMA = "capsule.bestiary/1"

   /// The bestiary of the battle data's game, when its species come from this battle manifest; else nil.
   static func file(of project: BattleProject) -> String?
   {
      guard let manifest = ProjectManifest.find(for: project.battle.path), let data = try? JsonText.load(manifest),
            let files = try? ProjectManifest.files(data, at: manifest), let bestiary = files["bestiary"],
            Files.is_file(bestiary) else
      {
         return nil
      }

      let from_world = files["maps"].flatMap { world in
         (try? JsonText.load(world))?.text("battle").map { Files.join(Files.folder(of: world), $0) }
      }
      let battle = files["battle"] ?? from_world
      return battle.map(Files.real_path) == Files.real_path(project.battle.path) ? bestiary : nil
   }

   /// The places that name a move; with a new name they follow, in the step open now.
   static func follow_move(_ project: BattleProject, _ name: String, to new: String?) throws -> [String]
   {
      return try follow(project, name, to: new, "Rename move \(name)", BestiaryFollow.moves)
   }

   /// The places that name a species; with a new name they follow, in the step open now.
   static func follow_species(_ project: BattleProject, _ name: String, to new: String?) throws -> [String]
   {
      return try follow(project, name, to: new, "Rename species \(name)", BestiaryFollow.species)
   }

   private static func follow(_ project: BattleProject, _ name: String, to new: String?, _ label: String,
                              _ places: (JsonObject, String, String, String?) -> [String]) throws -> [String]
   {
      guard name != new, let path = file(of: project) else
      {
         return []
      }

      let file = Files.name(of: path)
      let found = places(try project.files.read(path), file, name, nil)

      if new != nil, !found.isEmpty
      {
         let document = try project.follower(path, schema: SCHEMA)
         try document.edit(label) { _ = places(document.data, file, name, new) }
      }

      return found
   }
}
