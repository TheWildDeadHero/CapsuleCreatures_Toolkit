import Foundation

/// A scene of the engine's animation sandbox.
struct EngineScene: Equatable
{
   let index: Int
   let name: String

   /// Its frames, counted from 1 as the viewer does.
   let frames: Range<Int>
}

/// The scenes the engine's animation sandbox plays in turn, as its header tells them.
enum SceneList
{
   private static let HEADER = "apps/sandbox_anim/src/scenes.h"

   /// The header's comment names them: "0 affine (...), 1 scanline (...".
   private static let NAME = "\\b[0-9]+ [a-z]+ \\("

   /// What the header is taken to say when it can't be read.
   private static let SCENES = 4
   private static let FRAMES = 180

   static func read(_ engine: String) -> [EngineScene]
   {
      let content = try? Files.read(Files.join(engine, HEADER))
      let text = content.map { String(decoding: $0, as: UTF8.self) } ?? ""
      let count = EngineHeaders.constant(in: text, "kScenes") ?? SCENES
      let length = EngineHeaders.constant(in: text, "kSceneFrames") ?? FRAMES
      var names: [Int: String] = [:]
      var rest = text[...]

      while let found = rest.range(of: NAME, options: .regularExpression)
      {
         let words = rest[found].split(separator: " ")
         Int(words[0]).map { names[$0] = String(words[1]) }
         rest = rest[found.upperBound...]
      }

      return (0..<count).map { i in
         EngineScene(index: i, name: names[i] ?? "scene \(i)", frames: i * length + 1 ..< (i + 1) * length + 1)
      }
   }
}
