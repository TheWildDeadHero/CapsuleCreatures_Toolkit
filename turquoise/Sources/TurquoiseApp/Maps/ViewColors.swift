import AppKit
import TurquoiseCore

/// The colors the map views draw with, the Python editor's.
enum ViewColors
{
   static let BACKGROUND = rgba(30, 30, 36)
   static let BORDER_SHADE = rgba(0, 0, 0, 120)
   static let STROKE_SHADE = rgba(255, 255, 255, 70)
   static let GRID = rgba(0, 0, 0, 60)
   static let CHUNK_LINE = rgba(255, 220, 0, 140)
   static let PICK_AREA = rgba(80, 200, 255)
   static let HOVER = rgba(255, 255, 255)
   static let TEXT = rgba(255, 255, 255)
   static let TEXT_SHADE = rgba(0, 0, 0, 200)
   static let BLOCKED = rgba(255, 40, 40, 110)
   static let ENCOUNTER = rgba(40, 220, 80, 110)
   static let PICKED = rgba(255, 255, 255, 60)

   /// Tints of behaviors by the map's behavior index; they repeat past the list.
   static let BEHAVIORS =
   [
      rgba(230, 230, 50, 110), rgba(50, 230, 110, 110), rgba(50, 170, 230, 110), rgba(230, 110, 50, 110),
      rgba(80, 50, 230, 110), rgba(110, 230, 50, 110), rgba(50, 230, 200, 110), rgba(50, 80, 230, 110),
   ]

   /// A manifest color ("#rrggbb"); black when it is missing or broken.
   static func backdrop(of map: JsonObject) -> NSColor
   {
      return Color8(manifest: map["backdrop"]).map { rgba($0.r, $0.g, $0.b) } ?? .black
   }

   static func tint(_ color: Color8, opacity: Double) -> NSColor
   {
      return rgba(color.r, color.g, color.b).withAlphaComponent(CGFloat(opacity))
   }

   private static func rgba(_ r: UInt8, _ g: UInt8, _ b: UInt8, _ a: UInt8 = .max) -> NSColor
   {
      let part = { (channel: UInt8) in CGFloat(channel) / CGFloat(UInt8.max) }
      return NSColor(srgbRed: part(r), green: part(g), blue: part(b), alpha: part(a))
   }
}
