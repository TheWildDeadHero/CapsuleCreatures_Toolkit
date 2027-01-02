import SwiftUI
import TurquoiseCore

/// A table with cells the user changes.
struct DataTableHost: NSViewRepresentable
{
   let table: DataTable

   func makeCoordinator() -> Coordinator { Coordinator() }

   func makeNSView(context: Context) -> NSScrollView
   {
      let view = KeyedTableView()
      view.columnAutoresizingStyle = .lastColumnOnlyAutoresizingStyle
      view.usesAlternatingRowBackgroundColors = true
      view.allowsColumnReordering = false
      view.dataSource = context.coordinator
      view.delegate = context.coordinator
      view.target = context.coordinator
      view.action = #selector(Coordinator.click_cell)
      view.doubleAction = #selector(Coordinator.activate_row)
      view.registerForDraggedTypes([Coordinator.ROW_TYPE])
      view.on_enter = { [weak coordinator = context.coordinator] in coordinator?.activate_selected() }
      view.on_right_click = { [weak coordinator = context.coordinator] in coordinator?.click($0, $1, .right) }
      view.on_role = { [weak coordinator = context.coordinator] in coordinator?.run($0) == true }
      view.make_menu = { [weak coordinator = context.coordinator] in coordinator?.menu(at: $0) }
      context.coordinator.view = view

      let scroller = ResizingScroller()
      scroller.on_resize = { [weak coordinator = context.coordinator] in coordinator?.fit_columns() }
      scroller.documentView = view
      scroller.hasVerticalScroller = true
      scroller.hasHorizontalScroller = true
      scroller.borderType = .bezelBorder
      return scroller
   }

   func updateNSView(_ scroller: NSScrollView, context: Context) { context.coordinator.show(table) }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSScrollView, context: Context) -> CGSize?
   {
      return proposal.replacingUnspecifiedDimensions(by: Spacing.LIST)
   }

   @MainActor
   final class Coordinator: NSObject, NSTableViewDataSource, NSTableViewDelegate
   {
      private static let SMALLEST_COLUMN: CGFloat = 24

      /// What a cell has beside its text, and what a drop-down list and a check box have.
      private static let CELL_SPACE: CGFloat = 14
      private static let CHOICE_SPACE: CGFloat = 40
      private static let BOX_SPACE: CGFloat = 30

      /// How much wider than its space a table can be by its margins and a scroll bar.
      private static let MOST_EXCESS: CGFloat = 32

      /// The cells of a column that are measured: those with the most letters.
      private static let MEASURED = 4

      /// What a dragged row carries: its number.
      static let ROW_TYPE = NSPasteboard.PasteboardType("turquoise.table-row")

      /// What a cell's color is shown on, before its text.
      private static let SWATCH = "\u{25CF} "

      weak var view: NSTableView?

      private var table: DataTable?

      /// Whether the view is being filled: what it tells then is not the user's doing.
      private var is_filling = false

      /// What the columns need, and whether their widths are still the program's: the user's are kept.
      private var columns: [ColumnWidths.Column] = []
      private var fits_columns = true

      func show(_ next: DataTable)
      {
         guard let view else
         {
            return
         }

         let titles = next.columns.map(\.title)

         if let height = next.row_height
         {
            view.rowHeight = CGFloat(height)
         }

         let has_same_columns = table?.columns.map(\.title) == titles
         let is_same = has_same_columns && table.map { Coordinator.same($0, next) } == true
         table = next
         is_filling = true

         if !has_same_columns
         {
            make_columns(next.columns, in: view)
         }

         // Cells being edited stay as they are while nothing changes.
         if !is_same
         {
            view.reloadData()
            columns = next.columns.indices.map { Coordinator.measured(next, $0) }
            fit_columns()
         }

         view.allowsMultipleSelection = next.pick != nil

         if next.pick != nil
         {
            let rows = IndexSet(next.picked.filter(next.rows.indices.contains))

            if rows != view.selectedRowIndexes
            {
               view.selectRowIndexes(rows, byExtendingSelection: false)
            }
         }
         else if let row = next.selected, next.rows.indices.contains(row)
         {
            view.selectRowIndexes(IndexSet(integer: row), byExtendingSelection: false)
         }
         else if next.selected == nil, !is_same
         {
            view.deselectAll(nil)
         }

         is_filling = false
      }

      private func make_columns(_ columns: [DataTable.Column], in view: NSTableView)
      {
         view.tableColumns.forEach(view.removeTableColumn)
         fits_columns = true

         // The cells of a table that is clicked are boxes of one size: none of them takes the free space.
         view.columnAutoresizingStyle = table?.click == nil ? .lastColumnOnlyAutoresizingStyle : .noColumnAutoresizing

         for (index, column) in columns.enumerated()
         {
            let made = NSTableColumn(identifier: NSUserInterfaceItemIdentifier(String(index)))
            made.title = column.title
            made.minWidth = Coordinator.SMALLEST_COLUMN
            view.addTableColumn(made)
         }
      }

      /// What a column's title and its longest cells need.
      private static func measured(_ table: DataTable, _ index: Int) -> ColumnWidths.Column
      {
         let column = table.columns[index]
         let cells = table.rows.compactMap { $0.indices.contains(index) ? $0[index] : nil }
         let look = [NSAttributedString.Key.font: NSFont.systemFont(ofSize: NSFont.systemFontSize)]
         let width = { (text: String) in ceil((text as NSString).size(withAttributes: look).width) }
         let longest = cells.sorted { $0.text.count > $1.text.count }.prefix(MEASURED)
         var needed = width(column.title) + CELL_SPACE

         for cell in longest
         {
            let swatch = cell.swatch == nil ? 0 : width(SWATCH)

            switch cell.input ?? column.input
            {
               case .fixed, .text:
                  needed = max(needed, width(cell.text) + swatch + CELL_SPACE)

               case .check:
                  needed = max(needed, BOX_SPACE)

               case .choice(let options):
                  let widest = (options.sorted { $0.count > $1.count }.prefix(MEASURED) + [cell.text]).map(width).max()
                  needed = max(needed, (widest ?? 0) + CHOICE_SPACE)
            }
         }

         if let picture = cells.compactMap(\.image?.w).max()
         {
            needed = max(needed, needed + CGFloat(picture) + PICTURE_GAP)
         }

         return ColumnWidths.Column(needed: Double(needed), wanted: column.width)
      }

      /// Gives the columns their widths in the space there is now.
      func fit_columns()
      {
         guard let view, let scroller = view.enclosingScrollView, fits_columns,
               let last = view.tableColumns.indices.last, columns.count == view.tableColumns.count,
               scroller.contentSize.width > 0 else
         {
            return
         }

         let was_filling = is_filling
         is_filling = true

         // The places of the columns are those of the last time until the table sets itself out again.
         view.tile()

         // What the table adds to its columns: the gaps between them and its own margins.
         let added = view.rect(ofColumn: last).maxX + view.rect(ofColumn: 0).minX -
                     view.tableColumns.map(\.width).reduce(0, +)
         let space = Double(scroller.contentSize.width - added)

         // Whole points: a part of one too many would bring a scroll bar.
         var widths = ColumnWidths.widths(of: columns, in: space).map { $0.rounded(.down) }
         let free = (space - widths.reduce(0, +)).rounded(.down)

         if free > 0, table?.click == nil
         {
            widths[last] += free
         }

         for (column, width) in zip(view.tableColumns, widths) where column.width != CGFloat(width)
         {
            column.width = CGFloat(width)
         }

         view.tile()
         take_back_excess(view, of: free > 0 ? last : widths.indices.max { widths[$0] < widths[$1] } ?? last,
                          in: scroller)
         is_filling = was_filling
      }

      /// Makes a column narrower when the table came out a few points wider than its space: the scroll bar it would
      /// bring shows nothing. A table that is much too wide needs its scroll bar.
      private func take_back_excess(_ view: NSTableView, of index: Int, in scroller: NSScrollView)
      {
         let excess = (view.frame.width - scroller.contentSize.width).rounded(.up)
         let column = view.tableColumns[index]

         if excess > 0, excess <= Coordinator.MOST_EXCESS, column.width - excess >= CGFloat(ColumnWidths.LEAST)
         {
            column.width -= excess
            view.tile()
         }
      }

      func tableViewColumnDidResize(_ notification: Notification)
      {
         // The table also resizes its last column itself, with the window.
         if !is_filling, view?.headerView?.resizedColumn ?? -1 >= 0
         {
            fits_columns = false
         }
      }

      private static func same(_ a: DataTable, _ b: DataTable) -> Bool
      {
         return a.rows.count == b.rows.count &&
            zip(a.columns, b.columns).allSatisfy { choices($0) == choices($1) } &&
            zip(a.rows, b.rows).allSatisfy {
               $0.count == $1.count && zip($0, $1).allSatisfy { $0 == $1 }
            }
      }

      private static func choices(_ column: DataTable.Column) -> [String]
      {
         if case .choice(let options) = column.input
         {
            return options
         }

         return []
      }

      // -- what the user does ----------------------------------------------------------------------------------------

      @objc func activate_row(_ sender: Any?) { activate(view?.clickedRow) }

      @objc func click_cell(_ sender: Any?)
      {
         if let view
         {
            click(view.clickedRow, view.clickedColumn, .left)
         }
      }

      fileprivate func click(_ row: Int, _ column: Int, _ button: PixelPicture.MouseButton)
      {
         if let table, table.rows.indices.contains(row), table.rows[row].indices.contains(column)
         {
            table.click?(row, column, button)
         }
      }

      func activate_selected() { activate(view?.selectedRow) }

      private func activate(_ row: Int?)
      {
         if let row, let table, table.rows.indices.contains(row)
         {
            table.activate(row)
         }
      }

      func tableView(_ tableView: NSTableView, didClick tableColumn: NSTableColumn)
      {
         if let column = tableView.tableColumns.firstIndex(of: tableColumn)
         {
            table?.click_title?(column)
         }
      }

      func tableViewSelectionDidChange(_ notification: Notification)
      {
         guard !is_filling, let view, let table else
         {
            return
         }

         if let pick = table.pick
         {
            pick(Set(view.selectedRowIndexes))
         }
         else if view.selectedRow >= 0
         {
            table.select(view.selectedRow)
         }
      }

      @objc private func enter_text(_ sender: NSTextField)
      {
         if let (row, column, old) = place(of: sender), sender.stringValue != old
         {
            let typed = sender.stringValue

            // A change that is refused leaves the old text; one that is taken comes back with the next update.
            sender.stringValue = old
            table?.commit(row, column, typed)
         }
      }

      @objc private func pick_choice(_ sender: NSPopUpButton)
      {
         if let (row, column, old) = place(of: sender), let picked = sender.titleOfSelectedItem, picked != old
         {
            sender.selectItem(withTitle: old)
            table?.commit(row, column, picked)
         }
      }

      @objc private func click_box(_ sender: NSButton)
      {
         if let (row, column, old) = place(of: sender)
         {
            sender.state = old == DataTable.TICKED ? .on : .off
            table?.commit(row, column, old == DataTable.TICKED ? DataTable.CLEARED : DataTable.TICKED)
         }
      }

      /// The row and column of a cell's control, and the text it stands for.
      private func place(of control: NSView) -> (row: Int, column: Int, text: String)?
      {
         guard let view, let table else
         {
            return nil
         }

         let (row, column) = (view.row(for: control), view.column(for: control))

         guard table.rows.indices.contains(row), table.rows[row].indices.contains(column) else
         {
            return nil
         }

         return (row, column, table.rows[row][column].text)
      }

      /// A cell's text after a dot of its color.
      private static func swatched(_ cell: DataTable.Cell, _ swatch: Color8) -> NSAttributedString
      {
         let shown = NSMutableAttributedString(string: SWATCH, attributes: [.foregroundColor: swatch.shown])
         shown.append(NSAttributedString(string: cell.text, attributes: [.foregroundColor: cell.style.color]))
         return shown
      }

      // -- its actions, in the Mac layout ---------------------------------------------------------------------------

      /// Runs the action of a key for the chosen rows; says whether there is one.
      func run(_ role: ActionRole) -> Bool
      {
         guard let action = table?.actions.first(where: { $0.role == role }) else
         {
            return false
         }

         action.is_enabled ? action.click() : NSSound.beep()
         return true
      }

      /// The menu of a right click, which also chooses the row; rows that are chosen together stay so.
      func menu(at row: Int) -> NSMenu?
      {
         guard let view, let table, !table.actions.isEmpty else
         {
            return nil
         }

         let is_on_row = table.rows.indices.contains(row)

         if is_on_row, !view.selectedRowIndexes.contains(row)
         {
            view.selectRowIndexes(IndexSet(integer: row), byExtendingSelection: false)
         }

         return RowActions.menu(table.actions, is_on_row: is_on_row)
         { [weak self] label in
            RowActions.run(label) { [weak self] in
               self?.table.flatMap { !is_on_row || $0.selected == row || $0.picked.contains(row) ? $0.actions : nil }
            }
         }
      }

      // -- dragging rows ---------------------------------------------------------------------------------------------

      func tableView(_ tableView: NSTableView, pasteboardWriterForRow row: Int) -> NSPasteboardWriting?
      {
         guard table?.reorder != nil else
         {
            return nil
         }

         let item = NSPasteboardItem()
         item.setString(String(row), forType: Coordinator.ROW_TYPE)
         return item
      }

      func tableView(_ tableView: NSTableView, validateDrop info: NSDraggingInfo, proposedRow row: Int,
                     proposedDropOperation operation: NSTableView.DropOperation) -> NSDragOperation
      {
         // Only this table's own rows, and only between two of them.
         let is_own = info.draggingSource as? NSTableView === tableView
         return table?.reorder != nil && is_own && operation == .above ? .move : []
      }

      func tableView(_ tableView: NSTableView, acceptDrop info: NSDraggingInfo, row: Int,
                     dropOperation: NSTableView.DropOperation) -> Bool
      {
         guard let reorder = table?.reorder,
               let from = info.draggingPasteboard.string(forType: Coordinator.ROW_TYPE).flatMap({ Int($0) }) else
         {
            return false
         }

         // The place counts without the dragged row.
         let to = from < row ? row - 1 : row

         if to != from
         {
            reorder(from, to)
         }

         return to != from
      }

      // -- what the view asks ----------------------------------------------------------------------------------------

      func numberOfRows(in tableView: NSTableView) -> Int { table?.rows.count ?? 0 }

      func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView?
      {
         return control(tableColumn, row).map { TableCell($0.0, shade: $0.1) }
      }

      /// A cell's control and the color behind it.
      private func control(_ tableColumn: NSTableColumn?, _ row: Int) -> (NSView, NSColor?)?
      {
         guard let table, let column = tableColumn.flatMap({ Int($0.identifier.rawValue) }),
               table.rows.indices.contains(row), table.rows[row].indices.contains(column) else
         {
            return nil
         }

         let cell = table.rows[row][column]

         switch cell.input ?? table.columns[column].input
         {
            case .fixed where cell.image != nil:
               return (picture(cell), nil)

            case .fixed:
               let text = NSTextField(labelWithString: cell.text)
               text.textColor = cell.style.color

               if let swatch = cell.swatch
               {
                  text.attributedStringValue = Coordinator.swatched(cell, swatch)
               }

               text.lineBreakMode = .byTruncatingTail
               text.toolTip = cell.tip ?? cell.text
               put_shade(of: cell, on: text)

               if table.click != nil
               {
                  text.alignment = .center
               }

               return (text, cell.shade?.shown)

            case .text:
               let box = NSTextField(string: cell.text)
               box.textColor = cell.style.color
               box.isBordered = false
               box.drawsBackground = false
               box.isEditable = cell.is_enabled
               box.toolTip = cell.tip
               put_shade(of: cell, on: box)
               box.lineBreakMode = .byTruncatingTail
               box.target = self
               box.action = #selector(enter_text)
               box.cell?.sendsActionOnEndEditing = true
               box.setAccessibilityLabel(table.columns[column].title)
               return (box, cell.shade?.shown)

            case .check:
               guard !cell.text.isEmpty else
               {
                  return nil
               }

               let box = NSButton(checkboxWithTitle: "", target: self, action: #selector(click_box))
               box.state = cell.text == DataTable.TICKED ? .on : .off
               box.isEnabled = cell.is_enabled
               box.toolTip = cell.tip
               box.setAccessibilityLabel(table.columns[column].title)
               return (box, cell.shade?.shown)

            case .choice(let options):
               let box = NSPopUpButton(frame: .zero, pullsDown: false)
               box.isEnabled = cell.is_enabled
               box.toolTip = cell.tip

               // A value that is none of the choices is shown all the same.
               box.addItems(withTitles: options.contains(cell.text) ? options : [cell.text] + options)
               box.selectItem(withTitle: cell.text)
               box.isBordered = false
               box.target = self
               box.action = #selector(pick_choice)
               box.setAccessibilityLabel(table.columns[column].title)
               return (box, cell.shade?.shown)
         }
      }
   }
}

// Cells with a color or a picture.
extension DataTableHost.Coordinator
{
   private static let PICTURE_GAP: CGFloat = 6

   /// The colors behind cells are light, so the text on them is black in the dark appearance too.
   fileprivate func put_shade(of cell: DataTable.Cell, on field: NSTextField)
   {
      if cell.shade != nil
      {
         field.textColor = .black
      }
   }

   /// A cell's picture with its text behind it.
   fileprivate func picture(_ cell: DataTable.Cell) -> NSView
   {
      let text = NSTextField(labelWithString: cell.text)
      text.textColor = cell.style.color
      text.lineBreakMode = .byTruncatingTail
      let picture = PictureView()
      picture.show(PixelPicture(cell.image ?? PixelImage(w: 1, h: 1)))
      let row = NSStackView(views: [picture, text])
      row.orientation = .horizontal

      // The text gives way, not the picture.
      picture.setContentCompressionResistancePriority(.required, for: .horizontal)
      picture.setContentHuggingPriority(.required, for: .horizontal)
      text.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
      row.spacing = DataTableHost.Coordinator.PICTURE_GAP
      row.toolTip = cell.text
      return row
   }
}

/// A cell's control, in the middle of its height and as wide as the cell, on the cell's color.
final class TableCell: NSView
{
   /// A drop-down list that is smaller than this leaves out a short name.
   private static let LEAST_CHOICE: CGFloat = 48

   private let shade: NSColor?

   init(_ control: NSView, shade: NSColor? = nil)
   {
      self.shade = shade
      super.init(frame: .zero)
      control.translatesAutoresizingMaskIntoConstraints = false
      control.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)

      // A drop-down list keeps its arrows beside its text.
      let end = control is NSPopUpButton ? control.trailingAnchor.constraint(lessThanOrEqualTo: trailingAnchor)
                                         : control.trailingAnchor.constraint(equalTo: trailingAnchor)

      // It gives way while the cell has no width yet.
      end.priority = .defaultHigh
      addSubview(control)

      if control is NSPopUpButton
      {
         let least = control.widthAnchor.constraint(greaterThanOrEqualToConstant: TableCell.LEAST_CHOICE)
         least.priority = .defaultHigh
         least.isActive = true
      }

      NSLayoutConstraint.activate([control.leadingAnchor.constraint(equalTo: leadingAnchor),
                                   end,
                                   control.centerYAnchor.constraint(equalTo: centerYAnchor)])
   }

   @available(*, unavailable)
   required init?(coder: NSCoder) { fatalError("made in code only") }

   override func draw(_ dirty: NSRect)
   {
      if let shade
      {
         shade.setFill()
         bounds.fill()
      }
   }
}

/// A scroll view that tells when its size changes.
final class ResizingScroller: NSScrollView
{
   var on_resize: () -> Void = {}

   /// A scroll bar that comes or goes changes the size again while the contents are fitted to it.
   private static let PASSES = 3

   private var shown = NSSize.zero

   override func layout()
   {
      super.layout()

      for _ in 0..<ResizingScroller.PASSES where contentSize != shown
      {
         shown = contentSize
         on_resize()
      }
   }

   /// A scroll bar can also come or go between two layouts.
   override func tile()
   {
      super.tile()

      if contentSize != shown
      {
         needsLayout = true
      }
   }
}

/// A table view that tells when Enter or the key of an action is pressed and which cell is clicked with the right
/// button, and has a menu for each row.
final class KeyedTableView: NSTableView
{
   var on_enter: () -> Void = {}
   var on_right_click: (_ row: Int, _ column: Int) -> Void = { _, _ in }

   /// Runs the action of a key; says whether there is one.
   var on_role: (ActionRole) -> Bool = { _ in false }
   var make_menu: (_ row: Int) -> NSMenu? = { _ in nil }

   override func rightMouseDown(with event: NSEvent)
   {
      let place = convert(event.locationInWindow, from: nil)
      on_right_click(row(at: place), column(at: place))

      if let menu = make_menu(row(at: place))
      {
         NSMenu.popUpContextMenu(menu, with: event, for: self)
      }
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
