import SwiftUI
import TurquoiseCore

/// A page in the Mac layout: its tools above, what chooses at the left, the inspector at the right, and what was found
/// below.
struct PageFrame: View
{
   private static let SMALLEST_PANE: CGFloat = 160
   private static let SMALLEST_MAIN: CGFloat = 240
   private static let LOWEST_PANE: CGFloat = 80
   private static let MAIN = "main"
   private static let INSPECTOR = "inspector"

   let layout: PageLayout
   let wishes: DoneWishes

   @EnvironmentObject private var state: ViewState

   private var memory: PaneMemory { PaneMemory(settings: state.settings) }

   var body: some View
   {
      VStack(alignment: .leading, spacing: 0)
      {
         if !layout.tools.isEmpty || !layout.help.isEmpty
         {
            tools
            Divider()
         }

         PaneSplit(is_horizontal: true, panes: columns, memory: memory)

         if !layout.foot.isEmpty
         {
            Divider()
            RemarkBar(nodes: layout.foot, wishes: wishes)
         }
      }
   }

   private var tools: some View
   {
      HStack(alignment: .top, spacing: Spacing.SMALL)
      {
         VStack(alignment: .leading, spacing: Spacing.SMALL)
         {
            ForEach(Array(layout.tools.enumerated()), id: \.offset) { NodeView(node: $1, wishes: wishes) }
         }
         .frame(maxWidth: .infinity, alignment: .leading)

         if !layout.help.isEmpty
         {
            HelpButton(text: layout.help)
         }
      }
      .padding(Spacing.MEDIUM)
   }

   private var columns: [SplitPane]
   {
      let start = layout.panes(at: .start).map { pane in
         SplitPane(pane.id, wanted: pane.size.map { CGFloat($0) }, least: PageFrame.SMALLEST_PANE,
                   PaneView(pane: pane, wishes: wishes))
      }
      let end = layout.panes(at: .end)
      let main = SplitPane(PageFrame.MAIN, least: PageFrame.SMALLEST_MAIN, stretches: true, middle)

      guard let first = end.first, state.is_inspector_shown else
      {
         return start + [main]
      }

      return start + [main, SplitPane(first.id, wanted: end.compactMap(\.size).max().map { CGFloat($0) },
                                      least: PageFrame.SMALLEST_PANE, inspector(end))]
   }

   /// The panes at the right, below each other.
   private func inspector(_ panes: [PagePane]) -> some View
   {
      return PaneSplit(is_horizontal: false, panes: panes.map { pane in
         SplitPane("\(PageFrame.INSPECTOR)/\(pane.id)", least: PageFrame.LOWEST_PANE, stretches: true,
                   PaneView(pane: pane, wishes: wishes))
      }, memory: memory)
   }

   /// The page itself, with what was found in it below.
   private var middle: some View
   {
      let main = SplitPane(PageFrame.MAIN, least: PageFrame.LOWEST_PANE, stretches: true,
                           NodeView(node: layout.main, wishes: wishes).padding(Spacing.MEDIUM))
      let found = layout.panes(at: .bottom).map { pane in
         SplitPane(pane.id, wanted: pane.size.map { CGFloat($0) }, least: PageFrame.LOWEST_PANE,
                   PaneView(pane: pane, wishes: wishes))
      }
      return PaneSplit(is_horizontal: false, panes: [main] + found, memory: memory)
   }
}

/// A pane with its title.
private struct PaneView: View
{
   let pane: PagePane
   let wishes: DoneWishes

   var body: some View
   {
      VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         Text(pane.title).font(.headline).lineLimit(1).accessibilityAddTraits(.isHeader)
         NodeView(node: pane.content, wishes: wishes)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
      }
      .padding(Spacing.MEDIUM)
   }
}

/// What a page tells below itself.
struct RemarkBar: View
{
   let nodes: [Node]
   let wishes: DoneWishes

   var body: some View
   {
      VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         ForEach(Array(nodes.enumerated()), id: \.offset) { _, node in
            NodeView(node: node, wishes: wishes).frame(height: node.height.map { CGFloat($0) })
         }
      }
      .frame(maxWidth: .infinity, alignment: .leading)
      .padding(.horizontal, Spacing.MEDIUM)
      .padding(.vertical, Spacing.SMALL)
   }
}

/// The round button with a question mark; it shows what explains the page.
private struct HelpButton: View
{
   private static let WIDTH: CGFloat = 420

   let text: String

   @State private var is_shown = false

   var body: some View
   {
      Button { is_shown.toggle() }
      label:
      {
         Image(systemName: "questionmark.circle")
      }
      .buttonStyle(.borderless)
      .help("What this page is for")
      .accessibilityLabel("Help")
      .popover(isPresented: $is_shown, arrowEdge: .bottom)
      {
         Text(text)
            .textSelection(.enabled)
            .fixedSize(horizontal: false, vertical: true)
            .frame(width: HelpButton.WIDTH, alignment: .leading)
            .padding(Spacing.LARGE)
      }
   }
}
