/// One entry of a document's undo or redo history.
final class EditStep
{
   /// What the step is called.
   let label: String

   /// The manifest to go back (or forward) to.
   var data: JsonObject

   /// The unsaved sounds that go with it.
   var sounds: [String: [UInt8]]

   /// The group the step is part of, or nil.
   let group: EditGroup?

   init(label: String, data: JsonObject, sounds: [String: [UInt8]], group: EditGroup?)
   {
      self.label = label
      self.data = data
      self.sounds = sounds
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
   public private(set) var path: String

   /// The schema of the manifest.
   public let schema: String

   /// Whether there are changes since the last save.
   public private(set) var dirty = false

   /// Grows with every change; views compare it to know when to refresh.
   public private(set) var revision = 0

   /// Imported images no file holds yet, by their paths from the manifest; the next save writes them.
   private(set) var pending_images: [String: PixelImage] = [:]

   /// Imported sounds no file holds yet, by their paths from the manifest; the next save writes them. Undo and redo
   /// change them with the manifest, since a sound may replace another one in the same file.
   var pending_sounds: [String: [UInt8]] = [:]

   /// What `AudioManifest` found wrong the last time, and in which revision.
   var known_problems: (revision: Int, problems: [String])?

   /// The layout the file is saved in, or nil for the compact one.
   private var layout: PlainJson.Layout?

   /// Writes a file that is no JSON (a text source), or nil for a manifest.
   var writer: ((Document) throws -> Void)?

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
   /// - Parameters:
   ///   - path: The file.
   ///   - schema: The schema it must have.
   ///   - keeps_layout: Whether a file a tool wrote in Python's layout is saved in the same one.
   public static func open(_ path: String, schema: String, keeps_layout: Bool = false) throws -> Document
   {
      let (data, text) = try JsonText.load_with_text(path)
      let document = try Document(data: data, path: path, schema: schema)
      document.layout = keeps_layout ? PlainJson.Layout.detect(text, .object(data)) : nil
      return document
   }

   /// A copy to read from while this one changes: its data and unsaved files, without a history.
   func snapshot() throws -> Document
   {
      let copy = try Document(data: data.copy(), path: path, schema: schema)
      copy.pending_images = pending_images
      copy.pending_sounds = pending_sounds
      return copy
   }

   /// Gives the document another file, which the next save writes. Images it reads from its old folder come along.
   func move(to new_path: String)
   {
      let full = Files.full_path(new_path)

      if Files.folder(of: full) != Files.folder(of: path)
      {
         for relative in DocumentImages.paths(self) where pending_images[relative] == nil
         {
            pending_images[relative] = DocumentImages.read(self, relative)
         }
      }

      path = full
      dirty = true
   }

   /// The label of the step undo() would revert, or nil.
   public var undo_label: String? { undo_steps.last?.label }

   /// The label of the step redo() would apply, or nil.
   public var redo_label: String? { redo_steps.last?.label }

   /// Calls a function after every change, undo, redo and save.
   public func listen(_ listener: @escaping () -> Void) { listeners.append(listener) }

   /// Marks a document that no file holds yet as unsaved.
   public func mark_unsaved() { dirty = true }

   /// Keeps an imported image until the next save.
   func add_image(_ relative: String, _ image: PixelImage) { pending_images[relative] = image }

   /// Writes the imported images and sounds the manifest names, then the manifest.
   public func save() throws
   {
      let used = DocumentImages.paths(self)

      for (relative, image) in pending_images where used.contains(relative)
      {
         let path = Files.join(Files.folder(of: self.path), relative)
         try PngFile.write(path, image)
      }

      pending_images = [:]
      let sounds = Set(SoundFiles.paths(self))

      for (relative, bytes) in pending_sounds where sounds.contains(relative)
      {
         try Files.write(Files.join(Files.folder(of: path), relative), bytes)
      }

      pending_sounds = [:]
      try writer.map { try $0(self) } ?? JsonText.save(path, .object(data), layout)
      dirty = false
      notify()
   }

   /// Groups changes into one undo step. When they throw, the manifest is put back as it was. Inside `EditGroup.run`
   /// the step joins the group. Changes that leave the manifest the same make no step.
   public func edit(_ label: String, _ changes: () throws -> Void) throws
   {
      let before = data.copy()
      let sounds = pending_sounds
      depth += 1

      do
      {
         defer { depth -= 1 }
         try changes()
      }
      catch
      {
         data = before
         pending_sounds = sounds
         throw error
      }

      if depth > 0 || data == before
      {
         return
      }

      let step = EditStep(label: label, data: before, sounds: sounds, group: EditGroup.current)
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
      swap(&pending_sounds, &step.sounds)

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
      pending_sounds = step.sounds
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
