import XCTest
@testable import TurquoiseCore

/// Uses the Scripts page as a user does, on a small game written to a temporary folder.
final class ScriptsPageTests: XCTestCase
{
   private static let MANIFEST = """
      {
        "schema": "capsule.scripts/1",
        "sources": [
          "main.cscript"
        ],
        "placeholders": {
          "player": {
            "name": 7
          }
        },
        "terms": {
          "rival": "Rowan"
        }
      }

      """

   private static let SOURCE = """
      flag met;
      script greet {
         if !flag(met) { msgbox "Hi {player}, {@rival}!"; set flag(met); }
         close_msg;
      }

      """

   private var folder = ""
   private var page = ScriptsPage()
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
      let machine: Json = ["ops": .array(JsonArray(ScriptMachineSample.OPERATIONS.enumerated().map {
                              ["id": .int($0), "name": .string($1)]
                           })),
                           "enums": .array(JsonArray(ScriptMachineSample.KINDS.map { name, words in
                              ["name": .string(name),
                               "values": .array(JsonArray(words.map { ["word": .string($0)] }))]
                           })),
                           "constants": [["items": .array(JsonArray(ScriptMachineSample.CONSTANTS.map {
                              ["name": .string($0), "value": .string($1)]
                           }))]]]
      let ranges: Json = [["first": "0x20", "chars": .string(String(String.UnicodeScalarView((0x20...0x7E).map { UnicodeScalar($0)! })))]]
      let code_page: Json = ["schema": "capsule.codepage/1", "id": "ascii", "ranges": ranges]
      try JsonText.save(folder + "/engine/" + ScriptMachine.MANIFEST, machine)
      try JsonText.save(folder + "/engine/assets/text/ascii.codepage.json", code_page)
      try Files.write(folder + "/game/data/scripts.json", Array(ScriptsPageTests.MANIFEST.utf8))
      try Files.write(folder + "/game/data/main.cscript", Array(ScriptsPageTests.SOURCE.utf8))

      page = ScriptsPage()
      page.host = host
      try page.open(folder + "/game/data/scripts.json")
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private func text(_ name: String = "main.cscript") throws -> String
   {
      return try String(contentsOfFile: folder + "/game/data/" + name, encoding: .utf8)
   }

   private var source: String { page.project?.texts["main.cscript"] ?? "" }

   private func type(_ text: String) throws
   {
      try page.view().code(ScriptsPage.Key.SOURCE + "main.cscript").commit(text)
   }

   func test_a_game_opens_and_compiles() throws
   {
      XCTAssertEqual(page.check?.diagnostics.map(\.message), [])
      XCTAssertEqual(page.check?.outline.names(.script), ["greet"])
      XCTAssertFalse(page.dirty)
   }

   func test_typing_is_checked_after_a_pause_and_is_one_step() throws
   {
      try type(source + "script a { cal")
      try type(source.replacingOccurrences(of: "script a { cal", with: "script a { call b; }"))
      XCTAssertEqual(try page.view().table(ScriptsPage.Key.PROBLEMS).rows.count, 0)
      host.run_waiting()
      XCTAssertEqual(try page.view().table(ScriptsPage.Key.PROBLEMS).rows.map { $0[2].text }, ["unknown script 'b'"])
      page.undo()
      XCTAssertEqual(source, ScriptsPageTests.SOURCE)
      XCTAssertFalse(page.dirty)
   }

   func test_a_problem_shows_its_place() throws
   {
      try type("script a {\n   call b;\n}\n")
      host.run_waiting()
      try page.view().table(ScriptsPage.Key.PROBLEMS).activate(0)
      let code = try page.view().code(ScriptsPage.Key.SOURCE + "main.cscript")
      XCTAssertEqual(code.target?.line, 2)
      XCTAssertEqual(code.marks.first?.message, "unknown script 'b'")
   }

   func test_a_flag_is_declared_and_renamed_everywhere() throws
   {
      host.answer(.form { form in
         try form.view().enter("Name", "seen")
         try form.view().pick("Lifetime", "daily")
      })
      try page.view().press("Declare flag or variable...")
      XCTAssertTrue(source.hasSuffix("flag seen : daily;\n"))

      host.answer(.text("met"))
      host.answer(.text("known"))
      try page.view().press("Rename...")
      XCTAssertTrue(source.contains("flag known;"))
      XCTAssertTrue(source.contains("if !flag(known)"))
      XCTAssertTrue(source.contains("set flag(known);"))
   }

   func test_a_name_in_use_is_refused() throws
   {
      host.answer(.form { try $0.view().enter("Name", "greet") })
      try page.view().press("Declare flag or variable...")
      XCTAssertEqual(host.asked.last, "Declare: 'greet' is declared already")
      XCTAssertFalse(page.dirty)
   }

   func test_settings_leave_out_what_the_engine_does_anyway() throws
   {
      try page.view().tick("Warn about unused flags and variables", false)
      try page.view().pick("random(n)", "modulo")
      XCTAssertEqual(page.project?.manifest["warn_unused"], false)
      XCTAssertEqual(page.project?.manifest["vm"], ["random": "modulo"])
      try page.view().tick("Warn about unused flags and variables", true)
      try page.view().pick("random(n)", "scaled")
      XCTAssertFalse(page.dirty)
   }

   func test_a_placeholder_is_renamed_in_the_texts() throws
   {
      try show_placeholders()
      try page.view().table(PlaceholdersPanel.Key.PLACEHOLDERS).commit(0, 0, "hero")
      XCTAssertTrue(source.contains("Hi {hero}, {@rival}!"))
      XCTAssertEqual(page.project?.manifest.child("placeholders")?.keys, ["hero"])
      try page.save()
      XCTAssertTrue(try text("scripts.json").contains("\"hero\": {\n      \"name\": 7\n    }"))
      XCTAssertTrue(try text().contains("{hero}"))
   }

   func test_what_a_text_uses_is_not_removed() throws
   {
      try show_placeholders()
      try page.view().table(PlaceholdersPanel.Key.PLACEHOLDERS).select(0)
      try page.view().press("Remove")
      XCTAssertEqual(host.asked.last, "Remove placeholder: {player} is still used: main.cscript line 3")
      try page.view().table(PlaceholdersPanel.Key.TERMS).select(0)
      try page.view().press("Remove term")
      XCTAssertEqual(host.asked.last, "Remove term: term 'rival' is still used: main.cscript line 3")
   }

   func test_completion_knows_the_place_and_the_names() throws
   {
      let code = try page.view().code(ScriptsPage.Key.SOURCE + "main.cscript")
      XCTAssertEqual(code.complete("script x { goto gr"), ["greet"])
      XCTAssertEqual(code.complete("script x { if flag("), ["met"])
      XCTAssertEqual(code.complete("flag seen : d"), ["daily"])
      XCTAssertEqual(code.complete("movement m { face o"), ["original"])
      XCTAssertNotNil(code.help("movement m { ", "in_place"))
   }

   func test_colors_follow_the_language() throws
   {
      let code = try page.view().code(ScriptsPage.Key.SOURCE + "main.cscript")
      XCTAssertEqual(code.color("flag a:daily; // b"), [CodeField.Span(0, 4, .keyword), CodeField.Span(7, 5, .type),
                                                        CodeField.Span(14, 4, .comment)])
      XCTAssertEqual(code.color("msg text:Hi 3 \"é\"").map(\.kind), [.keyword, .reference, .number, .text])
   }

   func test_the_manifest_is_written_as_the_other_editors_write_it() throws
   {
      try page.view().enter("Game", "é")
      try page.save()
      XCTAssertEqual(try text("scripts.json"),
                     ScriptsPageTests.MANIFEST.replacingOccurrences(of: "\"Rowan\"\n  }",
                                                                    with: "\"Rowan\"\n  },\n  \"game\": \"\\u00e9\""))
   }

   private func show_placeholders() throws
   {
      for case .tabs(let tabs) in page.view().all.map(\.kind) where tabs.tabs.contains(where: { $0.id == "placeholders" })
      {
         tabs.select("placeholders")
      }
   }
}
