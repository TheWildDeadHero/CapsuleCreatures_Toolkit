import AppKit
import SwiftUI
import TurquoiseCore

/// The Mac layout's window: the sidebar, the toolbar and what is beside the sidebar.
@MainActor
final class NativeShell: NSObject, NSToolbarDelegate, NSToolbarItemValidation, NSMenuItemValidation,
                         NSMenuDelegate
{
   private static let SIDEBAR_WIDTH: CGFloat = 220
   private static let WIDEST_SIDEBAR: CGFloat = 400
   private static let SMALLEST_PAGE: CGFloat = 600
   private static let NAME = "Studio"

   private enum Item
   {
      static let BACK = NSToolbarItem.Identifier("back")
      static let FORWARD = NSToolbarItem.Identifier("forward")
      static let LOG = NSToolbarItem.Identifier("log")
      static let INSPECTOR = NSToolbarItem.Identifier("inspector")
   }

   private typealias Look = (symbol: String, label: String, tip: String, action: Selector)

   private let model: StudioModel
   private let state: ViewState
   private let end_typing: () -> Void

   /// The menus of the build's buttons, which are filled when they open.
   private var build_menus: [(tool: BuildPanel.Tool, menu: NSMenu)] = []

   /// - Parameter end_typing: ends what is being typed in the window.
   init(_ model: StudioModel, _ state: ViewState, end_typing: @escaping () -> Void)
   {
      self.model = model
      self.state = state
      self.end_typing = end_typing
   }

   /// Puts the layout into a window. The window's size stays.
   func install(in window: NSWindow)
   {
      let side = NSHostingController(rootView: SidebarView(model: model, end_typing: end_typing))
      let page = NSHostingController(rootView: NativeStudioView(model: model, state: state))

      // The user gives the window and its parts their sizes, not what is in them.
      side.sizingOptions = []
      page.sizingOptions = []

      let sidebar = NSSplitViewItem(sidebarWithViewController: side)
      sidebar.minimumThickness = NativeShell.SIDEBAR_WIDTH
      sidebar.maximumThickness = NativeShell.WIDEST_SIDEBAR
      let content = NSSplitViewItem(viewController: page)
      content.minimumThickness = NativeShell.SMALLEST_PAGE

      let split = NSSplitViewController()
      split.addSplitViewItem(sidebar)
      split.addSplitViewItem(content)

      let toolbar = NSToolbar(identifier: NativeShell.NAME)
      toolbar.delegate = self
      toolbar.displayMode = .iconOnly
      toolbar.allowsUserCustomization = true

      let frame = window.frame
      window.styleMask.insert(.fullSizeContentView)
      window.contentViewController = split
      window.toolbar = toolbar
      window.toolbarStyle = .unified
      window.setFrame(frame, display: true)
      split.splitView.setPosition(NativeShell.SIDEBAR_WIDTH, ofDividerAt: 0)
   }

   /// Takes the layout out of its window again.
   static func remove(from window: NSWindow)
   {
      let frame = window.frame
      window.toolbar = nil
      window.contentViewController = nil
      window.styleMask.remove(.fullSizeContentView)
      window.subtitle = ""
      window.setFrame(frame, display: false)
   }

   // -- the toolbar --------------------------------------------------------------------------------------------------

   private static func id(of tool: BuildPanel.Tool) -> NSToolbarItem.Identifier { .init(tool.rawValue) }

   func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier]
   {
      return [.toggleSidebar, .sidebarTrackingSeparator, Item.BACK, Item.FORWARD, .flexibleSpace] +
         BuildPanel.Tool.allCases.map(NativeShell.id) + [Item.LOG, .space, Item.INSPECTOR]
   }

   func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier]
   {
      return toolbarDefaultItemIdentifiers(toolbar)
   }

   private func look(of id: NSToolbarItem.Identifier) -> Look?
   {
      switch id
      {
         case Item.BACK: return ("chevron.left", "Back", "Go to the page before this one", #selector(go_back))
         case Item.FORWARD: return ("chevron.right", "Forward", "Go forward again", #selector(go_forward))
         case Item.LOG: return ("terminal", "Build Log", "Show or hide the build's log", #selector(toggle_log))
         case Item.INSPECTOR:
            return ("sidebar.right", "Inspector", "Show or hide the inspector", #selector(toggle_inspector))
         default: return nil
      }
   }

   private static func symbol(of tool: BuildPanel.Tool) -> String
   {
      switch tool
      {
         case .build: return "hammer"
         case .debug: return "play.fill"
         case .stop: return "stop.fill"
      }
   }

   func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier,
                willBeInsertedIntoToolbar is_used: Bool) -> NSToolbarItem?
   {
      if let tool = BuildPanel.Tool(rawValue: id.rawValue)
      {
         return build_item(tool, id)
      }

      guard let look = look(of: id) else
      {
         return nil
      }

      let item = NSToolbarItem(itemIdentifier: id)
      set(item, look)
      item.isNavigational = id == Item.BACK || id == Item.FORWARD
      return item
   }

   private func build_item(_ tool: BuildPanel.Tool, _ id: NSToolbarItem.Identifier) -> NSToolbarItem
   {
      let look = (NativeShell.symbol(of: tool), tool.title, model.studio.build.tip(of: tool), #selector(run_tool))

      guard !model.studio.build.entries(of: tool).isEmpty else
      {
         let item = NSToolbarItem(itemIdentifier: id)
         set(item, look)
         return item
      }

      let item = NSMenuToolbarItem(itemIdentifier: id)
      let menu = NSMenu(title: tool.title)
      menu.autoenablesItems = false
      menu.delegate = self
      build_menus = build_menus.filter { $0.tool != tool } + [(tool, menu)]
      set(item, look)
      item.menu = menu
      item.showsIndicator = true
      return item
   }

   private func set(_ item: NSToolbarItem, _ look: Look)
   {
      item.image = NSImage(systemSymbolName: look.symbol, accessibilityDescription: look.label)
      item.label = look.label
      item.paletteLabel = look.label
      item.toolTip = look.tip
      item.isBordered = true
      item.target = self
      item.action = look.action
   }

   func validateToolbarItem(_ item: NSToolbarItem) -> Bool
   {
      if let tool = BuildPanel.Tool(rawValue: item.itemIdentifier.rawValue)
      {
         item.toolTip = model.studio.build.tip(of: tool)
         return model.studio.build.can_run(tool)
      }

      switch item.itemIdentifier
      {
         case Item.BACK: return model.studio.can_go_back
         case Item.FORWARD: return model.studio.can_go_forward
         default: return true
      }
   }

   func validateMenuItem(_ item: NSMenuItem) -> Bool
   {
      switch item.action
      {
         case #selector(go_back):
            return model.studio.can_go_back

         case #selector(go_forward):
            return model.studio.can_go_forward

         case #selector(toggle_inspector):
            item.title = state.is_inspector_shown ? "Hide Inspector" : "Show Inspector"
            return true

         default:
            return true
      }
   }

   func menuNeedsUpdate(_ menu: NSMenu)
   {
      if let tool = build_menus.first(where: { $0.menu === menu })?.tool
      {
         menu.removeAllItems()
         model.studio.build.entries(of: tool).map(EntryMenuItem.make).forEach(menu.addItem)
      }
   }

   // -- what the buttons and the View menu do ------------------------------------------------------------------------

   @objc func go_back(_ sender: Any?)
   {
      end_typing()
      model.studio.go_back()
   }

   @objc func go_forward(_ sender: Any?)
   {
      end_typing()
      model.studio.go_forward()
   }

   @objc func toggle_inspector(_ sender: Any?) { state.is_inspector_shown.toggle() }

   @objc private func toggle_log(_ sender: Any?) { model.studio.build.toggle_log() }

   @objc private func run_tool(_ sender: NSToolbarItem)
   {
      if let tool = BuildPanel.Tool(rawValue: sender.itemIdentifier.rawValue)
      {
         end_typing()
         model.studio.build.run(tool)
      }
   }
}
