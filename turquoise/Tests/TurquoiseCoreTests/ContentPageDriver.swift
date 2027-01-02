import XCTest
@testable import TurquoiseCore

/// Uses a page of the Battle page's Content group as a user does, on a small battle of its own.
final class ContentPageDriver<Page: BattlePanel>
{
   /// Names a real engine, whose own test battles some tests open copies of.
   private let engine_name = "TURQUOISE_TEST_ENGINE"
   private static var SAMPLES: String { "tests/data" }
   private static var CODE_PAGE: String { "assets/text/ascii.codepage.json" }

   /// The small battle, or nil for an engine's.
   private var battle: TestBattle?
   private var folder: String?

   let project: BattleProject
   let page: Page
   let host = SilentHost()

   /// What the page said in the status line, and the pages it asked for, oldest first.
   private(set) var said: [String] = []
   private(set) var shown: [String] = []

   init(_ prepare: (BattleProject) throws -> Void = { _ in }) throws
   {
      let battle = try TestBattle()
      self.battle = battle
      project = battle.project
      page = Page(battle.project)
      connect()
      try project.edit("Prepare") { try prepare(project) }
   }

   /// Opens a copy of one of the engine's test battles. The test is skipped without an engine.
   init(sample: String) throws
   {
      let engine = ProcessInfo.processInfo.environment[engine_name] ?? ""
      try XCTSkipIf(!Files.is_folder(engine), "\(engine_name) names no engine")

      // A battle may share files with the ones beside it.
      let folder = NSTemporaryDirectory() + "turquoise-content-" + UUID().uuidString
      try FileManager.default.copyItem(atPath: Files.join(engine, ContentPageDriver.SAMPLES), toPath: folder)
      self.folder = folder
      let page = try CodePage(try JsonText.load(Files.join(engine, ContentPageDriver.CODE_PAGE)), "page")
      project = try BattleProject.open(Files.join(folder, "\(sample)/battle.json"), page: page)
      self.page = Page(project)
      connect()
   }

   deinit
   {
      if let folder
      {
         try? FileManager.default.removeItem(atPath: folder)
      }
   }

   private func connect()
   {
      page.host = host
      page.inner_panels.forEach { $0.host = host }
      page.on_status = { [weak self] in self?.said.append($0) }
      page.on_show = { [weak self] page, entry in
         self?.shown.append("\(page) \(entry ?? "")")
         return true
      }
   }

   var view: Node { page.view() }

   /// Every text shown: labels and the cells of tables.
   var texts: [String]
   {
      return view.all.flatMap { node -> [String] in
         switch node.kind
         {
            case .label(let text, _): return [text]
            case .table(let table): return table.rows.flatMap { $0.map(\.text) }
            default: return []
         }
      }
   }

   func shows(_ part: String) -> Bool { texts.contains { $0.contains(part) } }

   /// The text of a field.
   func value(_ name: String) -> String?
   {
      return view.all.filter { $0.key == name || $0.label == name }.compactMap { node in
         switch node.kind
         {
            case .text_field(let field): return field.value
            case .number_field(let field): return String(field.value)
            case .choice(let choice): return choice.selected.map { choice.options[$0] }
            case .check(let check): return check.value ? "on" : "off"
            default: return nil
         }
      }.first
   }

   func is_enabled(_ name: String) -> Bool
   {
      return view.all.first { $0.key == name || $0.label == name }?.is_enabled == true
   }

   /// An entry of one of the battle data's lists.
   func entry(_ list: String, _ name: String) throws -> JsonObject { try BattleEntries.entry(project, list, name) }

   /// Uses a control and checks that it made one step with this label, which one Undo takes back and Redo does again.
   func expect(_ label: String, file: StaticString = #filePath, line: UInt = #line, _ use: () throws -> Void) throws
   {
      let told = host.asked.count
      let before = state
      try use()
      let after = state
      XCTAssertEqual(page.document.undo_label, label, "\(host.asked.suffix(from: told))", file: file, line: line)
      XCTAssertTrue(before != after, "\(label) changed nothing: \(host.asked.suffix(from: told))", file: file,
                    line: line)

      page.document.undo()
      XCTAssertTrue(state == before, "\(label) is not taken back by one undo", file: file, line: line)
      page.document.redo()
      XCTAssertTrue(state == after, "\(label) is not done again by redo", file: file, line: line)
   }

   /// Uses a control and checks that the data stays as it is.
   func expect_nothing(file: StaticString = #filePath, line: UInt = #line, _ use: () throws -> Void) throws
   {
      let before = state
      try use()
      XCTAssertTrue(state == before, "changed by \(page.document.undo_label ?? "nothing")", file: file, line: line)
   }

   /// The data as its files would hold it.
   var state: [String]
   {
      return [project.battle, project.structure, project.ruleset].map { JsonText.format(.object($0.data)) } +
             project.effect_paths.map { path in
                (try? project.effect_source(path)).map { EffectSource.text(of: $0) } ?? ""
             }
   }
}
