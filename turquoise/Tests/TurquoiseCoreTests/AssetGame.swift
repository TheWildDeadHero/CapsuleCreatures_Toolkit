import XCTest
@testable import TurquoiseCore

/// A small game with an asset manifest, opened on the Assets page.
final class AssetGame
{
   let folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
   let page = AssetsPage()
   let host = SilentHost()

   /// Writes a manifest with assets and opens it. The engine it belongs to is written beside it: only the files the
   /// page can't do without.
   init(_ assets: [Json] = [], more: [(String, Json)] = [], prepare: (AssetGame) throws -> Void = { _ in }) throws
   {
      try write("engine/\(ScriptMachine.MANIFEST)", "{}")
      try write("engine/assets/text/ascii.codepage.json", AssetGame.PAGE)
      try write("engine/\(ScreenFont.DEFAULT_FILE)", AssetGame.letters)
      try prepare(self)
      let manifest = JsonObject([("schema", .string(AssetCompiler.SCHEMA)), ("id", "test"),
                                 ("assets", .array(JsonArray(assets)))] + more)
      try JsonText.save(path("assets.json"), .object(manifest))
      page.host = host
      try page.open(path("assets.json"))
   }

   /// The letters A to Z, digits and some signs, as the engine's own page has them.
   private static let PAGE = """
      {"schema": "capsule.codepage/1", "id": "ascii", "ranges": [{"first": "0x20", "chars": \
      " !\\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\\\]^_`abcdefghijklmnopqrstuvwxyz"}]}
      """

   /// A block for every character.
   private static var letters: String
   {
      return (0x21...0x7A).map { "0x\(String($0, radix: 16)) ##### ##### ##### ##### ##### ##### #####" }
         .joined(separator: "\n") + "\n0x20 ..... ..... ..... ..... ..... ..... .....\n"
   }

   /// A font whose letters are blocks of three pixels in cells of eight.
   static var font: String
   {
      let rows = (["00000000"] + Array(repeating: "11120000", count: 6) + ["00000000"]).map { "\"\($0)\"" }
      let glyphs = (0x20...0x7A).map { code -> String in
         let key = JsonText.format_flat(.string(String(UnicodeScalar(UInt8(code)))))
         return "\(key): {\"width\": 4, \"rows\": [\(rows.joined(separator: ", "))]}"
      }
      return "{\"schema\": \"capsule.font/2\", \"name\": \"ui\", \"cell\": [8, 8], \"line_height\": 10, " +
             "\"letter_spacing\": 0, \"glyphs\": {\(glyphs.joined(separator: ", "))}}"
   }

   /// The headers full-screen scenes take their words from, as short as they can be.
   func write_screen_headers() throws
   {
      let headers = [
         "screen/screen.h": """
            enum class Step : uint8_t { Tasks, BuildOam, Fade, NUM_STEPS };
            inline constexpr Step kDefaultSteps[] = {Step::Tasks, Step::Fade};
            kNoTransition kFadeToBlack kFadeFromBlack
            void close(); void close_now(); void replace(const Screen& s); void replace_now(const Screen& s);
            """,
         "screen/sprites.h": "constexpr uint8_t kAffineOff = 0;\nconstexpr uint8_t kAffineDouble = 3;",
         "screen/fade.h": "kHandheldFade = {2, 4, true, gfx::palette::Rounding::Floor};",
         "hal/video.h": "enum ObjShape { OBJ_SQUARE, OBJ_WIDE, OBJ_TALL };\nenum class ObjMode { Normal, Blend, " +
                        "Window };",
         "gfx/palette.h": "enum class Rounding { Floor, Truncate };",
      ]
      try headers.forEach { try write("engine/include/capsule/\($0)", $1) }
   }

   deinit { try? FileManager.default.removeItem(atPath: folder) }

   func path(_ name: String) -> String { folder + "/" + name }

   func write(_ name: String, _ text: String) throws { try Files.write(path(name), Array(text.utf8)) }

   var data: JsonObject { page.workspace!.project.data }

   /// An asset of the manifest.
   func asset(_ key: String) throws -> JsonObject { try XCTUnwrap(page.workspace?.project.find(key)) }

   /// The tab in front as it looks now.
   var view: Node { page.view() }

   func show(_ part: String) throws { try view.show_tab(part) }

   var labels: [String]
   {
      return view.all.compactMap { if case .label(let text, _) = $0.kind { return text } else { return nil } }
   }

   func has_label(_ part: String) -> Bool { labels.contains { $0.contains(part) } }
}
