import SwiftUI

/// The window's content in the Python editor's layout: the names of the pages, the page shown and the status bar.
struct StudioView: View
{
   private static let START = "start"
   private static let UNSAVED = " *"
   private static let LOG_HEIGHT: CGFloat = 220

   @ObservedObject var model: StudioModel

   private let build_wishes = DoneWishes()

   var body: some View
   {
      let page = model.studio.page

      VStack(spacing: 0)
      {
         if model.studio.front === page
         {
            bar
            Divider()
         }

         NodeView(node: model.studio.front.view(), wishes: model.wishes(of: page))
            .id(model.studio.front === page ? page.id : StudioView.START)
            .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading)
            .clipped()
            .padding(.horizontal, Spacing.SMALL)
            .padding(.top, Spacing.SMALL)

         if model.studio.build.is_log_shown
         {
            Divider()
            NodeView(node: model.studio.build.view(), wishes: build_wishes)
               .frame(height: StudioView.LOG_HEIGHT)
               .padding(Spacing.SMALL)
         }

         Divider()

         // A line without text would have no height.
         Text(model.status.isEmpty ? " " : model.status)
            .lineLimit(1)
            .truncationMode(.middle)
            .help(model.status)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Spacing.SMALL)
      }
      .environmentObject(model)
   }

   /// The names of the pages, and the buttons that build the game.
   private var bar: some View
   {
      let page = model.studio.page

      return HStack
      {
         Picker("Page", selection: Binding { page.id } set: { model.studio.show_page($0) })
         {
            ForEach(model.studio.pages, id: \.id) { Text($0.title + ($0.dirty ? StudioView.UNSAVED : "")).tag($0.id) }
         }
         .pickerStyle(.segmented)
         .labelsHidden()
         .fixedSize()
         .help(model.studio.shown_file(of: page))

         Spacer()
         NodeView(node: model.studio.build.bar, wishes: build_wishes).fixedSize()
      }
      .padding(Spacing.SMALL)
   }
}
