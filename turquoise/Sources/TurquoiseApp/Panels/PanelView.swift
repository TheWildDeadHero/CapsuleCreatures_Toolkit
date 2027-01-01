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

/// Shows a panel, and shows it again after each change in it.
struct PanelView: View
{
   let panel: Panel

   /// Different each time: SwiftUI leaves a view out of an update when nothing in it has changed, and a panel is the
   /// same object whatever happens in it.
   private let made = DispatchTime.now().uptimeNanoseconds

   @StateObject private var watch: PanelWatch

   init(_ panel: Panel)
   {
      self.panel = panel
      _watch = StateObject(wrappedValue: PanelWatch(panel))
   }

   var body: some View
   {
      NodeView(node: panel.view(), wishes: watch.wishes)
   }
}

/// Shows a node with the system's own control.
struct NodeView: View
{
   private static let SMALLEST_PANE: CGFloat = 120
   private static let SMALLEST_CODE: CGFloat = 200
   private static let CODE_LINE: CGFloat = 26

   /// Height of a list or table that has no size of its own.
   private static let LIST_HEIGHT: CGFloat = 160

   /// More tabs than this become a drop-down list: they would not fit beside each other.
   private static let MOST_TABS = 5

   let node: Node
   let wishes: DoneWishes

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
            VStack(alignment: .leading, spacing: Spacing.SMALL)
            {
               ForEach(Placed.all(items)) { item in
                  part(item.node)
                     .frame(maxWidth: .infinity, maxHeight: item.node.fills ? .infinity : nil, alignment: .topLeading)
               }
            }

         case .row(let items):
            HStack(alignment: .center, spacing: Spacing.SMALL)
            {
               ForEach(Placed.all(items)) { item in
                  part(item.node).frame(maxWidth: item.node.fills ? .infinity : nil, alignment: .leading)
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
            EntryListHost(list: list).frame(minHeight: node.fills ? 0 : smallest(NodeView.LIST_HEIGHT))

         case .table(let table):
            DataTableHost(table: table).frame(minHeight: node.fills ? 0 : smallest(NodeView.LIST_HEIGHT))

         case .log(let log):
            LogHost(log: log).frame(minHeight: node.fills ? 0 : NodeView.LIST_HEIGHT)

         case .picture(let picture):
            PictureHost(picture: picture, tip: node.tip).fixedSize()

         case .gallery(let gallery):
            GalleryHost(gallery: gallery).frame(minHeight: node.fills ? 0 : NodeView.LIST_HEIGHT)

         case .embedded(let panel):
            PanelView(panel).id(ObjectIdentifier(panel))

         case .map_editor:
            MapPage()

         default:
            EmptyView()
      }
   }

   /// The least height of a control, unless the node gives a smaller one.
   private func smallest(_ usual: CGFloat) -> CGFloat { node.height.map { min(CGFloat($0), usual) } ?? usual }

   /// A node inside this one, at its own size if it has one.
   private func part(_ item: Node) -> some View
   {
      return NodeView(node: item, wishes: wishes)
         .frame(width: item.width.map { CGFloat($0) }, height: item.height.map { CGFloat($0) })
   }

   @ViewBuilder
   private func labelled<Content: View>(_ label: String, @ViewBuilder _ content: () -> Content) -> some View
   {
      if label.isEmpty
      {
         content()
      }
      else
      {
         LabeledContent(label, content: content)
      }
   }

   @ViewBuilder
   private func split(_ is_horizontal: Bool, _ panes: [Placed]) -> some View
   {
      if is_horizontal
      {
         HSplitView
         {
            ForEach(panes) { pane in
               NodeView(node: pane.node, wishes: wishes)
                  .frame(minWidth: min(NodeView.SMALLEST_PANE, pane.node.width.map { CGFloat($0) } ?? .infinity),
                         idealWidth: pane.node.width.map { CGFloat($0) }, maxWidth: .infinity, maxHeight: .infinity,
                         alignment: .topLeading)
                  .layoutPriority(pane.node.fills ? 1 : 0)
            }
         }
      }
      else
      {
         VSplitView
         {
            ForEach(panes) { pane in
               NodeView(node: pane.node, wishes: wishes)
                  .frame(maxWidth: .infinity,
                         minHeight: min(NodeView.SMALLEST_PANE, pane.node.height.map { CGFloat($0) } ?? .infinity),
                         idealHeight: pane.node.height.map { CGFloat($0) }, maxHeight: .infinity,
                         alignment: .topLeading)
                  .layoutPriority(pane.node.fills ? 1 : 0)
            }
         }
      }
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
   fileprivate var is_picture: Bool
   {
      if case .picture = kind
      {
         return true
      }

      return false
   }
}

/// A node with what tells it from its siblings: its key, or else its position.
private struct Placed: Identifiable
{
   let id: String
   let node: Node

   static func all(_ nodes: [Node]) -> [Placed]
   {
      return nodes.enumerated().map { Placed(id: $1.key.map { "key \($0)" } ?? "position \($0)", node: $1) }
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
