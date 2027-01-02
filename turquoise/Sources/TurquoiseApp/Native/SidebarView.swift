import SwiftUI
import TurquoiseCore

/// The sidebar: every page of the Studio with its parts, and a search for them.
struct SidebarView: View
{
   private static let PART_INDENT: CGFloat = 26
   private static let MARK: CGFloat = 7
   private static let OPEN_ANGLE = 90.0

   /// The system's symbol for each page.
   private static let SYMBOLS = ["world": "map", "assets": "photo.on.rectangle", "scripts": "scroll",
                                 "battle": "bolt.shield", "bestiary": "pawprint", "audio": "music.note",
                                 "project": "hammer", "plugins": "puzzlepiece.extension"]
   private static let OTHER_SYMBOL = "doc"

   @ObservedObject var model: StudioModel

   /// Ends what is being typed, before another page comes to the front.
   let end_typing: () -> Void

   @State private var search = ""

   /// The pages whose parts are listed.
   @State private var open: Set<String> = []

   var body: some View
   {
      let rows = model.studio.navigation(open: open, search: search)
      let front = model.studio.page.id

      VStack(spacing: 0)
      {
         SearchField(text: $search) { go(to: rows.first { $0.kind == .part } ?? rows.first) }
            .padding(.horizontal, Spacing.MEDIUM)
            .padding(.bottom, Spacing.SMALL)

         ScrollViewReader { scroller in
            List(selection: selection(rows))
            {
               ForEach(rows) { row in
                  line(row).tag(row.id)
               }
            }
            .listStyle(.sidebar)
            .lineLimit(1)
            .onAppear { show(shown(rows), scroller) }
            .onChange(of: shown(rows)) { show($0, scroller) }
         }
      }
      .onAppear { open.insert(front) }
      .onChange(of: front) { open.insert($0) }
   }

   @ViewBuilder
   private func line(_ row: NavigationRow) -> some View
   {
      switch row.kind
      {
         case .page(let is_open):
            HStack(spacing: Spacing.SMALL)
            {
               Label(row.title, systemImage: SidebarView.SYMBOLS[row.id] ?? SidebarView.OTHER_SYMBOL)
               Spacer(minLength: 0)

               if row.is_changed
               {
                  Circle().fill(Color.secondary).frame(width: SidebarView.MARK, height: SidebarView.MARK)
                     .help("Has changes that are not saved").accessibilityLabel("Edited")
               }

               if let is_open, search.isEmpty
               {
                  fold_button(row, is_open)
               }
            }

         case .group:
            Text(row.title).font(.caption).foregroundColor(.secondary).padding(.leading, SidebarView.PART_INDENT)

         case .part:
            Text(row.title).help(row.title).padding(.leading, SidebarView.PART_INDENT)
      }
   }

   private func fold_button(_ row: NavigationRow, _ is_open: Bool) -> some View
   {
      return Button
      {
         if is_open
         {
            open.remove(row.id)
         }
         else
         {
            open.insert(row.id)
         }
      }
      label:
      {
         Image(systemName: "chevron.right")
            .rotationEffect(.degrees(is_open ? SidebarView.OPEN_ANGLE : 0))
            .foregroundColor(.secondary)
      }
      .buttonStyle(.borderless)
      .accessibilityLabel(is_open ? "Hide the parts of \(row.title)" : "Show the parts of \(row.title)")
   }

   /// The row of the place in front: its part, or its page where the part isn't listed.
   private func selection(_ rows: [NavigationRow]) -> Binding<String?>
   {
      return Binding { shown(rows) } set: { id in go(to: rows.first { $0.id == id }) }
   }

   private func shown(_ rows: [NavigationRow]) -> String?
   {
      let place = model.studio.place
      let row = rows.first { $0.place == place } ?? rows.first { $0.place == Place(place.page) }
      return model.studio.is_at_start ? nil : row?.id
   }

   /// Scrolls a row into view, as far as it isn't there: the way back can lead to a part far down.
   private func show(_ row: String?, _ scroller: ScrollViewProxy)
   {
      if let row
      {
         // Later: the list has to know the rows of a page that has just been opened.
         DispatchQueue.main.async { scroller.scrollTo(row) }
      }
   }

   private func go(to row: NavigationRow?)
   {
      if let place = row?.place
      {
         end_typing()
         model.studio.go_to(place)
      }
   }
}

/// The system's search field. Enter goes to what was found first.
private struct SearchField: NSViewRepresentable
{
   @Binding var text: String
   let find: () -> Void

   func makeCoordinator() -> Coordinator { Coordinator(self) }

   func makeNSView(context: Context) -> NSSearchField
   {
      let field = NSSearchField()
      field.placeholderString = "Search"
      field.delegate = context.coordinator
      return field
   }

   func updateNSView(_ field: NSSearchField, context: Context)
   {
      context.coordinator.view = self

      if field.stringValue != text
      {
         field.stringValue = text
      }
   }

   @MainActor
   final class Coordinator: NSObject, NSSearchFieldDelegate
   {
      var view: SearchField

      init(_ view: SearchField)
      {
         self.view = view
      }

      func controlTextDidChange(_ notification: Notification)
      {
         if let field = notification.object as? NSSearchField
         {
            view.text = field.stringValue
         }
      }

      func control(_ control: NSControl, textView: NSTextView, doCommandBy command: Selector) -> Bool
      {
         guard command == #selector(NSResponder.insertNewline) else
         {
            return false
         }

         view.find()
         view.text = ""
         return true
      }
   }
}
