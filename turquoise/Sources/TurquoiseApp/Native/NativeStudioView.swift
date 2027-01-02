import SwiftUI
import TurquoiseCore

/// What is beside the sidebar: the part of the page in front, the build's log and the status line.
struct NativeStudioView: View
{
   private static let LOG_HEIGHT: CGFloat = 220
   private static let LEAST_LOG: CGFloat = 80
   private static let LEAST_PAGE: CGFloat = 200
   private static let PAGE = "page"
   private static let LOG = "log"

   @ObservedObject var model: StudioModel
   @ObservedObject var state: ViewState

   private let build_wishes = DoneWishes()

   var body: some View
   {
      let build = model.studio.build
      let front = SplitPane(NativeStudioView.PAGE, least: NativeStudioView.LEAST_PAGE, stretches: true, page)
      let log = SplitPane(NativeStudioView.LOG, wanted: NativeStudioView.LOG_HEIGHT,
                          least: NativeStudioView.LEAST_LOG,
                          NodeView(node: build.view(), wishes: build_wishes).padding(Spacing.MEDIUM))

      VStack(spacing: 0)
      {
         PaneSplit(is_horizontal: false,
                   panes: [front] + (build.is_log_shown ? [log] : []),
                   memory: PaneMemory(settings: state.settings))
         Divider()

         // A line without text would have no height.
         Text(model.status.isEmpty ? " " : model.status)
            .font(.callout)
            .foregroundColor(.secondary)
            .lineLimit(1)
            .truncationMode(.middle)
            .help(model.status)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Spacing.MEDIUM)
            .padding(.vertical, Spacing.TINY)
      }
      .environmentObject(model)
      .environmentObject(state)
      .environment(\.is_mac_layout, true)
   }

   private var page: some View
   {
      let studio = model.studio
      let shell = studio.front_shell
      let wishes = model.wishes(of: studio.page)

      return VStack(spacing: 0)
      {
         if !shell.above.isEmpty
         {
            RemarkBar(nodes: shell.above, wishes: wishes)
            Divider()
         }

         part(shell.content, wishes)
            .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading)
            .clipped()

         if !shell.below.isEmpty
         {
            Divider()
            RemarkBar(nodes: shell.below, wishes: wishes)
         }
      }
   }

   @ViewBuilder
   private func part(_ content: Node, _ wishes: DoneWishes) -> some View
   {
      let (id, title) = (model.studio.front_id, model.studio.front_title)

      switch content.kind
      {
         case .embedded(let panel):
            PanelFrame(panel, id: id, title: title).id(ObjectIdentifier(panel))

         case .map_editor:
            MapPage(is_native: true, shows_side: state.is_inspector_shown)

         default:
            PageFrame(layout: PageArranger.arrange(content, panel: id, title: title), wishes: wishes).id(id)
      }
   }
}

/// A panel as a page, shown again after each change in it.
private struct PanelFrame: View
{
   let panel: Panel
   let id: String
   let title: String

   /// Different each time, as in `PanelView`: the panel is the same object whatever happens in it.
   private let made = DispatchTime.now().uptimeNanoseconds

   @StateObject private var watch: PanelWatch

   init(_ panel: Panel, id: String, title: String)
   {
      self.panel = panel
      self.id = id
      self.title = title
      _watch = StateObject(wrappedValue: PanelWatch(panel))
   }

   var body: some View
   {
      PageFrame(layout: PageArranger.arrange(panel.view(), panel: id, title: title), wishes: watch.wishes)
   }
}
