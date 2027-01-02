/// A tab of the World page that edits one map at a time: the one the Map tab shows, or another.
class MapPanel: WorldPanel
{
   /// The map shown.
   private(set) var map_name: String?

   private var follows_map = true

   /// The map the Map tab shows.
   private var map_in_front: String?

   var map: Document? { map_name.flatMap { try? world.map($0) } }

   override func appear(map: String?)
   {
      map_in_front = map

      if follows_map, let map
      {
         map_name = map
      }
   }

   /// Finds another map when the one shown is gone. Call it first in `view`.
   func settle_map()
   {
      map_name = map_name.flatMap { world.map_names.contains($0) ? $0 : nil } ?? world.map_names.first
   }

   /// Shows a map; another one than the Map tab's ends following it.
   func show_map(_ name: String)
   {
      follows_map = name == map_in_front
      map_name = name
      refresh()
   }

   /// The choice of the map.
   var map_choice: [Node]
   {
      return [
         .choice("Map", world.map_names, map_name) { [weak self] in self?.show_map($0) },
         follow_check]
   }

   /// Whether the panel shows the Map tab's map.
   var follow_check: Node
   {
      return .check("Follow the Map tab", follows_map) { [weak self] in
         self?.follows_map = $0
         self?.appear(map: self?.map_in_front)
         self?.refresh()
      }
   }

   /// Changes the map shown.
   @discardableResult
   func change_map(_ label: String, _ work: (JsonObject) throws -> Void) -> Bool
   {
      return map.map { change(label, in: $0, work) } ?? false
   }

   /// The found problems of a map as labels.
   static func problem_list(_ found: [String], none: String) -> Node
   {
      return .column(found.isEmpty ? [.label(none, .muted)] : found.map {
         .label($0, $0.hasPrefix("error") ? .error : $0.hasPrefix("warning") ? .warning : .muted)
      })
   }
}
