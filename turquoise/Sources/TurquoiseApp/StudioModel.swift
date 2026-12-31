import AppKit
import TurquoiseCore

/// The open game or world and what the window shows of it. The views read the session through this model and are told
/// here when to read it again.
@MainActor
final class StudioModel: ObservableObject
{
   /// The map editor's state, or nil while nothing is open.
   @Published private(set) var session: MapSession?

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

   /// The opened file.
   private(set) var file: String?

   /// Called after every change, for what lies outside the views: the window's title and its unsaved mark.
   var on_change: () -> Void = {}

   /// Whether there are unsaved changes.
   var dirty: Bool { session?.world.dirty == true }

   /// Opens a game (reference/project.json) or a world (world.json).
   /// - Returns: whether it opened; the status line says why not.
   @discardableResult
   func open(_ path: String) -> Bool
   {
      do
      {
         let opened = MapSession(world: try World.open(GameFile.world_path(path)))
         opened.on_change = { [weak self] in self?.changed() }
         opened.on_pick = { [weak self] in self?.objectWillChange.send() }
         opened.on_status = { [weak self] in self?.status = $0 }
         opened.fade_front(session?.front_faded ?? false)
         file = path
         session = opened
         status = ""
         changed()
         return true
      }
      catch
      {
         status = "Cannot open \(path): \(words(for: error))"
         return false
      }
   }

   /// Saves every change.
   /// - Returns: whether everything was written.
   @discardableResult
   func save() -> Bool
   {
      do
      {
         try session?.world.save_all()
         status = "Saved"
         changed()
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
