import Foundation
@testable import TurquoiseCore

/// A small battle in a folder of its own: the Blank template with two species, a move and an item.
final class TestBattle
{
   static let SPECIES = "Wisp"
   static let OTHER_SPECIES = "Ember"
   static let MOVE = "Nudge"
   static let ITEM = "Tonic"
   static let LEVEL = 5

   /// The characters of the page from the space on; the digits are at the engine's own codes.
   private static let PAGE: Json = ["schema": "capsule.codepage/1", "id": "test",
                                    "ranges": [["first": 32, "chars": .string(characters)]]]

   private static let FIRST_CHARACTER: UInt8 = 32
   private static let LAST_CHARACTER: UInt8 = 126

   private static var characters: String
   {
      return String(decoding: FIRST_CHARACTER...LAST_CHARACTER, as: UTF8.self)
   }

   let project: BattleProject
   let folder = Files.join(FileManager.default.temporaryDirectory.path, "turquoise-battle-\(UUID().uuidString)")

   init() throws
   {
      try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
      let page = try CodePage(TestBattle.PAGE.object!, "page")
      let project = try BattleProject.create(Files.join(folder, "battle.json"), page: page)
      self.project = project

      try project.edit("Fill")
      {
         _ = try BattleEntries.add(project, "moves", TestBattle.MOVE)
         _ = try BattleEntries.add(project, "items", TestBattle.ITEM)

         for species in [TestBattle.SPECIES, TestBattle.OTHER_SPECIES]
         {
            _ = try BattleEntries.add(project, "species", species)
            try LearnsetEdits.learn(project, species, 1, TestBattle.MOVE)
         }
      }
   }

   deinit
   {
      try? FileManager.default.removeItem(atPath: folder)
   }

   /// Adds an effect source with some code.
   func add_code(_ kind: String, _ name: String, _ text: String) throws
   {
      let reference = "\(kind):\(name)"
      try project.edit("Add code")
      {
         _ = try LogicOwners.add(project, kind, name)
         try LogicOwners.set_text(project, reference, text)
      }
   }

   /// The project as its files hold it after a save.
   func reopened() throws -> BattleProject
   {
      try project.save_all()
      return try BattleProject.open(project.battle.path, page: project.page)
   }
}
