import Foundation
@testable import TurquoiseCore

/// A small game with an engine folder beside it, written to a temporary folder.
final class TestGame
{
   private static let PROJECT = """
      {"schema": "capsule.project/1", "name": "Test Game",
       "rom": {"title": "TEST", "code": "CTST", "maker": "00"}, "sources": [],
       "text": {"language": "en", "code_pages": {"en": "data/text/en.json"}}}
      """

   private static let FIELD = """
      {"schema": "capsule.field/1",
       "frame": ["fade", {"first": [{"when": "transitioning", "do": ["end"]}, {"else": ["walk"]}]}, "camera"]}
      """

   private static let PAGE = """
      {"schema": "capsule.codepage/1", "id": "en", "name": "English",
       "ranges": [{"first": "0x20", "chars": "CHARACTERS"}], "map": {}, "aliases": {}}
      """

   /// The characters the engine wants at their own codes, " " to "~".
   private static let CHARACTERS = (0x20...0x7E).map { String(UnicodeScalar($0)) }.joined()

   // macOS reaches its temporary folder through a link, and the program shows files by their real places.
   let folder = Files.real_path(NSTemporaryDirectory() + "turquoise-" + UUID().uuidString)

   init() throws
   {
      let characters = JsonText.format_flat(.string(TestGame.CHARACTERS)).dropFirst().dropLast()
      let page = TestGame.PAGE.replacingOccurrences(of: "CHARACTERS", with: characters)
      try write("engine/" + ScriptMachine.MANIFEST, "{\"ops\": [], \"enums\": [], \"constants\": []}")
      try write("engine/assets/text/ascii.codepage.json", page)
      try write("engine/src/overworld/field_default.json", TestGame.FIELD)
      try write("game/data/text/en.json", page)
      try write("game/reference/project.json", TestGame.PROJECT)
   }

   deinit { try? FileManager.default.removeItem(atPath: folder) }

   var project: String { path("game/reference/project.json") }

   func path(_ file: String) -> String { Files.join(folder, file) }

   func write(_ file: String, _ text: String) throws { try Files.write(path(file), Array(text.utf8)) }

   func json(_ file: String) throws -> JsonObject { try JsonText.load(path(file)) }
}
