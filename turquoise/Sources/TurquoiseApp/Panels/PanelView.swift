import SwiftUI
import TurquoiseCore

/// What the code editor has done already of a page's one-time wishes, so an editor made anew doesn't do them again.
@MainActor
final class DoneWishes
{
   var target = 0
   var insertion = 0

   /// Those of the one-line editors, by their keys: a panel may have several.
   private var lines: [String: DoneWishes] = [:]

   func of_line(_ key: String) -> DoneWishes
   {
      let found = lines[key] ?? DoneWishes()
      lines[key] = found
      return found
   }
}

/// Tells SwiftUI that a panel has changed.
@MainActor
final class PanelWatch: ObservableObject
{
   let wishes = DoneWishes()

   init(_ panel: Panel)
   {
      panel.on_change = { [weak self] in self?.objectWillChange.send() }
   }
}

extension EnvironmentValues
{
   private struct MacLayoutKey: EnvironmentKey
   {
      static let defaultValue = false
   }

   /// Whether a view is in the Mac layout, where a list's buttons are below it, in its menu and on keys.
   var is_mac_layout: Bool
   {
      get { self[MacLayoutKey.self] }
      set { self[MacLayoutKey.self] = newValue }
   }
}

/// Shows a panel, and shows it again after each change in it.
struct PanelView: View
{
   let panel: Panel

   /// Different each time: SwiftUI leaves a view out of an update when nothing in it has changed, and a panel is the
   /// same object whatever happens in it.
   private let made = DispatchTime.now().uptimeNanoseconds

   @StateObject private var watch: PanelWatch
   @Environment(\.is_mac_layout) private var is_mac_layout

   init(_ panel: Panel)
   {
      self.panel = panel
      _watch = StateObject(wrappedValue: PanelWatch(panel))
   }

   var body: some View
   {
      let view = panel.view()
      NodeView(node: is_mac_layout ? PageArranger.arrange(inner: view) : view, wishes: watch.wishes)
   }
}

/// Shows a node with the system's own control.
struct NodeView: View
{
   private static let SMALLEST_PANE: CGFloat = 120
   private static let LOWEST_PANE: CGFloat = 80
   private static let SMALLEST_CODE: CGFloat = 200
   private static let CODE_LINE: CGFloat = 26

   /// Height of a list or table that has no size of its own.
   private static let LIST_HEIGHT: CGFloat = 160

   /// Least height of one that takes the free space.
   private static let LOWEST_LIST: CGFloat = 60

   /// The labels of a column's fields are as wide as the widest, but not wider than this.
   private static let WIDEST_LABEL: CGFloat = 180

   /// The first field of a row with more controls than this isn't put below the fields of other rows.
   fileprivate static let ALIGNED_ROW = 6

   /// More tabs than this become a drop-down list: they would not fit beside each other.
   private static let MOST_TABS = 5

   let node: Node
   let wishes: DoneWishes

   /// Width of the field's label, where it is below others; nil: what it needs.
   var label_width: CGFloat?

   var body: some View
   {
      control
         .disabled(!node.is_enabled)
         .help(node.tip ?? "")
   }

   @ViewBuilder
   private var control: some View
   {
      switch node.kind
      {
         case .column(let items):
            let width = NodeView.label_width(of: items)

            VStack(alignment: .leading, spacing: Spacing.SMALL)
            {
               ForEach(Placed.all(items)) { item in
                  part(item.node, label_width: item.node.leading_label == nil ? nil : width)
                     .frame(maxWidth: .infinity, maxHeight: item.node.fills ? .infinity : nil, alignment: .topLeading)
               }
            }

         case .row(let items) where items.allSatisfy(\.is_small):
            FlowRow(gap: Spacing.SMALL, stretches: items.map(\.stretches))
            {
               ForEach(Placed.all(items)) { item in
                  // The first field of a row is below the other fields of its column.
                  part(item.node, label_width: item.is_first ? label_width : nil)
                     .frame(maxWidth: item.node.stretches ? .infinity : nil, alignment: .leading)
               }
            }

         case .row(let items):
            HStack(alignment: .top, spacing: Spacing.SMALL)
            {
               ForEach(Placed.all(items)) { item in
                  part(item.node, label_width: item.is_first ? label_width : nil)
                     .frame(maxWidth: item.node.fills ? .infinity : nil, alignment: .topLeading)
               }
            }

         case .split(let is_horizontal, let panes):
            split(is_horizontal, Placed.all(panes))

         case .scroll(let content):
            // A picture may be wide, such as a song's notes; a form takes the width there is.
            ScrollView(content.is_picture ? [.horizontal, .vertical] : .vertical)
            {
               part(content).frame(maxWidth: .infinity, alignment: .topLeading).padding(Spacing.SMALL)
            }

         case .group(let title, let content):
            GroupBox(title)
            {
               part(content).frame(maxWidth: .infinity, alignment: .topLeading).padding(Spacing.SMALL)
            }

         case .tabs(let tabs):
            tab_view(tabs)

         case .label(let text, let style):
            Text(text)
               .font(style.font)
               .foregroundColor(Color(nsColor: style.color))
               .textSelection(.enabled)
               .fixedSize(horizontal: false, vertical: true)
               .frame(width: label_width, alignment: .leading)

         default:
            field
      }
   }

   @ViewBuilder
   private var field: some View
   {
      switch node.kind
      {
         case .button(let button):
            if button.is_primary
            {
               Button(button.label, action: button.click).buttonStyle(.borderedProminent)
            }
            else
            {
               Button(button.label, action: button.click)
            }

         case .menu_button(let title, let entries):
            Menu(title) { MenuItems(entries: entries) }.fixedSize()

         case .text_field(let entry):
            labelled(entry.label)
            {
               TextEntryHost(label: entry.label, value: entry.value, placeholder: entry.placeholder,
                             is_enabled: node.is_enabled, commit: entry.commit)
            }

         case .number_field(let entry):
            labelled(entry.label) { NumberEntryView(entry: entry, is_enabled: node.is_enabled) }

         case .slider(let entry):
            labelled(entry.label) { NumberSliderView(entry: entry) }

         case .choice(let choice):
            labelled(choice.label) { ChoiceView(choice: choice) }

         case .check(let check):
            Toggle(check.label, isOn: Binding { check.value } set: { check.set($0) }).toggleStyle(.checkbox)

         default:
            large_field
      }
   }

   @ViewBuilder
   private var large_field: some View
   {
      switch node.kind
      {
         case .code(let code):
            if code.is_line
            {
               CodeEditorHost(code: code, wishes: wishes.of_line(node.key ?? "")).frame(height: NodeView.CODE_LINE)
            }
            else
            {
               CodeEditorHost(code: code, wishes: wishes).frame(minHeight: smallest(NodeView.SMALLEST_CODE))
            }

         case .list(let list):
            ActionList(actions: list.actions) { EntryListHost(list: list) }
               .frame(minHeight: node.fills ? NodeView.LOWEST_LIST : smallest(NodeView.LIST_HEIGHT))

         case .table(let table):
            ActionList(actions: table.actions) { DataTableHost(table: table) }
               .frame(minHeight: node.fills ? NodeView.LOWEST_LIST : smallest(NodeView.LIST_HEIGHT))

         case .log(let log):
            LogHost(log: log).frame(minHeight: node.fills ? 0 : NodeView.LIST_HEIGHT)

         case .picture(let picture):
            PictureHost(picture: picture, tip: node.tip).fixedSize()

         case .gallery(let gallery):
            GalleryHost(gallery: gallery).frame(minHeight: node.fills ? 0 : NodeView.LIST_HEIGHT)

         case .embedded(let panel):
            PanelView(panel).id(ObjectIdentifier(panel))

         case .map_editor:
            MapPage(is_native: false, shows_side: true)

         default:
            EmptyView()
      }
   }

   /// The least height of a control, unless the node gives a smaller one.
   private func smallest(_ usual: CGFloat) -> CGFloat { node.height.map { min(CGFloat($0), usual) } ?? usual }

   /// A node inside this one, at its own size if it has one. A field for a number has no less than it needs, and a
   /// drop-down list has room for a name behind its label.
   private func part(_ item: Node, label_width: CGFloat? = nil) -> some View
   {
      let height = item.height.map { CGFloat($0) }
      var width = item.width.map { CGFloat($0) }

      if let wanted = width, case .choice(let choice) = item.kind, !choice.label.isEmpty, !item.is_label_hidden
      {
         width = max(wanted, (label_width ?? NodeView.width(of: choice.label)) + ChoiceView.NAME_WIDTH)
      }

      return NodeView(node: item, wishes: wishes, label_width: label_width)
         .frame(minWidth: item.is_number ? width : nil, alignment: .topLeading)
         .frame(width: item.is_number ? nil : width, height: height, alignment: .topLeading)
   }

   /// The width that puts the fields of a column below each other; nil with less than two labels.
   private static func label_width(of items: [Node]) -> CGFloat?
   {
      let widths = items.compactMap(\.leading_label).map(width)
      return widths.count > 1 ? widths.max().map { min($0 + 1, WIDEST_LABEL) } : nil
   }

   private static func width(of text: String) -> CGFloat
   {
      let look = [NSAttributedString.Key.font: NSFont.systemFont(ofSize: NSFont.systemFontSize)]
      return ceil((text as NSString).size(withAttributes: look).width)
   }

   @ViewBuilder
   private func labelled<Content: View>(_ label: String, @ViewBuilder _ content: () -> Content) -> some View
   {
      if label.isEmpty || node.is_label_hidden
      {
         content()
      }
      else
      {
         LabeledContent(content: content)
         {
            Text(label).fixedSize(horizontal: false, vertical: true).frame(width: label_width, alignment: .leading)
         }
      }
   }

   private func split(_ is_horizontal: Bool, _ panes: [Placed]) -> some View
   {
      return PaneSplit(is_horizontal: is_horizontal, panes: panes.map { pane in
         SplitPane(pane.id, wanted: (is_horizontal ? pane.node.width : pane.node.height).map { CGFloat($0) },
                   least: is_horizontal ? NodeView.SMALLEST_PANE : NodeView.LOWEST_PANE, stretches: pane.node.fills,
                   NodeView(node: pane.node, wishes: wishes))
      })
   }

   private func tab_view(_ tabs: Tabs) -> some View
   {
      let selection = Binding { tabs.selected } set: { tabs.select($0) }

      return VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         if tabs.tabs.count > NodeView.MOST_TABS
         {
            Picker("", selection: selection) { tab_names(tabs) }.labelsHidden().fixedSize()
         }
         else
         {
            Picker("", selection: selection) { tab_names(tabs) }.pickerStyle(.segmented).labelsHidden().fixedSize()
         }

         ForEach(Placed.all([tabs.content])) { item in
            part(item.node).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
         }
      }
      .padding(Spacing.SMALL)
   }

   private func tab_names(_ tabs: Tabs) -> some View
   {
      return ForEach(tabs.tabs, id: \.id) { Text($0.title).tag($0.id) }
   }
}

extension Node
{
   fileprivate var is_number: Bool
   {
      if case .number_field = kind
      {
         return true
      }

      return false
   }

   fileprivate var is_picture: Bool
   {
      if case .picture = kind
      {
         return true
      }

      return false
   }

   /// Whether it is a control of a line's height, or a picture: a row of such may go on in the next line.
   fileprivate var is_small: Bool
   {
      switch kind
      {
         case .label, .button, .menu_button, .text_field, .number_field, .slider, .choice, .check, .picture:
            return height == nil

         case .row(let items):
            return height == nil && items.allSatisfy(\.is_small)

         case .code(let code):
            return code.is_line

         default:
            return false
      }
   }

   /// Whether it takes the free space of its line. Fields for text do so unless they have a width.
   fileprivate var stretches: Bool
   {
      switch kind
      {
         case .text_field, .slider, .code:
            return fills || width == nil

         default:
            return fills
      }
   }

   /// The label a line starts with, where it is a field's; nil for other lines.
   fileprivate var leading_label: String?
   {
      guard !is_label_hidden else
      {
         return nil
      }

      switch kind
      {
         case .text_field(let entry) where !entry.label.isEmpty:
            return entry.label

         case .number_field(let entry) where !entry.label.isEmpty:
            return entry.label

         case .slider(let entry) where !entry.label.isEmpty:
            return entry.label

         case .choice(let choice) where !choice.label.isEmpty:
            return choice.label

         case .row(let items):
            // A long row goes on in the next lines, where nothing would be below its first field.
            return items.count > NodeView.ALIGNED_ROW ? nil : items.first?.leading_label ?? list_label(items)

         default:
            return nil
      }
   }
}

/// The label of a row that is a label and a list beside it.
private func list_label(_ items: [Node]) -> String?
{
   if items.count == 2, case .label(let text, _) = items[0].kind, case .list = items[1].kind
   {
      return text
   }

   return nil
}

/// A node with what tells it from its siblings: its key, or else its position.
private struct Placed: Identifiable
{
   let id: String
   let node: Node
   let is_first: Bool

   static func all(_ nodes: [Node]) -> [Placed]
   {
      return nodes.enumerated().map
      {
         Placed(id: $1.key.map { "key \($0)" } ?? "position \($0)", node: $1, is_first: $0 == 0)
      }
   }
}

/// The entries of a drop-down menu.
private struct MenuItems: View
{
   let entries: [MenuEntry]

   var body: some View
   {
      ForEach(Array(entries.enumerated()), id: \.offset) { _, entry in
         if !entry.entries.isEmpty
         {
            Menu(entry.label) { MenuItems(entries: entry.entries) }.disabled(!entry.is_enabled)
         }
         else if let click = entry.click
         {
            Button(action: click)
            {
               if entry.is_ticked
               {
                  Label(entry.label, systemImage: "checkmark")
               }
               else
               {
                  Text(entry.label)
               }
            }
            .disabled(!entry.is_enabled)
         }
         else
         {
            Divider()
         }
      }
   }
}

/// A drop-down list; nothing is shown as chosen when nothing is.
private struct ChoiceView: View
{
   private static let NONE = -1

   /// Width of a list without entries, or with short ones.
   private static let LEAST_WIDTH: CGFloat = 80

   /// What one with a width of its own has behind its label, with the gap between them.
   static let NAME_WIDTH: CGFloat = 150

   let choice: Choice

   var body: some View
   {
      Picker(choice.label, selection: Binding { choice.selected ?? ChoiceView.NONE } set: { choose($0) })
      {
         if choice.selected == nil
         {
            Text("").tag(ChoiceView.NONE)
         }

         ForEach(Array(choice.options.enumerated()), id: \.offset) { Text($1).tag($0) }
      }
      .labelsHidden()
      .frame(minWidth: ChoiceView.LEAST_WIDTH, alignment: .leading)
   }

   private func choose(_ index: Int)
   {
      if index != ChoiceView.NONE, index != choice.selected
      {
         choice.select(index)
      }
   }
}

/// A whole number set with a slider.
private struct NumberSliderView: View
{
   let entry: NumberEntry

   var body: some View
   {
      let (low, high) = (Double(entry.range.lowerBound), Double(entry.range.upperBound))

      // A slider can't have an empty range.
      Slider(value: Binding { Double(entry.value) } set: { set(Int($0.rounded())) }, in: low...max(low + 1, high))
         .disabled(low == high)
   }

   private func set(_ number: Int)
   {
      if number != entry.value, entry.range.contains(number)
      {
         entry.commit(number)
      }
   }
}

/// A whole number with a text box and arrows.
private struct NumberEntryView: View
{
   private static let BOX_WIDTH: CGFloat = 72

   let entry: NumberEntry
   let is_enabled: Bool

   var body: some View
   {
      HStack(spacing: 0)
      {
         TextEntryHost(label: entry.label, value: String(entry.value), placeholder: "", is_enabled: is_enabled)
         { typed in
            // What is not a number is dropped: the box shows the value again.
            if let number = Int(typed.trimmingCharacters(in: .whitespaces))
            {
               set(number)
            }
         }
         .frame(width: NumberEntryView.BOX_WIDTH)

         Stepper(entry.label, value: Binding { entry.value } set: { set($0) }, in: entry.range).labelsHidden()
      }
   }

   private func set(_ number: Int)
   {
      let wanted = min(max(number, entry.range.lowerBound), entry.range.upperBound)

      if wanted != entry.value
      {
         entry.commit(wanted)
      }
   }
}
