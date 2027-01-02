import SwiftUI
import TurquoiseCore
import UniformTypeIdentifiers

/// Answers the questions of the pages with macOS's own dialogs.
///
/// The core doesn't know about threads; every page runs on the main one, which `assumeIsolated` states and checks.
final class WindowHost: PanelHost
{
   func tell(_ title: String, _ message: String)
   {
      MainActor.assumeIsolated { Dialogs.tell(title, message) }
   }

   func confirm(_ title: String, _ question: String, action: String) -> Bool
   {
      return MainActor.assumeIsolated { Dialogs.confirm(title, question, action: action) }
   }

   func ask_to_save(_ question: String) -> SaveAnswer
   {
      return MainActor.assumeIsolated { Dialogs.ask_to_save(question) }
   }

   func ask_text(_ title: String, _ label: String, start: String) -> String?
   {
      return MainActor.assumeIsolated { Dialogs.ask_name(title, label, start: start) }
   }

   func ask_color(_ title: String, start: Color8) -> Color8?
   {
      return MainActor.assumeIsolated { Dialogs.ask_color(title, start: start.shown) }
   }

   func show_form(_ title: String, _ form: Panel, action: String) -> Bool
   {
      return MainActor.assumeIsolated { Dialogs.show_form(title, form, action: action) }
   }

   func open_file(_ question: FileQuestion) -> String?
   {
      return MainActor.assumeIsolated
      {
         let panel = NSOpenPanel()
         return WindowHost.run(panel, question)
      }
   }

   func open_files(_ question: FileQuestion) -> [String]
   {
      return MainActor.assumeIsolated
      {
         let panel = NSOpenPanel()
         panel.allowsMultipleSelection = true
         return WindowHost.run(panel, question) == nil ? [] : panel.urls.map(\.path)
      }
   }

   func open_folder(_ title: String, start: String?) -> String?
   {
      return MainActor.assumeIsolated
      {
         let panel = NSOpenPanel()
         panel.canChooseFiles = false
         panel.canChooseDirectories = true
         panel.canCreateDirectories = true
         return WindowHost.run(panel, FileQuestion(title, [], folder: start))
      }
   }

   func ask_which(_ title: String, _ question: String, _ answers: [String]) -> Int?
   {
      return MainActor.assumeIsolated { Dialogs.ask_which(title, question, answers) }
   }

   func copy(_ text: String)
   {
      MainActor.assumeIsolated
      {
         NSPasteboard.general.clearContents()
         NSPasteboard.general.setString(text, forType: .string)
      }
   }

   func show_window(_ title: String, _ panel: Panel)
   {
      MainActor.assumeIsolated
      {
         panel.host = self
         PanelWindow.show(title, panel)
      }
   }

   func remembered(_ key: String) -> String? { UserDefaults.standard.string(forKey: key) }
   func remember(_ value: String, for key: String) { UserDefaults.standard.set(value, forKey: key) }

   /// PNG files are read by the core, which keeps their exact colors; other kinds by macOS.
   func read_image(_ path: String) throws -> PixelImage
   {
      do
      {
         return try PngFile.read(path)
      }
      catch
      {
         guard let image = PixelImage(system_file: path) else
         {
            throw error
         }

         return image
      }
   }

   func save_file(_ question: FileQuestion) -> String?
   {
      return MainActor.assumeIsolated
      {
         let panel = NSSavePanel()
         panel.nameFieldStringValue = question.name ?? ""
         return WindowHost.run(panel, question)
      }
   }

   @MainActor
   private static func run(_ panel: NSSavePanel, _ question: FileQuestion) -> String?
   {
      panel.message = question.title
      panel.allowedContentTypes = question.extensions.compactMap { UTType(filenameExtension: $0) }
      panel.directoryURL = question.folder.map { URL(fileURLWithPath: $0, isDirectory: true) }
      return panel.runModal() == .OK ? panel.url?.path : nil
   }

   func later(_ seconds: Double, _ work: @escaping () -> Void) -> WaitingWork
   {
      let item = DispatchWorkItem(block: work)
      DispatchQueue.main.asyncAfter(deadline: .now() + seconds, execute: item)
      return DelayedWork(item)
   }
}

/// Work on the main queue that can still be dropped.
private final class DelayedWork: WaitingWork
{
   private let item: DispatchWorkItem

   init(_ item: DispatchWorkItem)
   {
      self.item = item
   }

   func cancel() { item.cancel() }
}
