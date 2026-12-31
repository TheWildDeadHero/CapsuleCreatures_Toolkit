/// One entry of a document's undo or redo history.
final class EditStep
{
   /// What the step is called.
   let label: String

   /// The manifest to go back (or forward) to.
   var data: JsonObject

   /// The group the step is part of, or nil.
   let group: EditGroup?

   init(label: String, data: JsonObject, group: EditGroup?)
   {
      self.label = label
      self.data = data
      self.group = group
   }
}

/// One manifest file being edited: its JSON, its undo history and whether it has unsaved changes. It knows nothing
/// about any window: change it inside `edit` and listen for changes.
public final class Document
{
   /// Undo steps kept.
   public static let HISTORY_LIMIT = 200

   /// The manifest. Change it only inside `edit`.
   public private(set) var data: JsonObject

   /// The full path of the file.
   public let path: String

   /// The schema of the manifest.
   public let schema: String

   /// Whether there are changes since the last save.
   public private(set) var dirty = false

   /// Grows with every change; views compare it to know when to refresh.
   public private(set) var revision = 0

   private var undo_steps: [EditStep] = []
   private var redo_steps: [EditStep] = []
   private var listeners: [() -> Void] = []

   /// How many edit() calls are open: an inner one is part of the outermost one's step.
   private var depth = 0

   /// Wraps manifest data.
   /// - Parameters:
   ///   - data: The parsed manifest.
   ///   - path: The file it belongs to.
   ///   - schema: The schema it must have.
   public init(data: JsonObject, path: String, schema: String) throws
   {
      guard data.text("schema") == schema else
      {
         throw DocumentError("schema is \(JsonText.repr(data["schema"])), expected \(JsonText.repr(schema))")
      }

      self.data = data
      self.path = Files.full_path(path)
      self.schema = schema
   }

   /// Loads a manifest file.
   public static func open(_ path: String, schema: String) throws -> Document
   {
      return try Document(data: JsonText.load(path), path: path, schema: schema)
   }

   /// The label of the step undo() would revert, or nil.
   public var undo_label: String? { undo_steps.last?.label }

   /// The label of the step redo() would apply, or nil.
   public var redo_label: String? { redo_steps.last?.label }

   /// Calls a function after every change, undo, redo and save.
   public func listen(_ listener: @escaping () -> Void) { listeners.append(listener) }

   /// Marks a document that no file holds yet as unsaved.
   public func mark_unsaved() { dirty = true }

   /// Writes the manifest.
   public func save() throws
   {
      try JsonText.save(path, .object(data))
      dirty = false
      notify()
   }

   /// Groups changes into one undo step. When they throw, the manifest is put back as it was. Inside `EditGroup.run`
   /// the step joins the group. Changes that leave the manifest the same make no step.
   public func edit(_ label: String, _ changes: () throws -> Void) throws
   {
      let before = data.copy()
      depth += 1

      do
      {
         defer { depth -= 1 }
         try changes()
      }
      catch
      {
         data = before
         throw error
      }

      if depth > 0 || data == before
      {
         return
      }

      let step = EditStep(label: label, data: before, group: EditGroup.current)
      undo_steps.append(step)

      // Inside a group the history settles when the group ends, so a group rolled back leaves it as it was.
      if let group = step.group
      {
         group.record(self, step)
      }
      else
      {
         settle()
      }

      restore(unsaved: true)
   }

   /// Reverts the last step (of a group: the whole group), and says whether something was undone.
   @discardableResult
   public func undo() -> Bool { take_step(forward: false) }

   /// Applies the last undone step again (of a group: the whole group), and says whether something was redone.
   @discardableResult
   public func redo() -> Bool { take_step(forward: true) }

   // -- for groups ---------------------------------------------------------------------------------------------------

   /// The steps undo() or redo() takes from, oldest first.
   func history(forward: Bool) -> [EditStep] { forward ? redo_steps : undo_steps }

   /// Moves the newest step of one history to the other, exchanging the manifests.
   func swap_step(forward: Bool)
   {
      let step = forward ? redo_steps.removeLast() : undo_steps.removeLast()
      swap(&data, &step.data)

      if forward
      {
         undo_steps.append(step)
      }
      else
      {
         redo_steps.append(step)
      }
   }

   /// Takes back a step of a group that failed, without a redo step. Says whether it was the newest step.
   func revert_step(_ step: EditStep) -> Bool
   {
      guard undo_steps.last === step else
      {
         return false
      }

      undo_steps.removeLast()
      data = step.data
      return true
   }

   /// Sets the unsaved state after a change and tells the listeners.
   func restore(unsaved: Bool)
   {
      dirty = unsaved
      notify()
   }

   /// Drops the oldest steps of a history.
   func drop_steps(forward: Bool, count: Int)
   {
      if forward
      {
         redo_steps.removeFirst(count)
      }
      else
      {
         undo_steps.removeFirst(count)
      }
   }

   /// After a new step: clears the redo history and keeps the newest steps, group members included.
   func settle()
   {
      let cleared = redo_steps.compactMap(\.group)
      redo_steps = []
      EditGroup.drop_through(forward: true, cleared)

      let extra = max(0, undo_steps.count - Document.HISTORY_LIMIT)
      let trimmed = undo_steps.prefix(extra).compactMap(\.group)
      undo_steps.removeFirst(extra)
      EditGroup.drop_through(forward: false, trimmed)
   }

   private func take_step(forward: Bool) -> Bool
   {
      guard let newest = history(forward: forward).last else
      {
         return false
      }

      if let group = newest.group
      {
         return group.step(forward: forward)
      }

      swap_step(forward: forward)
      restore(unsaved: true)
      return true
   }

   private func notify()
   {
      revision += 1
      listeners.forEach { $0() }
   }
}
