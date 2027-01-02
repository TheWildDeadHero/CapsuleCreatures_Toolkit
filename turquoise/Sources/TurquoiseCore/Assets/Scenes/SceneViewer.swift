import Foundation

/// The engine's program that draws its animation sandbox. The pictures are the engine's own; they are kept once read.
final class SceneViewer
{
   static let NAME = "capsule_anim_view"

   /// Names the program for all of the engine's tools.
   private static let VARIABLE = "CAPSULE_ANIM_VIEW"

   private static let BUILD_FOLDER = "build"
   private static let BUILD_DEPTH = 3

   /// The most frames it draws in a run, and how many are read ahead for playing.
   private static let MOST_FRAMES = 256
   private static let READ_AHEAD = 60
   private static let SECONDS = 60.0

   static let WIDTH = 240
   static let HEIGHT = 160
   private static let PIXEL_BYTES = 2
   private static let FRAME_BYTES = WIDTH * HEIGHT * PIXEL_BYTES
   private static let OUTPUT = "frames.raw"

   let program: Program
   private var frames: [Int: PixelImage] = [:]

   init(_ path: String) throws
   {
      program = Program(path: Files.full_path(path))

      guard Program.is_file(program.path) else
      {
         throw DocumentError("\(program.name): no such program")
      }
   }

   // -- finding it ---------------------------------------------------------------------------------------------------

   /// Where the program may be: where the variable says, then the engine's build folders.
   static func candidates(_ engine: String,
                          variable: String? = ProcessInfo.processInfo.environment[VARIABLE]) -> [String]
   {
      let named = variable.flatMap { $0.isEmpty ? nil : NSString(string: $0).expandingTildeInPath }
      let builds = Files.folders(in: engine).filter { Files.name(of: $0).hasPrefix(BUILD_FOLDER) }

      return [named].compactMap { $0 } + builds.flatMap { build -> [String] in
         var level = [build]
         var found: [String] = []

         for _ in 0..<BUILD_DEPTH
         {
            found += level.flatMap(programs)
            level = level.flatMap(Files.folders)
         }

         return found
      }
   }

   /// Files in a folder with the program's name, whatever their ending.
   private static func programs(in folder: String) -> [String]
   {
      return ((try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []).sorted()
         .filter { NSString(string: $0).deletingPathExtension == NAME }.map { Files.join(folder, $0) }
   }

   /// The first program there is, or nil.
   static func find(_ engine: String) -> String? { candidates(engine).first(where: Program.can_run) }

   // -- running it ---------------------------------------------------------------------------------------------------

   /// The picture after a frame. A missing one is read with those that follow it.
   func frame(_ number: Int) throws -> PixelImage
   {
      if frames[number] == nil
      {
         try read(number..<number + SceneViewer.READ_AHEAD)
      }

      return frames[number] ?? PixelImage(w: SceneViewer.WIDTH, h: SceneViewer.HEIGHT)
   }

   /// Reads the frames that are not kept yet.
   func read(_ numbers: some Sequence<Int>) throws
   {
      let wanted = Set(numbers).filter { $0 >= 1 && frames[$0] == nil }.sorted()

      for start in stride(from: 0, to: wanted.count, by: SceneViewer.MOST_FRAMES)
      {
         let chunk = Array(wanted[start...].prefix(SceneViewer.MOST_FRAMES))
         let run = try program.run(within: SceneViewer.SECONDS)
         {
            ["--frames", chunk.map(String.init).joined(separator: ","), "--out", Files.join($0, SceneViewer.OUTPUT)]
         }
         read: { try? Files.read(Files.join($0, SceneViewer.OUTPUT)) }

         guard run.status == 0, let content = run.found else
         {
            throw DocumentError("\(program.name) failed (\(run.status)): \(run.output)")
         }

         guard content.count == SceneViewer.FRAME_BYTES * chunk.count else
         {
            throw DocumentError("the viewer wrote \(content.count) bytes for \(chunk.count) frames " +
                                "(\(SceneViewer.FRAME_BYTES) each)")
         }

         for (i, number) in chunk.enumerated()
         {
            frames[number] = SceneViewer.picture(content[(i * SceneViewer.FRAME_BYTES)...])
         }
      }
   }

   /// Has the program check itself: two rounds of every scene.
   func check() throws -> (is_right: Bool, report: String)
   {
      let run = try program.run(within: SceneViewer.SECONDS, { _ in ["--check"] }, read: { _ in })
      return (run.status == 0, run.output)
   }

   /// A picture from the display's colors, low byte first.
   private static func picture(_ content: ArraySlice<UInt8>) -> PixelImage
   {
      var image = PixelImage(w: WIDTH, h: HEIGHT)

      for i in 0..<WIDTH * HEIGHT
      {
         let at = content.startIndex + i * PIXEL_BYTES
         let color = AssetValues.color(Int(content[at]) | Int(content[at + 1]) << UInt8.bitWidth)
         image.put(i % WIDTH, i / WIDTH, color.expanded)
      }

      return image
   }
}
