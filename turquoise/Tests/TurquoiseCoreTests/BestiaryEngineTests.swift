import XCTest
@testable import TurquoiseCore

/// The Bestiary page with a real engine checkout: its plugins, and the engine's own scripts that name a bestiary.
final class BestiaryEngineTests: XCTestCase
{
   private static let ENGINE = "TURQUOISE_TEST_ENGINE"

   /// The sample of the Bestiary page's plugin points, from the toolkit's folder.
   private static let SAMPLE = "examples/plugins/bestiary_sample"

   /// Folders from this file up to the toolkit's.
   private static let DEPTH = 4

   override func tearDown() { unsetenv("CAPSULE_ENGINE") }

   private func use_engine() throws -> String
   {
      let engine = ProcessInfo.processInfo.environment[BestiaryEngineTests.ENGINE] ?? ""
      try XCTSkipIf(!Files.is_folder(engine), "\(BestiaryEngineTests.ENGINE) names no engine")
      setenv("CAPSULE_ENGINE", engine, 1)
      return engine
   }

   private var toolkit: String
   {
      return (0..<BestiaryEngineTests.DEPTH).reduce(#filePath) { path, _ in Files.folder(of: path) }
   }

   func test_importers_and_checks_of_plugins() throws
   {
      _ = try use_engine()
      let sample = Files.join(toolkit, BestiaryEngineTests.SAMPLE)
      let game = try TestBestiary { game in
         try FileManager.default.createDirectory(atPath: game.path("plugins"), withIntermediateDirectories: true)
         try FileManager.default.copyItem(atPath: sample, toPath: game.path("plugins/bestiary_sample"))
         let project = try game.json(TestBestiary.File.PROJECT)
         project["plugins"] = ["plugins/bestiary_sample"]
         try JsonText.save(game.path(TestBestiary.File.PROJECT), .object(project))
         game.studio.plugins.threads = .at_once
      }
      let note = "info: entry echo has no species (it is in no habitat) [example.bestiary_sample]"
      XCTAssertTrue(game.labels.contains(note), "\(game.labels)")
      try game.bestiary.set_species("echo", "Wisp")
      XCTAssertFalse(game.labels.contains(note))

      func import_values(_ text: String) throws
      {
         try game.write("values.csv", text)
         game.host.answer(.text(game.path("values.csv")))

         for case .menu_button("Import", let entries) in game.view.all.map(\.kind)
         {
            try XCTUnwrap(entries.first { $0.label == "Entry values from CSV..." }?.click)()
         }
      }

      try import_values("key,species,height,category\nwisp,,9,Light\nspark,Ember,3,\n")
      XCTAssertEqual(game.status, "values.csv: 1 entries added, 3 values set", game.host.asked.last ?? "")
      XCTAssertEqual(game.bestiary.values("wisp")["height"], 9)
      XCTAssertEqual(game.bestiary.entry_keys.last, "spark")
      XCTAssertEqual(game.page.undo_label, "Entry values from CSV...")
      try import_values("key,height\nwisp,many\n")
      XCTAssertEqual(game.bestiary.values("wisp")["height"], 9)
      XCTAssertTrue(game.host.asked.last?.contains("many") == true, game.host.asked.last ?? "")
   }

   func test_the_engines_scripts_that_name_a_bestiary() throws
   {
      let engine = try use_engine()
      let page = ScriptsPage()
      page.host = SilentHost()
      try page.open(Files.join(engine, "tests/data/scripts/scripts.json"))
      let check = try XCTUnwrap(page.check)
      XCTAssertTrue(check.compiles, check.summary)
   }
}
