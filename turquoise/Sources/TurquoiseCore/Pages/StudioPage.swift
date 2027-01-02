/// A page of the Studio: one part of the open game, such as its scripts.
open class StudioPage: Panel
{
   /// Its name in the program.
   open var id: String { "" }

   /// Its name in the page list.
   open var title: String { "" }

   /// The key of the project manifest that names its file.
   open var file_key: String { "" }

   /// The file it has open, or nil.
   public private(set) var file: String?

   /// Whether it has unsaved changes.
   open var dirty: Bool { false }

   /// What Undo would take back, or nil.
   open var undo_label: String? { nil }

   /// What Redo would apply again, or nil.
   open var redo_label: String? { nil }

   /// Its documents with unsaved changes, for pages that read other pages' files.
   open var unsaved: [Document] { [] }

   /// Its document of a file another page is about to change, or nil when the file is not one of the page's.
   open func document(at path: String) throws -> Document? { nil }

   /// Its own menus.
   open var menus: [PageMenu] { [] }

   /// The parts it shows one at a time, such as its tabs; empty: it is one piece.
   open var parts: [PagePart] { [] }

   /// The id of the part in front, or nil.
   open var front_part: String? { nil }

   /// Brings a part to the front.
   open func show_part(_ id: String) {}

   /// Opens a file. When that fails, the page is closed.
   public func open(_ path: String) throws
   {
      close()
      try open_file(path)
      file = Files.full_path(path)
      refresh()
   }

   /// Goes on with the open file under another name, as after "Save As".
   func move(to path: String) { file = Files.full_path(path) }

   /// Lets go of the file, also of unsaved changes.
   public func close()
   {
      file = nil
      close_file()
      refresh()
   }

   /// Called when the page comes to the front: files of other pages may have changed.
   open func appear() {}

   /// Called when another page comes to the front.
   open func disappear() {}

   /// Opens the page's file.
   open func open_file(_ path: String) throws {}

   /// Forgets the open file. Called without one too.
   open func close_file() {}

   /// Saves the page's changes.
   open func save() throws {}

   /// Takes the last change back.
   open func undo() {}

   /// Applies the last change taken back again.
   open func redo() {}
}
