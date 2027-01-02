import SwiftUI
import TurquoiseCore

/// A part of a split.
struct SplitPane: Identifiable
{
   let id: String
   let size: SplitSizes.Pane
   let content: AnyView

   /// - Parameter wanted: the length it starts with; nil: a part of what the others leave.
   init<Content: View>(_ id: String, wanted: CGFloat? = nil, least: CGFloat, stretches: Bool = false,
                       _ content: Content)
   {
      self.id = id
      self.content = AnyView(content)
      size = SplitSizes.Pane(wanted: wanted.map { Double($0) }, least: Double(least), stretches: stretches)
   }
}

/// Panes beside (or below) each other with lines the user drags. The system's own split view starts its panes at their
/// least lengths; this one starts them at the lengths they want.
struct PaneSplit: View
{
   /// The line between two panes, with the space around it that takes the mouse.
   private static let GAP: CGFloat = 9
   private static let LINE: CGFloat = 1

   let is_horizontal: Bool
   let panes: [SplitPane]

   /// Where the lengths the user gives are kept; nil: they are forgotten with the page.
   var memory: PaneMemory?

   /// The lengths the user gave the panes, by their ids.
   @State private var given: [String: Double] = [:]

   /// The lengths when the drag began.
   @State private var before: [Double] = []

   /// The length of the whole.
   @State private var length: CGFloat = 0

   var body: some View
   {
      SplitLayout(is_horizontal: is_horizontal, gap: PaneSplit.GAP, panes: sizes)
      {
         ForEach(panes) { pane in
            pane.content
               .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading)
               .clipped()
         }

         ForEach(Array(panes.indices.dropLast()), id: \.self) { line($0) }
      }
      .background(GeometryReader { space in
         let shown = is_horizontal ? space.size.width : space.size.height
         Color.clear.onAppear { length = shown }.onChange(of: shown) { length = $0 }
      })
   }

   /// What the panes want now: what the user gave them, or else what they start with.
   private var sizes: [SplitSizes.Pane]
   {
      return panes.map { pane in
         SplitSizes.Pane(wanted: length(of: pane) ?? pane.size.wanted, least: pane.size.least,
                         stretches: pane.size.stretches)
      }
   }

   /// The length the user gave a pane. One that takes what is left has none of its own to remember.
   private func length(of pane: SplitPane) -> Double?
   {
      return given[pane.id] ?? (pane.size.stretches ? nil : memory?.length(of: pane.id))
   }

   private func keep_lengths()
   {
      before = []

      for pane in panes where !pane.size.stretches
      {
         given[pane.id].map { memory?.keep($0, of: pane.id) }
      }
   }

   private func line(_ index: Int) -> some View
   {
      let cursor: NSCursor = is_horizontal ? .resizeLeftRight : .resizeUpDown

      // Global places: the line itself moves during the drag.
      let drag = DragGesture(minimumDistance: 1, coordinateSpace: .global)
         .onChanged { move(index, by: is_horizontal ? $0.translation.width : $0.translation.height) }
         .onEnded { _ in keep_lengths() }

      return Color(nsColor: .separatorColor)
         .frame(width: is_horizontal ? PaneSplit.LINE : nil, height: is_horizontal ? nil : PaneSplit.LINE)
         .frame(maxWidth: .infinity, maxHeight: .infinity)
         .contentShape(Rectangle())
         .onHover { is_over in is_over ? cursor.set() : NSCursor.arrow.set() }
         .gesture(drag)
         .accessibilityHidden(true)
   }

   private func move(_ line: Int, by distance: CGFloat)
   {
      if before.count != panes.count
      {
         let space = length - PaneSplit.GAP * CGFloat(panes.count - 1)
         before = SplitSizes.sizes(of: sizes, in: Double(space))
      }

      // The least lengths are those of the start: a pane that was made small can be made larger again and back.
      let moved = SplitSizes.dragged(before, panes.map(\.size), line: line, by: Double(distance))
      zip(panes, moved).forEach { given[$0.id] = $1 }
   }
}

/// Places the panes of a split, then the lines between them.
private struct SplitLayout: Layout
{
   let is_horizontal: Bool
   let gap: CGFloat
   let panes: [SplitSizes.Pane]

   private var gaps: CGFloat { gap * CGFloat(max(panes.count - 1, 0)) }

   private func size(_ along: CGFloat?, _ across: CGFloat?) -> ProposedViewSize
   {
      return is_horizontal ? ProposedViewSize(width: along, height: across)
                           : ProposedViewSize(width: across, height: along)
   }

   func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize
   {
      let (along, across) = is_horizontal ? (proposal.width, proposal.height) : (proposal.height, proposal.width)
      let shown = subviews.prefix(panes.count)

      // Without an offer: what the panes want, or else what is in them.
      let wanted = zip(panes, shown).map { pane, view -> CGFloat in
         let content = view.sizeThatFits(size(nil, across))
         return pane.wanted.map { CGFloat($0) } ?? (is_horizontal ? content.width : content.height)
      }
      let length = along ?? wanted.reduce(gaps, +)
      let breadth = across ?? zip(wanted, shown).map { wanted, view -> CGFloat in
         let content = view.sizeThatFits(size(wanted, nil))
         return is_horizontal ? content.height : content.width
      }
      .max() ?? 0
      return is_horizontal ? CGSize(width: length, height: breadth) : CGSize(width: breadth, height: length)
   }

   func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ())
   {
      let (length, breadth) = is_horizontal ? (bounds.width, bounds.height) : (bounds.height, bounds.width)
      let sizes = SplitSizes.sizes(of: panes, in: Double(length - gaps)).map { CGFloat($0) }
      var start: CGFloat = 0

      let place = { (index: Int, along: CGFloat) in
         let corner = is_horizontal ? CGPoint(x: bounds.minX + start, y: bounds.minY)
                                    : CGPoint(x: bounds.minX, y: bounds.minY + start)
         subviews[index].place(at: corner, proposal: size(along, breadth))
         start += along
      }

      for index in panes.indices where index < subviews.count
      {
         place(index, sizes[index])

         // The lines come after all the panes.
         if panes.count + index < subviews.count
         {
            place(panes.count + index, gap)
         }
      }
   }
}
