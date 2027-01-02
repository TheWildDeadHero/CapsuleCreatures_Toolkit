import SwiftUI
import TurquoiseCore

/// An entry of a list as the outline view needs it: an object that stays the same while the entry does.
final class EntryItem: NSObject
{
   let entry: ListEntry

   /// The items below it, made when it opens.
   private(set) lazy var items: [EntryItem] = entry.entries.map(EntryItem.init)

   init(_ entry: ListEntry) { self.entry = entry }
}

/// A list or tree of entries.
struct EntryListHost: NSViewRepresentable
{
   let list: EntryList

   func makeCoordinator() -> Coordinator { Coordinator() }

   func makeNSView(context: Context) -> NSScrollView
   {
      let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("entry"))
      column.resizingMask = .autoresizingMask
      let outline = KeyedOutlineView()
      outline.addTableColumn(column)
      outline.outlineTableColumn = column
      outline.headerView = nil
      outline.columnAutoresizingStyle = .uniformColumnAutoresizingStyle
      outline.dataSource = context.coordinator
      outline.delegate = context.coordinator
      outline.target = context.coordinator
      outline.doubleAction = #selector(Coordinator.activate_row)
      outline.on_enter = { [weak coordinator = context.coordinator] in coordinator?.activate_selected() }
      outline.on_role = { [weak coordinator = context.coordinator] in coordinator?.run($0) == true }
      outline.make_menu = { [weak coordinator = context.coordinator] in coordinator?.menu(at: $0) }
      context.coordinator.outline = outline

      let scroller = ResizingScroller()
      scroller.on_resize = { [weak coordinator = context.coordinator] in coordinator?.show_chosen() }
      scroller.documentView = outline
      scroller.hasVerticalScroller = true
      scroller.borderType = .bezelBorder
      return scroller
   }

   func updateNSView(_ scroller: NSScrollView, context: Context) { context.coordinator.show(list) }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSScrollView, context: Context) -> CGSize?
   {
      return proposal.replacingUnspecifiedDimensions(by: Spacing.LIST)
   }

   @MainActor
   final class Coordinator: NSObject, NSOutlineViewDataSource, NSOutlineViewDelegate
   {
      weak var outline: NSOutlineView?

      /// The dragged entry's id, for drops inside the same list only.
      private static let DRAGGED = NSPasteboard.PasteboardType("turquoise.list-entry")

      private var list: EntryList?
      private var items: [EntryItem] = []

      /// Whether branches the user opened or closed are open, by their entries' ids.
      private var is_open: [String: Bool] = [:]

      /// Whether the view is being filled: what it tells then is not the user's doing.
      private var is_filling = false

      /// The chosen row, where it still has to be scrolled to: before the list has a size that would go wrong.
      private var unseen_row: Int?

      func show(_ next: EntryList)
      {
         guard let outline else
         {
            return
         }

         let is_same = list.map { Coordinator.same($0.entries, next.entries) } == true
         list = next
         is_filling = true

         if next.drop == nil
         {
            outline.unregisterDraggedTypes()
         }
         else
         {
            outline.registerForDraggedTypes([Coordinator.DRAGGED])
         }

         if !is_same
         {
            items = next.entries.map(EntryItem.init)
            outline.reloadData()
            items.forEach(open_branches)
         }

         select(next.selected, in: outline)
         is_filling = false
      }

      private func open_branches(_ item: EntryItem)
      {
         if item.entry.has_entries, is_open[item.entry.id] ?? item.entry.starts_open
         {
            outline?.expandItem(item)
            item.items.forEach(open_branches)
         }
      }

      private func select(_ id: String?, in outline: NSOutlineView)
      {
         let row = (0..<outline.numberOfRows).first { (outline.item(atRow: $0) as? EntryItem)?.entry.id == id }

         guard let row else
         {
            outline.deselectAll(nil)
            return
         }

         if outline.selectedRow != row
         {
            outline.selectRowIndexes(IndexSet(integer: row), byExtendingSelection: false)
            unseen_row = row
            show_chosen()
         }
      }

      /// Scrolls to the chosen row once the list is high enough for it.
      func show_chosen()
      {
         if let row = unseen_row, let outline, let scroller = outline.enclosingScrollView,
            row < outline.numberOfRows, scroller.contentSize.height >= outline.rowHeight
         {
            outline.scrollRowToVisible(row)
            unseen_row = nil
         }
      }

      /// Whether two lists look the same.
      private static func same(_ a: [ListEntry], _ b: [ListEntry]) -> Bool
      {
         return a.count == b.count && zip(a, b).allSatisfy {
            $0.id == $1.id && $0.text == $1.text && $0.detail == $1.detail && $0.style == $1.style &&
               $0.tint == $1.tint && $0.tip == $1.tip && $0.ticked == $1.ticked && $0.reads_later == $1.reads_later &&
               ($0.reads_later || same($0.entries, $1.entries))
         }
      }

      // -- what the user does ----------------------------------------------------------------------------------------

      @objc func activate_row(_ sender: Any?)
      {
         if let outline, outline.clickedRow >= 0
         {
            activate(outline.item(atRow: outline.clickedRow) as? EntryItem)
         }
      }

      func activate_selected()
      {
         if let outline, outline.selectedRow >= 0
         {
            activate(outline.item(atRow: outline.selectedRow) as? EntryItem)
         }
      }

      private func activate(_ item: EntryItem?)
      {
         if let item
         {
            list?.activate?(item.entry.id)
         }
      }

      func outlineViewSelectionDidChange(_ notification: Notification)
      {
         if !is_filling, let outline, let item = outline.item(atRow: outline.selectedRow) as? EntryItem
         {
            list?.select(item.entry.id)
         }
      }

      func outlineViewItemDidExpand(_ notification: Notification) { remember(notification, open: true) }

      func outlineViewItemDidCollapse(_ notification: Notification) { remember(notification, open: false) }

      private func remember(_ notification: Notification, open: Bool)
      {
         if !is_filling, let item = notification.userInfo?["NSObject"] as? EntryItem
         {
            is_open[item.entry.id] = open
         }
      }

      @objc private func tick_row(_ sender: NSButton)
      {
         if let outline, let item = outline.item(atRow: outline.row(for: sender)) as? EntryItem
         {
            list?.tick?(item.entry.id, sender.state == .on)
         }
      }

      // -- its actions, in the Mac layout ---------------------------------------------------------------------------

      /// Runs the action of a key for the chosen entry; says whether there is one.
      func run(_ role: ActionRole) -> Bool
      {
         guard let action = list?.actions.first(where: { $0.role == role }) else
         {
            return false
         }

         action.is_enabled ? action.click() : NSSound.beep()
         return true
      }

      /// The menu of a right click, which also chooses the entry.
      func menu(at row: Int) -> NSMenu?
      {
         guard let outline, let actions = list?.actions, !actions.isEmpty else
         {
            return nil
         }

         let id = (outline.item(atRow: row) as? EntryItem)?.entry.id

         if id != nil, outline.selectedRow != row
         {
            outline.selectRowIndexes(IndexSet(integer: row), byExtendingSelection: false)
         }

         return RowActions.menu(actions, is_on_row: id != nil)
         { [weak self] label in
            RowActions.run(label) { [weak self] in
               self.flatMap { id == nil || $0.list?.selected == id ? $0.list?.actions : nil }
            }
         }
      }

      // -- dragging --------------------------------------------------------------------------------------------------

      /// What a drop at a child's place of an item means: beside which entry, or on one.
      private func place(_ item: Any?, _ index: Int) -> (target: String, place: EntryList.DropPlace)?
      {
         let parent = item as? EntryItem
         let children = parent?.items ?? items

         if index == NSOutlineViewDropOnItemIndex || children.isEmpty
         {
            return parent.map { ($0.entry.id, .on) }
         }

         return index < children.count ? (children[index].entry.id, .above)
                                       : (children[children.count - 1].entry.id, .below)
      }

      func outlineView(_ outlineView: NSOutlineView, pasteboardWriterForItem item: Any) -> NSPasteboardWriting?
      {
         guard list?.drop != nil, let entry = (item as? EntryItem)?.entry else
         {
            return nil
         }

         let dragged = NSPasteboardItem()
         dragged.setString(entry.id, forType: Coordinator.DRAGGED)
         return dragged
      }

      func outlineView(_ outlineView: NSOutlineView, validateDrop info: NSDraggingInfo, proposedItem item: Any?,
                       proposedChildIndex index: Int) -> NSDragOperation
      {
         // An id means nothing in another list.
         let is_own = (info.draggingSource as? NSOutlineView) === outlineView
         return is_own && place(item, index) != nil ? .move : []
      }

      func outlineView(_ outlineView: NSOutlineView, acceptDrop info: NSDraggingInfo, item: Any?,
                       childIndex index: Int) -> Bool
      {
         guard let drop = list?.drop, let dragged = info.draggingPasteboard.string(forType: Coordinator.DRAGGED),
               let (target, place) = place(item, index), target != dragged else
         {
            return false
         }

         drop(dragged, target, place)
         return true
      }

      // -- what the view asks ----------------------------------------------------------------------------------------

      func outlineView(_ outlineView: NSOutlineView, numberOfChildrenOfItem item: Any?) -> Int
      {
         return (item as? EntryItem)?.items.count ?? items.count
      }

      func outlineView(_ outlineView: NSOutlineView, child index: Int, ofItem item: Any?) -> Any
      {
         return (item as? EntryItem)?.items[index] ?? items[index]
      }

      func outlineView(_ outlineView: NSOutlineView, isItemExpandable item: Any) -> Bool
      {
         return (item as? EntryItem)?.entry.has_entries == true
      }

      func outlineView(_ outlineView: NSOutlineView, viewFor tableColumn: NSTableColumn?, item: Any) -> NSView?
      {
         guard let entry = (item as? EntryItem)?.entry else
         {
            return nil
         }

         let text = NSTextField(labelWithString: entry.text)
         text.textColor = entry.tint?.color ?? entry.style.color
         text.lineBreakMode = .byTruncatingTail
         text.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)

         let detail = NSTextField(labelWithString: entry.detail)
         detail.textColor = .secondaryLabelColor
         detail.lineBreakMode = .byTruncatingTail
         detail.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
         detail.setContentHuggingPriority(.defaultLow, for: .horizontal)

         let row = NSStackView(views: [text, detail])
         row.spacing = Spacing.SMALL
         row.toolTip = entry.tip

         if let ticked = entry.ticked
         {
            let box = NSButton(checkboxWithTitle: "", target: self, action: #selector(tick_row))
            box.state = ticked ? .on : .off
            box.setAccessibilityLabel(entry.text)
            row.insertArrangedSubview(box, at: 0)
         }

         return TableCell(row)
      }
   }
}

/// An outline view that tells when Enter or the key of an action is pressed, and has a menu for each row.
final class KeyedOutlineView: NSOutlineView
{
   var on_enter: () -> Void = {}

   /// Runs the action of a key; says whether there is one.
   var on_role: (ActionRole) -> Bool = { _ in false }
   var make_menu: (_ row: Int) -> NSMenu? = { _ in nil }

   override func menu(for event: NSEvent) -> NSMenu?
   {
      return make_menu(row(at: convert(event.locationInWindow, from: nil)))
   }

   override func keyDown(with event: NSEvent)
   {
      if KeyCodes.ENTER.contains(event.keyCode)
      {
         on_enter()
      }
      else if RowActions.role(of: event).map(on_role) != true
      {
         super.keyDown(with: event)
      }
   }
}

/// Codes of keys, the same on every keyboard layout.
enum KeyCodes
{
   /// Return, and Enter on the number pad.
   static let ENTER: Set<UInt16> = [36, 76]
   static let DELETE: UInt16 = 51
   static let FORWARD_DELETE: UInt16 = 117
   static let UP: UInt16 = 126
   static let DOWN: UInt16 = 125
}
