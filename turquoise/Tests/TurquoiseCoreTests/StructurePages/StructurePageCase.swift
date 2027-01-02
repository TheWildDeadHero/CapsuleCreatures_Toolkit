import XCTest
@testable import TurquoiseCore

/// Opens the Battle page on a copy of the engine's starter battle and uses its pages as a user does.
class StructurePageCase: XCTestCase
{
   /// Names the engine whose sample is used.
   static let ENGINE = "TURQUOISE_TEST_ENGINE"

   private static let SAMPLE = "samples/starter"

   let host = SilentHost()
   private(set) var page: BattlePage!
   private(set) var status = ""
   private(set) var folder = ""

   var project: BattleProject { page.project! }
   var structure: JsonObject { project.structure.data }

   /// The page's id that a test class is about.
   var id: String { "" }

   override func setUpWithError() throws
   {
      let engine = ProcessInfo.processInfo.environment[StructurePageCase.ENGINE] ?? ""
      try XCTSkipIf(!Files.is_folder(engine), "\(StructurePageCase.ENGINE) names no engine")
      setenv("CAPSULE_ENGINE", engine, 1)
      let root = Files.join(FileManager.default.temporaryDirectory.path, "turquoise-pages-\(UUID().uuidString)")
      try FileManager.default.createDirectory(atPath: root, withIntermediateDirectories: true)
      folder = Files.join(root, "battle")
      try FileManager.default.copyItem(atPath: Files.join(engine, StructurePageCase.SAMPLE), toPath: folder)

      page = BattlePage()
      page.host = host
      page.on_status = { [unowned self] in status = $0 }
      try page.open(Files.join(folder, "battle.json"))

      if !id.isEmpty
      {
         XCTAssertTrue(page.show_page(id))
      }
   }

   override func tearDown()
   {
      unsetenv("CAPSULE_ENGINE")

      if !folder.isEmpty
      {
         try? FileManager.default.removeItem(atPath: Files.folder(of: folder))
      }
   }

   /// What the window shows now.
   var view: Node { page.view() }

   /// What a refused change told, or the last question.
   var told: String { host.asked.last ?? "" }

   /// Whether the page shows a text with these words.
   func shows(_ words: String) -> Bool
   {
      return view.all.contains { $0.label?.contains(words) == true }
   }

   /// The texts the page shows besides its controls.
   var texts: [String]
   {
      return view.all.compactMap
      {
         guard case .label(let text, _) = $0.kind else
         {
            return nil
         }

         return text
      }
   }

   /// The drop-down list with a label, disabled or not.
   func choice(_ label: String) -> Choice?
   {
      for case .choice(let choice) in view.all.map(\.kind) where choice.label == label
      {
         return choice
      }

      return nil
   }

   /// A section's or list's data.
   func data(_ key: String) -> Json { structure[key] }

   /// An entry of a list of the structure.
   func record(_ list: String, _ name: String) throws -> JsonObject
   {
      return try XCTUnwrap(structure.objects(list).first { $0.text("name") == name })
   }

   func names(_ list: String) -> [String] { structure.objects(list).compactMap { $0.text("name") } }

   /// Uses a control and checks that the data compiles after it.
   func use(_ work: (Node) throws -> Void, file: StaticString = #filePath, line: UInt = #line) throws
   {
      try work(view)
      XCTAssertEqual(project.target_problems(), [], told, file: file, line: line)
   }

   /// Answers the next question with a text.
   func answer(_ text: String) { host.answer(.text(text)) }

   /// Answers the next question by picking a name.
   func answer_pick(_ label: String, _ name: String) { host.answer(.form { try $0.view().pick(label, name) }) }

   /// Checks that a control opens one of the logic pages, and comes back.
   func check_link(_ work: () throws -> Void, file: StaticString = #filePath, line: UInt = #line) throws
   {
      try work()
      XCTAssertEqual(page.shown?.group, .logic, file: file, line: line)
      XCTAssertTrue(page.show_page(id), file: file, line: line)
   }

   /// Checks that a change is one undo step: the data is as before after one Undo.
   func check_one_step(_ work: () throws -> Void, file: StaticString = #filePath, line: UInt = #line) throws
   {
      let before = structure.copy()
      try work()
      XCTAssertNotEqual(before, structure, told, file: file, line: line)
      page.undo()
      XCTAssertEqual(before, structure, file: file, line: line)
      page.redo()
   }
}
