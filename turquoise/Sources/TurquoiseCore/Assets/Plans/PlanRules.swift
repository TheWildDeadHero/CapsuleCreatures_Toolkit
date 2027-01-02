import Foundation

/// The words and limits a screen plan takes from the engine's headers, so plans follow the engine's own names.
struct PlanRules
{
   /// A word of a plan, and the name it stands for in C++.
   typealias Word = (word: String, name: String)

   private static let SCREEN = "capsule/screen/screen.h"
   private static let SPRITES = "capsule/screen/sprites.h"
   private static let FADE = "capsule/screen/fade.h"
   private static let VIDEO = "capsule/hal/video.h"
   private static let PALETTE = "capsule/gfx/palette.h"
   private static let WINDOW = "capsule/text/window.h"

   /// How names of shapes, of affine modes and of the last entry of an enum begin.
   private static let SHAPE = "OBJ_"
   private static let AFFINE = "kAffine"
   private static let COUNT = "NUM_"

   private static let PRESETS = [("none", "kNoTransition"), ("to_black", "kFadeToBlack"),
                                 ("from_black", "kFadeFromBlack")]
   private static let WORD_BYTES = 4

   let steps: [Word]
   let shapes: [Word]
   let modes: [Word]
   let affine: [Word]
   let roundings: [Word]

   /// The transitions the engine has names for.
   let presets: [Word]
   let default_steps: [String]
   let default_style: FadeStyle

   let most_sprites: Int
   let most_steps: Int
   let most_window_tiles: Int
   let window_tile_bytes: Int

   private let screen_header: String

   init(_ engine: String) throws
   {
      func header(_ name: String) throws -> String
      {
         return String(decoding: try Files.read(Files.join(engine, "include/" + name)), as: UTF8.self)
      }

      let (screen, video, sprites) = (try header(PlanRules.SCREEN), try header(PlanRules.VIDEO),
                                      try header(PlanRules.SPRITES))
      screen_header = screen
      steps = try PlanRules.words(of: "Step", in: screen)
      shapes = try PlanRules.words(of: "ObjShape", in: video, without: PlanRules.SHAPE)
      modes = try PlanRules.words(of: "ObjMode", in: video)
      roundings = try PlanRules.words(of: "Rounding", in: header(PlanRules.PALETTE))
      affine = PlanRules.matches("constexpr\\s+uint8_t\\s+(\(PlanRules.AFFINE)\\w+)\\s*=", in: sprites).map {
         (PlanRules.snake(String($0.dropFirst(PlanRules.AFFINE.count))), $0)
      }
      presets = PlanRules.PRESETS.filter { !PlanRules.matches("\\b(\($0.1))\\b", in: screen).isEmpty }

      guard let listed = PlanRules.matches("kDefaultSteps\\[\\]\\s*=\\s*\\{([^}]*)\\}", in: screen).first else
      {
         throw DocumentError("the engine has no screen::kDefaultSteps")
      }

      default_steps = PlanRules.parts(listed).map { PlanRules.snake(PlanRules.last_name($0)) }

      guard let style = PlanRules.matches("kHandheldFade\\s*=\\s*\\{([^}]*)\\}", in: try header(PlanRules.FADE)).first,
            let read = FadeStyle(PlanRules.parts(style)) else
      {
         throw DocumentError("the engine has no screen::fade::kHandheldFade")
      }

      default_style = read
      most_sprites = EngineHeaders.constant(in: sprites, "kMaxSprites") ?? 64
      most_steps = EngineHeaders.constant(in: screen, "kMaxSteps") ?? 8
      most_window_tiles = EngineHeaders.constant(engine, PlanRules.WINDOW, "kMaxTiles", missing: 256)
      let words = EngineHeaders.constant(engine, PlanRules.WINDOW, "kWordsPerTile", missing: Tile.WORDS_4BPP)
      window_tile_bytes = words * PlanRules.WORD_BYTES
   }

   /// A sprite's width and height, pixels.
   func size(_ shape: String, _ size: Int) -> (w: Int, h: Int)
   {
      let row = ["square", "wide", "tall"].firstIndex(of: shape) ?? 0
      let count = SpriteCompiler.SIZES_PER_SHAPE
      return SpriteCompiler.SIZES[row * count + max(0, min(size, count - 1))]
   }

   /// Whether the engine can leave a screen in a way.
   func has_exit(_ call: String) -> Bool
   {
      return !PlanRules.matches("\\b(void\\s+\(NSRegularExpression.escapedPattern(for: call)))\\s*\\(",
                                in: screen_header).isEmpty
   }

   static func name(_ word: String, in words: [Word]) -> String { words.first { $0.word == word }?.name ?? word }

   // -- reading the headers ------------------------------------------------------------------------------------------

   private static func parts(_ list: String) -> [String]
   {
      return list.split(separator: ",").map { String($0).trimmed }.filter { !$0.isEmpty }
   }

   /// A name without the namespaces before it.
   static func last_name(_ name: String) -> String { name.components(separatedBy: "::").last ?? name }

   /// A C++ name as a plan's word: "BuildOam" is "build_oam".
   static func snake(_ name: String) -> String
   {
      return name.replacingOccurrences(of: "(?<=[a-z0-9])(?=[A-Z])", with: "_",
                                       options: .regularExpression).lowercased()
   }

   /// What the first group of an expression finds.
   private static func matches(_ pattern: String, in text: String) -> [String]
   {
      guard let expression = try? NSRegularExpression(pattern: pattern, options: .dotMatchesLineSeparators) else
      {
         return []
      }

      return expression.matches(in: text, range: NSRange(text.startIndex..., in: text)).compactMap {
         Range($0.range(at: 1), in: text).map { String(text[$0]) }
      }
   }

   /// The entries of an enum, without the one that counts them.
   private static func words(of name: String, in header: String, without start: String = "") throws -> [Word]
   {
      guard let body = matches("enum\\s+(?:class\\s+)?\(name)\\b[^{;]*\\{(.*?)\\};", in: header).first else
      {
         throw DocumentError("the engine has no enum \(name) (an older engine?)")
      }

      let bare = body.replacingOccurrences(of: "//[^\\n]*", with: "", options: .regularExpression)
      return bare.components(separatedBy: ",").map { $0.components(separatedBy: "=")[0].trimmed }
         .filter { !$0.isEmpty && !$0.hasPrefix(COUNT) }
         .map { (snake(String($0.dropFirst(start.count))), $0) }
   }
}
