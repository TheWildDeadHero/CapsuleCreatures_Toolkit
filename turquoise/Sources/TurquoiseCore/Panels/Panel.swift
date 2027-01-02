/// What a file dialog offers.
public struct FileQuestion
{
   public let title: String

   /// File name endings offered, without the point, such as "json".
   public let extensions: [String]

   /// The folder it starts in, and the name a new file starts with, or nil.
   public let folder: String?
   public let name: String?

   public init(_ title: String, _ extensions: [String], folder: String? = nil, name: String? = nil)
   {
      self.title = title
      self.extensions = extensions
      self.folder = folder
      self.name = name
   }
}

/// What to do with unsaved changes.
public enum SaveAnswer: Sendable
{
   case save, discard, cancel
}

/// Work that waits for its time.
public protocol WaitingWork: AnyObject
{
   /// Drops the work, if it has not run yet.
   func cancel()
}

/// What a panel asks of the window it is in. The questions return once the user has answered. A test answers them
/// itself.
public protocol PanelHost: AnyObject
{
   /// Shows a message.
   func tell(_ title: String, _ message: String)

   /// Asks whether to go ahead; `action` is the label of the button that does.
   func confirm(_ title: String, _ question: String, action: String) -> Bool

   /// Asks what to do with unsaved changes.
   func ask_to_save(_ question: String) -> SaveAnswer

   /// Asks for a text; nil when cancelled.
   func ask_text(_ title: String, _ label: String, start: String) -> String?

   /// Asks for a color; nil when cancelled.
   func ask_color(_ title: String, start: Color8) -> Color8?

   /// Shows a form in a dialog.
   /// - Returns: whether it was accepted.
   func show_form(_ title: String, _ form: Panel, action: String) -> Bool

   /// Asks for a file to open; nil when cancelled.
   func open_file(_ question: FileQuestion) -> String?

   /// Asks for one or more files to open; none when cancelled.
   func open_files(_ question: FileQuestion) -> [String]

   /// Asks for a folder; nil when cancelled.
   func open_folder(_ title: String, start: String?) -> String?

   /// A choice of the user that was kept from an earlier time, or nil.
   func remembered(_ key: String) -> String?

   /// Keeps a choice of the user for the next time.
   func remember(_ value: String, for key: String)

   /// Reads an image file. Every window reads PNG files; the system may know more kinds.
   func read_image(_ path: String) throws -> PixelImage

   /// Asks where to save a file; nil when cancelled.
   func save_file(_ question: FileQuestion) -> String?

   /// Asks a question with several answers, each a button.
   /// - Returns: the picked button's position, or nil when cancelled.
   func ask_which(_ title: String, _ question: String, _ answers: [String]) -> Int?

   /// Puts a text on the clipboard.
   func copy(_ text: String)

   /// Shows a panel in a window of its own, which stays until the user closes it.
   func show_window(_ title: String, _ panel: Panel)

   /// Runs work a number of seconds later.
   func later(_ seconds: Double, _ work: @escaping () -> Void) -> WaitingWork
}

extension PanelHost
{
   public func open_folder(_ title: String) -> String? { open_folder(title, start: nil) }
   public func remembered(_ key: String) -> String? { nil }
   public func remember(_ value: String, for key: String) {}
   public func read_image(_ path: String) throws -> PixelImage { try PngFile.read(path) }
}

/// A part of a page: its state, what it shows and what its controls do, without a window. The application calls
/// `view()` again after each `on_change`.
open class Panel
{
   /// Called when what the panel shows may have changed.
   public var on_change: () -> Void = {}

   /// Called with a line for the status bar.
   public var on_status: (String) -> Void = { _ in }

   /// The window the panel is in; set before the panel is shown.
   public var host: PanelHost = SilentHost()
   {
      didSet { inner_panels.forEach { $0.host = host } }
   }

   public init() {}

   /// The panels this one shows inside itself. They get its window and its status line.
   open var inner_panels: [Panel] { [] }

   /// What the panel shows now.
   open func view() -> Node { .column() }

   /// Shows the panel again.
   public func refresh() { on_change() }

   /// Shows a line in the status bar.
   public func say(_ message: String) { on_status(message) }

   /// Runs a change; a refusal becomes a message under a title. The panel is shown again either way.
   /// - Returns: whether it went through.
   @discardableResult
   public func attempt(_ title: String, _ change: () throws -> Void) -> Bool
   {
      do
      {
         try change()
         refresh()
         return true
      }
      catch
      {
         // Refreshed first, so a field shows the value that stayed.
         refresh()
         host.tell(title, words(for: error))
         return false
      }
   }
}

/// A panel made of a function, for small forms in dialogs.
public final class FormPanel: Panel
{
   private let build: (FormPanel) -> Node

   /// - Parameter build: gives what it shows; it gets the panel, to show itself again after a change.
   public init(_ build: @escaping (FormPanel) -> Node)
   {
      self.build = build
      super.init()
   }

   public override func view() -> Node { build(self) }
}
