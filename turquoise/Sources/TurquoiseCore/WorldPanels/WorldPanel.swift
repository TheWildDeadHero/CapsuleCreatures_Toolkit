/// A tab of the World page that changes the world's files.
public class WorldPanel: Panel
{
   /// Called after a change of the world, for what lies outside the panel.
   var on_edit: () -> Void = {}

   let world: World

   /// The document of the panel's last change.
   private(set) var last_changed: Document?

   init(_ world: World)
   {
      self.world = world
      super.init()
   }

   /// The document Undo and Redo work on: the one changed last from this tab, else the world itself.
   var undo_target: Document?
   {
      guard let last_changed, last_changed.undo_label != nil || last_changed.redo_label != nil else
      {
         return world.file
      }

      return last_changed
   }

   public var undo_label: String? { undo_target?.undo_label }
   public var redo_label: String? { undo_target?.redo_label }

   public func undo()
   {
      undo_target?.undo()
      refresh()
   }

   public func redo()
   {
      undo_target?.redo()
      refresh()
   }

   /// Called when the tab comes to the front, with the map the Map tab shows.
   func appear(map: String?) {}

   /// Stops what runs by itself while the panel is shown.
   func leave() {}

   /// Runs changes that make their own undo steps; a refusal is told.
   /// - Parameter document: the document whose Undo takes them back, the world's manifest unless given.
   @discardableResult
   func edit(_ label: String, in document: Document? = nil, _ work: () throws -> Void) -> Bool
   {
      last_changed = document ?? world.file
      let is_done = attempt(label, work)
      on_edit()
      return is_done
   }

   /// Runs a change of a document, the world's manifest unless given, as one undo step; a refusal is told.
   @discardableResult
   func change(_ label: String, in document: Document? = nil, _ work: (JsonObject) throws -> Void) -> Bool
   {
      let changed = document ?? world.file
      let revision = changed.revision
      let is_done = edit(label, in: changed) { try changed.edit(label) { try work(changed.data) } }

      if is_done, changed.revision == revision
      {
         say("\(label): nothing to change")
      }

      return is_done
   }
}
