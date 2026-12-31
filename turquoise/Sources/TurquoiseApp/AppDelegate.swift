import AppKit
import SwiftUI
import UniformTypeIdentifiers

/// The application: its window, its menus and the questions asked before changes would be lost.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate, NSMenuItemValidation, NSMenuDelegate
{
   private static let APP_NAME = "CapsuleCreatures Studio"

   /// Size the window opens at, where the screen has room for it.
   private static let START_SIZE = NSSize(width: 1440, height: 900)

   /// Smallest size at which the tools, both panes and a useful part of the map fit.
   private static let SMALLEST_SIZE = NSSize(width: 960, height: 640)

   /// Command line option that writes a picture of the window to a file and quits; automated builds check it.
   private static let SNAPSHOT_OPTION = "--snapshot"

   /// Seconds the window gets to lay out and draw before its picture is taken.
   private static let SNAPSHOT_DELAY = 3.0

   private static let FAILED: Int32 = 1

   private let model = StudioModel()
   private let recent_menu = NSMenu(title: "Open Recent")
   private var window: NSWindow!

   // -- life cycle ---------------------------------------------------------------------------------------------------

   func applicationDidFinishLaunching(_ notification: Notification)
   {
      NSApp.mainMenu = make_menu()
      window = make_window()
      model.on_change = { [weak self] in self?.refresh_window() }
      refresh_window()

      var arguments = Array(CommandLine.arguments.dropFirst())
      var snapshot: String?

      if let option = arguments.firstIndex(of: AppDelegate.SNAPSHOT_OPTION), option + 1 < arguments.count
      {
         snapshot = arguments[option + 1]
         arguments.removeSubrange(option...option + 1)
      }

      if let path = arguments.first(where: { !$0.hasPrefix("-") && $0.hasSuffix(".json") })
      {
         open(path)
      }

      window.makeKeyAndOrderFront(nil)
      NSApp.activate(ignoringOtherApps: true)

      if let snapshot
      {
         DispatchQueue.main.asyncAfter(deadline: .now() + AppDelegate.SNAPSHOT_DELAY)
         {
            self.write_snapshot(to: snapshot)
         }
      }
   }

   func application(_ sender: NSApplication, openFiles names: [String])
   {
      // The Studio shows one game at a time.
      if let name = names.first, settle_changes()
      {
         open(name)
      }

      sender.reply(toOpenOrPrint: .success)
   }

   func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

   func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply
   {
      // Closing the window asked already; a window that is gone has nothing left to ask about.
      return !window.isVisible || settle_changes() ? .terminateNow : .terminateCancel
   }

   func windowShouldClose(_ sender: NSWindow) -> Bool { settle_changes() }

   // -- window -------------------------------------------------------------------------------------------------------

   private func make_window() -> NSWindow
   {
      let made = NSWindow(contentRect: NSRect(origin: .zero, size: AppDelegate.START_SIZE),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered,
                          defer: false)
      made.contentView = NSHostingView(rootView: StudioView(model: model))
      made.contentMinSize = AppDelegate.SMALLEST_SIZE
      made.isReleasedWhenClosed = false
      made.delegate = self

      // A small screen gets a window that fits it.
      if let free = NSScreen.main?.visibleFrame
      {
         let size = NSSize(width: min(made.frame.width, free.width), height: min(made.frame.height, free.height))
         made.setFrame(NSRect(origin: free.origin, size: size), display: false)
      }

      made.center()
      made.setFrameAutosaveName("Studio")
      return made
   }

   private func refresh_window()
   {
      window.title = model.file.map { ($0 as NSString).lastPathComponent } ?? AppDelegate.APP_NAME
      window.subtitle = model.file == nil ? "" : AppDelegate.APP_NAME
      window.representedURL = model.file.map { URL(fileURLWithPath: $0) }
      window.isDocumentEdited = model.dirty
   }

   private func write_snapshot(to path: String)
   {
      guard let view = window.contentView, let picture = view.bitmapImageRepForCachingDisplay(in: view.bounds) else
      {
         exit(AppDelegate.FAILED)
      }

      view.cacheDisplay(in: view.bounds, to: picture)

      do
      {
         try picture.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
      }
      catch
      {
         FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
         exit(AppDelegate.FAILED)
      }

      exit(model.session == nil ? AppDelegate.FAILED : EXIT_SUCCESS)
   }

   // -- files --------------------------------------------------------------------------------------------------------

   private func open(_ path: String)
   {
      if model.open(path)
      {
         NSDocumentController.shared.noteNewRecentDocumentURL(URL(fileURLWithPath: path))
      }
   }

   /// Asks about unsaved changes.
   /// - Returns: whether to go on.
   private func settle_changes() -> Bool
   {
      guard model.dirty else
      {
         return true
      }

      switch Dialogs.ask_to_save()
      {
         case .save:
            return model.save()

         case .discard:
            return true

         case .cancel:
            return false
      }
   }

   @objc private func choose_file(_ sender: Any?)
   {
      guard settle_changes() else
      {
         return
      }

      let panel = NSOpenPanel()
      panel.allowedContentTypes = [.json]
      panel.message = "Open a game (reference/project.json) or a world (world.json)"

      if panel.runModal() == .OK, let url = panel.url
      {
         open(url.path)
      }
   }

   @objc private func open_recent(_ sender: NSMenuItem)
   {
      if let url = sender.representedObject as? URL, settle_changes()
      {
         open(url.path)
      }
   }

   @objc private func save_all(_ sender: Any?) { model.save() }

   @objc private func undo_change(_ sender: Any?) { model.session?.undo() }

   @objc private func redo_change(_ sender: Any?) { model.session?.redo() }

   @objc private func zoom_in(_ sender: Any?) { model.zoom = ZoomLevels.stepped(model.zoom, by: 1) }

   @objc private func zoom_out(_ sender: Any?) { model.zoom = ZoomLevels.stepped(model.zoom, by: -1) }

   @objc private func toggle_grid(_ sender: Any?) { model.grid_shown.toggle() }

   // -- menus --------------------------------------------------------------------------------------------------------

   func validateMenuItem(_ item: NSMenuItem) -> Bool
   {
      let target = model.session?.undo_target

      switch item.action
      {
         case #selector(save_all):
            return model.dirty

         case #selector(undo_change):
            item.title = target?.undo_label.map { "Undo \($0)" } ?? "Undo"
            return target?.undo_label != nil

         case #selector(redo_change):
            item.title = target?.redo_label.map { "Redo \($0)" } ?? "Redo"
            return target?.redo_label != nil

         case #selector(toggle_grid):
            item.state = model.grid_shown ? .on : .off
            return true

         default:
            return true
      }
   }

   func menuNeedsUpdate(_ menu: NSMenu)
   {
      guard menu === recent_menu else
      {
         return
      }

      menu.removeAllItems()

      for url in NSDocumentController.shared.recentDocumentURLs
      {
         // Every game's file has the same name, so the whole path is shown.
         let title = (url.path as NSString).abbreviatingWithTildeInPath
         let item = own_item(title, #selector(open_recent), "")
         item.representedObject = url
         menu.addItem(item)
      }
   }

   private func own_item(_ title: String, _ action: Selector, _ key: String) -> NSMenuItem
   {
      let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
      item.target = self
      return item
   }

   /// An item whose action goes to whatever has the keyboard, such as a text box.
   private func system_item(_ title: String, _ action: Selector, _ key: String) -> NSMenuItem
   {
      return NSMenuItem(title: title, action: action, keyEquivalent: key)
   }

   private func make_menu() -> NSMenu
   {
      let recent = NSMenuItem(title: "Open Recent", action: nil, keyEquivalent: "")
      recent_menu.delegate = self
      recent.submenu = recent_menu

      let hide_others = system_item("Hide Others", #selector(NSApplication.hideOtherApplications), "h")
      hide_others.keyEquivalentModifierMask = [.command, .option]
      let redo = own_item("Redo", #selector(redo_change), "z")
      redo.keyEquivalentModifierMask = [.command, .shift]

      let bar = NSMenu()

      add(to: bar, AppDelegate.APP_NAME,
          [system_item("About \(AppDelegate.APP_NAME)", #selector(NSApplication.orderFrontStandardAboutPanel(_:)), ""),
           .separator(),
           system_item("Hide \(AppDelegate.APP_NAME)", #selector(NSApplication.hide), "h"),
           hide_others,
           system_item("Show All", #selector(NSApplication.unhideAllApplications), ""),
           .separator(),
           system_item("Quit \(AppDelegate.APP_NAME)", #selector(NSApplication.terminate), "q")])

      add(to: bar, "File",
          [own_item("Open...", #selector(choose_file), "o"), recent, .separator(),
           own_item("Save All", #selector(save_all), "s"), .separator(),
           system_item("Close", #selector(NSWindow.performClose), "w")])

      add(to: bar, "Edit",
          [own_item("Undo", #selector(undo_change), "z"), redo, .separator(),
           system_item("Cut", #selector(NSText.cut), "x"),
           system_item("Copy", #selector(NSText.copy(_:)), "c"),
           system_item("Paste", #selector(NSText.paste), "v"),
           system_item("Select All", #selector(NSText.selectAll), "a")])

      add(to: bar, "View",
          [own_item("Zoom In", #selector(zoom_in), "+"), own_item("Zoom Out", #selector(zoom_out), "-"),
           own_item("Grid", #selector(toggle_grid), "g"), .separator(),
           system_item("Enter Full Screen", #selector(NSWindow.toggleFullScreen), "f")])

      let window_menu = add(to: bar, "Window",
                            [system_item("Minimize", #selector(NSWindow.performMiniaturize), "m"),
                             system_item("Zoom", #selector(NSWindow.performZoom), "")])
      NSApp.windowsMenu = window_menu
      return bar
   }

   @discardableResult
   private func add(to bar: NSMenu, _ title: String, _ items: [NSMenuItem]) -> NSMenu
   {
      let menu = NSMenu(title: title)
      items.forEach(menu.addItem)
      let holder = NSMenuItem(title: title, action: nil, keyEquivalent: "")
      holder.submenu = menu
      bar.addItem(holder)
      return menu
   }
}
