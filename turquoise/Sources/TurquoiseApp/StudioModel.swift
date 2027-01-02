import AppKit
import TurquoiseCore

/// The open game and what the window shows of it. The views read the pages through this model and are told here when to
/// read them again.
@MainActor
final class StudioModel: ObservableObject
{
   /// The engine's files inside the application, for games without an engine of their own.
   private static let SHIPPED_ENGINE = "engine"

   /// The toolkit's files inside it: the templates of new games, and the Python code plugins run in.
   private static let SHIPPED_TOOLKIT = "toolkit"

   let studio: Studio

   /// What the code editors of each page have done already, by the page's id.
   private var wishes: [String: DoneWishes] = [:]

   private let host = WindowHost()
   private let speaker = SpeakerHost()

   /// The status bar's line.
   @Published var status = ""

   /// The cell under the mouse, described.
   @Published var cell_info = ""

   /// The metatile under the mouse in the palette, or nil.
   @Published var hovered_metatile: String?

   /// Whether lines are drawn between the cells.
   @Published var grid_shown = true

   /// The map's zoom, in percent.
   @Published var zoom = ZoomLevels.DEFAULT

   /// Called after every change, for what lies outside the views: the window's title, its unsaved mark and the menus.
   var on_change: () -> Void = {}

   init()
   {
      studio = Studio(shipped_engine: StudioModel.shipped(StudioModel.SHIPPED_ENGINE),
                      shipped_toolkit: StudioModel.shipped(StudioModel.SHIPPED_TOOLKIT), settings: .of_user())
      studio.host = host
      studio.audio.sounds = speaker
      studio.on_change = { [weak self] in self?.changed() }
      studio.on_status = { [weak self] in self?.status = $0 }
   }

   /// A folder inside the application, or nil when it was built without it.
   private static func shipped(_ name: String) -> String?
   {
      let path = Bundle.main.resourceURL?.appendingPathComponent(name).path
      return path.flatMap { FileManager.default.fileExists(atPath: $0) ? $0 : nil }
   }

   /// The map editor's state, or nil while no world is open.
   var session: MapSession? { studio.world.session }

   /// The opened file.
   var file: String? { studio.file }

   /// Whether there are unsaved changes.
   var dirty: Bool { studio.dirty }

   func wishes(of page: StudioPage) -> DoneWishes
   {
      let found = wishes[page.id] ?? DoneWishes()
      wishes[page.id] = found
      return found
   }

   /// Saves every change.
   /// - Returns: whether everything was written.
   @discardableResult
   func save() -> Bool
   {
      do
      {
         try studio.save_all()
         status = "Saved"
         return true
      }
      catch
      {
         status = "Not saved: \(words(for: error))"
         changed()
         return false
      }
   }

   private func changed()
   {
      studio.note_place()
      objectWillChange.send()
      on_change()
   }
}

/// The map view's zoom steps, in percent: 100 is one point per map pixel.
enum ZoomLevels
{
   static let ALL = [50, 100, 150, 200, 300, 400, 600]

   /// Zoom a map opens at.
   static let DEFAULT = 200

   /// The level a number of steps away from another, inside the list.
   static func stepped(_ zoom: Int, by step: Int) -> Int
   {
      let index = (ALL.firstIndex(of: zoom) ?? 0) + step
      return ALL[min(max(index, 0), ALL.count - 1)]
   }
}
