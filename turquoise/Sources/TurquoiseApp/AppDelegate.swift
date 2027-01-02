import AppKit
import SwiftUI
import TurquoiseCore
import UniformTypeIdentifiers

/// The application: its window, its menus and the questions asked before changes would be lost.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate, NSMenuItemValidation, NSMenuDelegate
{
   private static let APP_NAME = Studio.NAME

   /// Size the window opens at, where the screen has room for it.
   private static let START_SIZE = NSSize(width: 1440, height: 900)

   /// Smallest size at which the tools, both panes and a useful part of the map fit.
   private static let SMALLEST_SIZE = NSSize(width: 960, height: 640)

   /// Command line option that writes a picture of the window to a file and quits; automated builds check it.
   private static let SNAPSHOT_OPTION = "--snapshot"

   /// Command line option that names the page to start on.
   private static let PAGE_OPTION = "--page"

   /// Seconds the window gets to lay out and draw before its picture is taken.
   private static let SNAPSHOT_DELAY = 3.0

   /// Command line option that also writes a picture of each tab of the page, at the size the window opens at where the
   /// screen has room for it. Their names follow the first picture's.
   private static let PARTS_OPTION = "--parts"

   /// Seconds each of them gets, and all together before the program gives up: a question may wait for an answer.
   private static let PART_DELAY = 0.8
   private static let PARTS_TIME = 240.0

   /// Command line option that names the layout to show this time: "native", "python", or "ask" for the question of
   /// the first start.
   private static let VIEW_OPTION = "--view"
   private static let ASK = "ask"

   private static let FAILED: Int32 = 1

   private let model = StudioModel()
   private lazy var state = ViewState(model.studio.settings)
   private lazy var shell = NativeShell(model, state) { [weak self] in self?.end_typing() }
   private lazy var settings = SettingsWindow(state)
   private let recent_menu = NSMenu(title: "Open Recent")
   private var window: StudioWindow!

   /// A file the program was started with, kept until there is a window to show it.
   private var waiting_file: String?

   /// The menus of the page in front and of the build, and where they start in the menu bar.
   private var page_menus: [NSMenuItem] = []
   private var page_menu_start = 0

   // -- life cycle ---------------------------------------------------------------------------------------------------

   func applicationDidFinishLaunching(_ notification: Notification)
   {
      var arguments = Array(CommandLine.arguments.dropFirst())
      let snapshot = AppDelegate.take_option(AppDelegate.SNAPSHOT_OPTION, of: &arguments)
      let page = AppDelegate.take_option(AppDelegate.PAGE_OPTION, of: &arguments)
      let view = AppDelegate.take_option(AppDelegate.VIEW_OPTION, of: &arguments)

      // Nobody answers the question of the first start while pictures are taken.
      if view != nil || snapshot != nil
      {
         state.try_out(view == AppDelegate.ASK ? nil : view.flatMap(StudioLayout.init) ?? .native)
      }

      // The window comes first: AppKit may ask which menu items are possible as soon as there is a menu.
      window = make_window()
      show_layout()
      model.on_change = { [weak self] in self?.refresh_window() }

      // Later: the click that changes the layout is still at work in the view that goes away.
      state.on_change = { [weak self] in DispatchQueue.main.async { self?.show_layout() } }

      if let path = arguments.first(where: { !$0.hasPrefix("-") && $0.hasSuffix(".json") }) ?? waiting_file
      {
         model.studio.open_game(path)
      }

      if let page
      {
         model.studio.show_page(page)
      }

      window.makeKeyAndOrderFront(nil)

      // AppKit gives the keys to the first field it finds, which would be a search.
      window.makeFirstResponder(nil)
      NSApp.activate(ignoringOtherApps: true)

      if let snapshot
      {
         DispatchQueue.main.asyncAfter(deadline: .now() + AppDelegate.SNAPSHOT_DELAY)
         {
            self.write_snapshot(to: snapshot)

            if arguments.contains(AppDelegate.PARTS_OPTION)
            {
               self.write_parts(after: snapshot)
            }
            else
            {
               self.end_snapshots()
            }
         }
      }
   }

   /// Takes an option and its value out of the command line; nil when it isn't there.
   private static func take_option(_ name: String, of arguments: inout [String]) -> String?
   {
      guard let option = arguments.firstIndex(of: name), option + 1 < arguments.count else
      {
         return nil
      }

      defer { arguments.removeSubrange(option...option + 1) }
      return arguments[option + 1]
   }

   func application(_ sender: NSApplication, openFiles names: [String])
   {
      // The Studio shows one game at a time. AppKit hands over the files of a start before the start is finished.
      if window == nil
      {
         waiting_file = names.first
      }
      else if let name = names.first
      {
         end_typing()
         model.studio.open_game(name)
      }

      sender.reply(toOpenOrPrint: .success)
   }

   func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

   func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply
   {
      // Closing the window asked already; a window that is gone has nothing left to ask about.
      return !window.isVisible || can_close() ? .terminateNow : .terminateCancel
   }

   func windowShouldClose(_ sender: NSWindow) -> Bool { can_close() }

   // -- window -------------------------------------------------------------------------------------------------------

   private func make_window() -> StudioWindow
   {
      let made = StudioWindow(contentRect: NSRect(origin: .zero, size: AppDelegate.START_SIZE),
                              styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered,
                              defer: false)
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

   /// Shows the chosen layout in the window, or the question for it, and makes the menus that belong to it.
   private func show_layout()
   {
      if window.contentViewController != nil
      {
         NativeShell.remove(from: window)
      }

      switch state.layout
      {
         case .native:
            shell.install(in: window)

         case .python:
            show(StudioView(model: model))

         case nil:
            show(WelcomeView { [weak self] in self?.state.choose($0) })
      }

      NSApp.mainMenu = make_menu()
      page_menus = []
      refresh_window()
   }

   private func show<Content: View>(_ content: Content)
   {
      let view = NSHostingView(rootView: content)

      // The user gives the window its size, not what is in it.
      view.sizingOptions = []
      window.contentView = view
   }

   private func refresh_window()
   {
      // The Mac layout has the page below the game's name; the other one has both in the title.
      let game = model.studio.game_name ?? Studio.NAME
      window.title = state.layout == .native ? game : model.studio.window_title
      window.subtitle = state.layout == .native ? model.studio.place_title : ""
      window.representedURL = model.file.map { URL(fileURLWithPath: $0) }
      window.isDocumentEdited = model.dirty
      refresh_page_menus()
   }

   private func write_snapshot(to path: String)
   {
      // The toolbar is outside the window's content.
      let content = window.contentView
      let shown = state.layout == .native ? content?.superview : content

      guard let view = shown, let picture = view.bitmapImageRepForCachingDisplay(in: view.bounds) else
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
   }

   private func end_snapshots() { exit(model.file == nil ? AppDelegate.FAILED : EXIT_SUCCESS) }

   /// Writes a picture of each part of the page in front.
   private func write_parts(after path: String)
   {
      window.is_free = true
      window.setContentSize(AppDelegate.START_SIZE)
      DispatchQueue.main.asyncAfter(deadline: .now() + AppDelegate.PARTS_TIME) { exit(AppDelegate.FAILED) }

      let start = (path as NSString).deletingPathExtension
      write_next(of: PageTour { [model] in model.studio.page.view() }, to: start)
   }

   private func write_next(of tour: PageTour, to start: String)
   {
      guard let name = tour.next() else
      {
         end_snapshots()
         return
      }

      DispatchQueue.main.asyncAfter(deadline: .now() + AppDelegate.PART_DELAY)
      {
         self.write_snapshot(to: name.isEmpty ? "\(start)-.png" : "\(start)-\(name).png")
         self.write_next(of: tour, to: start)
      }
   }

   // -- files --------------------------------------------------------------------------------------------------------

   /// Asks what has to be asked before the window closes.
   private func can_close() -> Bool
   {
      end_typing()
      return model.studio.can_close()
   }

   /// Hands over the text of a box that is being edited, so that it is part of what is saved or taken back.
   private func end_typing()
   {
      if let editor = window.firstResponder as? NSText, editor.isFieldEditor
      {
         window.makeFirstResponder(nil)
      }
   }

   @objc private func choose_file(_ sender: Any?)
   {
      end_typing()
      model.studio.choose_game()
   }

   @objc private func new_game(_ sender: Any?)
   {
      end_typing()
      model.studio.new_game()
   }

   @objc private func new_battle_data(_ sender: Any?) { model.studio.new_battle_data() }

   @objc private func open_sample(_ sender: Any?)
   {
      end_typing()
      model.studio.open_sample()
   }

   @objc private func add_world(_ sender: Any?)
   {
      end_typing()
      model.studio.add_world()
   }

   @objc private func open_data_file(_ sender: Any?) { model.studio.open_data_file() }

   @objc private func open_recent(_ sender: NSMenuItem)
   {
      if let path = sender.representedObject as? String
      {
         end_typing()
         model.studio.open_game(path)
      }
   }

   @objc private func clear_recent(_ sender: Any?)
   {
      model.studio.settings.forget_files()
      refresh_window()
   }

   @objc private func show_settings(_ sender: Any?) { settings.show() }

   @objc private func save_all(_ sender: Any?)
   {
      end_typing()
      model.save()
   }

   @objc private func undo_change(_ sender: Any?)
   {
      end_typing()
      model.studio.page.undo()
   }

   @objc private func redo_change(_ sender: Any?)
   {
      end_typing()
      model.studio.page.redo()
   }

   @objc private func show_page(_ sender: NSMenuItem)
   {
      if let id = sender.representedObject as? String
      {
         end_typing()
         model.studio.go_to(Place(id))
      }
   }

   @objc private func zoom_in(_ sender: Any?) { model.zoom = ZoomLevels.stepped(model.zoom, by: 1) }

   @objc private func zoom_out(_ sender: Any?) { model.zoom = ZoomLevels.stepped(model.zoom, by: -1) }

   @objc private func toggle_grid(_ sender: Any?) { model.grid_shown.toggle() }

   // -- menus --------------------------------------------------------------------------------------------------------

   func validateMenuItem(_ item: NSMenuItem) -> Bool
   {
      let page = model.studio.page

      // Only the layout is asked for at first.
      guard state.layout != nil else
      {
         return false
      }

      switch item.action
      {
         case #selector(save_all):
            // A box still being edited is not a change yet, so saving stays possible.
            return model.dirty || (window?.firstResponder as? NSText)?.isFieldEditor == true

         case #selector(undo_change):
            item.title = page.undo_label.map { "Undo \($0)" } ?? "Undo"
            return page.undo_label != nil

         case #selector(redo_change):
            item.title = page.redo_label.map { "Redo \($0)" } ?? "Redo"
            return page.redo_label != nil

         case #selector(toggle_grid):
            item.state = model.grid_shown ? .on : .off
            return page === model.studio.world

         case #selector(zoom_in), #selector(zoom_out):
            return page === model.studio.world

         case #selector(add_world):
            return model.studio.project.file != nil

         case #selector(show_page):
            item.state = item.representedObject as? String == page.id ? .on : .off
            return true

         default:
            return true
      }
   }

   func menuNeedsUpdate(_ menu: NSMenu)
   {
      if let index = page_menus.firstIndex(where: { $0.submenu === menu })
      {
         let shown = model.studio.menus
         menu.removeAllItems()

         if shown.indices.contains(index)
         {
            shown[index].entries.map(EntryMenuItem.make).forEach(menu.addItem)
         }
      }

      guard menu === recent_menu else
      {
         return
      }

      menu.removeAllItems()

      for path in model.studio.settings.recent_files
      {
         // Every game's file has the same name, so the whole path is shown.
         let item = own_item((path as NSString).abbreviatingWithTildeInPath, #selector(open_recent), "")
         item.representedObject = path
         menu.addItem(item)
      }

      if menu.items.isEmpty
      {
         let item = NSMenuItem(title: "Nothing opened yet", action: nil, keyEquivalent: "")
         item.isEnabled = false
         menu.addItem(item)
      }
      else
      {
         menu.addItem(.separator())
         menu.addItem(own_item("Clear Menu", #selector(clear_recent), ""))
      }
   }

   /// Puts the menus of the page in front into the menu bar; their entries are made when a menu opens.
   private func refresh_page_menus()
   {
      let titles = model.studio.menus.map(\.title)

      guard state.layout != nil, let bar = NSApp.mainMenu, page_menus.map(\.title) != titles else
      {
         return
      }

      page_menus.forEach(bar.removeItem)
      page_menus = titles.map { title in
         let menu = NSMenu(title: title)
         menu.autoenablesItems = false
         menu.delegate = self
         let holder = NSMenuItem(title: title, action: nil, keyEquivalent: "")
         holder.submenu = menu
         return holder
      }

      for (index, holder) in page_menus.enumerated()
      {
         bar.insertItem(holder, at: page_menu_start + index)
      }
   }

   private func page_items() -> [NSMenuItem]
   {
      return model.studio.pages.enumerated().map { index, page in
         let item = own_item(page.title, #selector(show_page), String(index + 1))
         item.representedObject = page.id
         return item
      }
   }

   /// An item of the Find menu; the text view tells them apart by their tags.
   private func find_item(_ title: String, _ action: NSTextFinder.Action, _ key: String) -> NSMenuItem
   {
      let item = system_item(title, #selector(NSResponder.performTextFinderAction), key)
      item.tag = action.rawValue
      return item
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

      let full_screen = system_item("Enter Full Screen", #selector(NSWindow.toggleFullScreen), "f")
      full_screen.keyEquivalentModifierMask = [.command, .control]

      let bar = NSMenu()

      add(to: bar, AppDelegate.APP_NAME,
          [system_item("About \(AppDelegate.APP_NAME)", #selector(NSApplication.orderFrontStandardAboutPanel(_:)), ""),
           .separator(),
           own_item("Settings...", #selector(show_settings), ","),
           .separator(),
           system_item("Hide \(AppDelegate.APP_NAME)", #selector(NSApplication.hide), "h"),
           hide_others,
           system_item("Show All", #selector(NSApplication.unhideAllApplications), ""),
           .separator(),
           system_item("Quit \(AppDelegate.APP_NAME)", #selector(NSApplication.terminate), "q")])

      add(to: bar, "File",
          [own_item("New Game...", #selector(new_game), "n"), own_item("Open a Sample...", #selector(open_sample), ""),
           own_item("New Battle Data...", #selector(new_battle_data), ""), .separator(),
           own_item("Open...", #selector(choose_file), "o"), recent,
           own_item("Add World to Game...", #selector(add_world), ""),
           own_item("Open Data File (Read-Only)...", #selector(open_data_file), ""), .separator(),
           own_item("Save All", #selector(save_all), "s"), .separator(),
           system_item("Close", #selector(NSWindow.performClose), "w")])

      add(to: bar, "Edit",
          [own_item("Undo", #selector(undo_change), "z"), redo, .separator(),
           system_item("Cut", #selector(NSText.cut), "x"),
           system_item("Copy", #selector(NSText.copy(_:)), "c"),
           system_item("Paste", #selector(NSText.paste), "v"),
           system_item("Select All", #selector(NSText.selectAll), "a"), .separator(),
           find_item("Find...", .showFindInterface, "f"), find_item("Find and Replace...", .showReplaceInterface, ""),
           find_item("Find Next", .nextMatch, ""), find_item("Find Previous", .previousMatch, "")])

      page_menu_start = bar.items.count

      add(to: bar, "View", native_items() + page_items() +
          [.separator(),
           own_item("Zoom In", #selector(zoom_in), "+"), own_item("Zoom Out", #selector(zoom_out), "-"),
           own_item("Grid", #selector(toggle_grid), "g"), .separator(),
           full_screen])

      let window_menu = add(to: bar, "Window",
                            [system_item("Minimize", #selector(NSWindow.performMiniaturize), "m"),
                             system_item("Zoom", #selector(NSWindow.performZoom), "")])
      NSApp.windowsMenu = window_menu

      if state.layout == .native
      {
         // The system puts its search for menu entries into it.
         NSApp.helpMenu = add(to: bar, "Help", [])
      }

      return bar
   }

   /// What the View menu has for the Mac layout alone.
   private func native_items() -> [NSMenuItem]
   {
      guard state.layout == .native else
      {
         return []
      }

      let sidebar = system_item("Show Sidebar", #selector(NSSplitViewController.toggleSidebar), "s")
      sidebar.keyEquivalentModifierMask = [.command, .control]
      let inspector = own_item("Show Inspector", #selector(NativeShell.toggle_inspector), "i")
      inspector.keyEquivalentModifierMask = [.command, .control]
      let items = [own_item("Back", #selector(NativeShell.go_back), "["),
                   own_item("Forward", #selector(NativeShell.go_forward), "]"), inspector]
      items.forEach { $0.target = shell }
      return [items[0], items[1], .separator(), sidebar, inspector, .separator()]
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

/// A menu item made from an entry of a page's menu.
@MainActor
final class EntryMenuItem: NSMenuItem
{
   private static let SHIFT = "shift+"
   private static let FUNCTION_KEY = "F"

   private var click: () -> Void = {}

   static func make(_ entry: MenuEntry) -> NSMenuItem
   {
      guard entry.click != nil || !entry.entries.isEmpty else
      {
         return .separator()
      }

      let item = EntryMenuItem(title: entry.label, action: #selector(run), keyEquivalent: entry.shortcut)
      item.use_function_key(entry.shortcut)
      item.click = entry.click ?? {}
      item.target = item
      item.isEnabled = entry.is_enabled
      item.state = entry.is_ticked ? .on : .off

      if !entry.entries.isEmpty
      {
         let menu = NSMenu(title: entry.label)
         menu.autoenablesItems = false
         entry.entries.map(EntryMenuItem.make).forEach(menu.addItem)
         item.submenu = menu
      }

      return item
   }

   /// Gives the item a function key, when its shortcut names one.
   private func use_function_key(_ shortcut: String)
   {
      let is_shifted = shortcut.hasPrefix(EntryMenuItem.SHIFT)
      let key = is_shifted ? String(shortcut.dropFirst(EntryMenuItem.SHIFT.count)) : shortcut

      if key.hasPrefix(EntryMenuItem.FUNCTION_KEY), let number = Int(key.dropFirst()),
         let scalar = UnicodeScalar(NSF1FunctionKey + number - 1)
      {
         keyEquivalent = String(scalar)
         keyEquivalentModifierMask = is_shifted ? [.shift] : []
      }
   }

   @objc private func run(_ sender: Any?) { click() }
}

/// The application's window.
final class StudioWindow: NSWindow
{
   /// Whether it may be larger than the screen.
   var is_free = false

   override func constrainFrameRect(_ frame: NSRect, to screen: NSScreen?) -> NSRect
   {
      return is_free ? frame : super.constrainFrameRect(frame, to: screen)
   }
}
