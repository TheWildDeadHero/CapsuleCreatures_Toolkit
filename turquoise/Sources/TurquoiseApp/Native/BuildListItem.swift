import AppKit
import TurquoiseCore

/// A list of the build on the toolbar: a pop-up button that shows what is chosen.
@MainActor
final class BuildListItem: NSToolbarItem
{
   private let list: BuildPanel.List
   private let build: BuildPanel
   private let button = NSPopUpButton(frame: .zero, pullsDown: false)

   init(_ list: BuildPanel.List, _ build: BuildPanel, identifier: NSToolbarItem.Identifier)
   {
      self.list = list
      self.build = build
      super.init(itemIdentifier: identifier)
      button.bezelStyle = .texturedRounded
      button.menu?.autoenablesItems = false
      button.setAccessibilityLabel(list.title)
      label = list.title
      paletteLabel = list.title
      view = button
      validate()
   }

   /// Shows the choice as it is now. The toolbar calls this for what has a view of its own, after every event.
   override func validate()
   {
      let entries = build.entries(of: list)

      if button.itemTitles != entries.map(\.label)
      {
         button.removeAllItems()
         entries.map(EntryMenuItem.make).forEach { button.menu?.addItem($0) }
      }

      button.selectItem(at: entries.firstIndex(where: \.is_ticked) ?? 0)
      button.isEnabled = build.can_choose
      toolTip = build.tip(of: list)
   }
}
