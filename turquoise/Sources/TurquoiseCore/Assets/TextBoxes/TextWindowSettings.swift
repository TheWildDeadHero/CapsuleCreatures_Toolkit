/// How a text window types: the settings of the engine's window that its text depends on.
struct TextWindowSettings
{
   /// How text appears.
   enum Typing: Int
   {
      /// A glyph every few display frames.
      case interval

      /// A wait after every code that is read.
      case counter
   }

   /// What the player's buttons do to the typing.
   enum Speedup: Int
   {
      /// The rest of the text appears at once.
      case rest

      /// A press ends the wait, and holding on keeps it away.
      case per_frame

      case none
   }

   /// Its size in map cells.
   var width = 0
   var height = 0

   /// Where the first line starts, in pixels.
   var left = 0
   var top = 0
   var lines = 1

   /// The palette entries of letters, their shadows and the background.
   var ink = 1
   var shadow = 2
   var background = 0

   var typing = Typing.interval
   var speedup = Speedup.rest

   /// Display frames from a glyph to the next (0: all at once), and pixels a scroll moves in one (0: at once).
   var frames_per_char = 1
   var scroll_speed = 1

   /// With the counter: display frames after each code, and before the first.
   var char_delay = 0
   var lead_frames = 0

   /// The glyph that blinks while the window waits, or nil.
   var arrow: Int?

   /// The picture that moves while the window waits, instead of the glyph.
   var arrow_image: CompiledArrow?
}

/// Numbers of the engine's text windows.
struct TextWindowRules
{
   /// Pixels across and down a tile.
   static let TILE = 8

   /// Bytes of a tile's pixels.
   static let TILE_BYTES = 32

   private static let HEADER = "capsule/text/window.h"
   private static let SOURCE = "src/text/window.cpp"

   /// Most tiles one window covers.
   var max_tiles = 256

   /// Display frames the waiting arrow is shown, and hidden again.
   var blink_frames = 16

   /// Most codes read in one display frame.
   var max_reads = 4096

   /// The numbers of releases that have none of their own.
   init() {}

   /// The engine's own numbers.
   init(_ engine: String)
   {
      max_tiles = EngineHeaders.constant(engine, TextWindowRules.HEADER, "kMaxTiles", missing: max_tiles)

      if let content = try? Files.read(Files.join(engine, TextWindowRules.SOURCE))
      {
         let source = String(decoding: content, as: UTF8.self)
         blink_frames = EngineHeaders.constant(in: source, "kArrowBlinkFrames") ?? blink_frames
         max_reads = EngineHeaders.constant(in: source, "kMaxCodesPerFrame") ?? max_reads
      }
   }
}
