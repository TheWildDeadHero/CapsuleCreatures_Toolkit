import SwiftUI

/// Controls beside each other at the width they need; what has no room goes on in the next line. Those that stretch
/// share what is left of their line.
struct FlowRow: Layout
{
   /// Least width of a control that stretches, unless it needs less.
   private static let SMALLEST: CGFloat = 140

   let gap: CGFloat

   /// Whether each control stretches.
   let stretches: [Bool]

   private struct Line
   {
      var items: [Int] = []
      var widths: [CGFloat] = []
      var height: CGFloat = 0
   }

   func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize
   {
      let lines = lines(of: subviews, in: proposal.width)
      let used = lines.map { $0.widths.reduce(0, +) + gap * CGFloat($0.items.count - 1) }.max() ?? 0
      let height = lines.map(\.height).reduce(0, +) + gap * CGFloat(max(lines.count - 1, 0))

      // One that stretches takes any width it is offered.
      let width = stretches.contains(true) ? max(used, proposal.width ?? 0) : used
      return CGSize(width: width, height: height)
   }

   func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ())
   {
      var top = bounds.minY

      for line in lines(of: subviews, in: bounds.width)
      {
         var left = bounds.minX

         for (index, width) in zip(line.items, line.widths)
         {
            subviews[index].place(at: CGPoint(x: left, y: top + line.height / 2), anchor: .leading,
                                  proposal: ProposedViewSize(width: width, height: nil))
            left += width + gap
         }

         top += line.height + gap
      }
   }

   /// Divides the controls over lines. Without a width, or with an endless one, they are all in one.
   private func lines(of subviews: Subviews, in offered: CGFloat?) -> [Line]
   {
      let space = offered ?? .infinity
      var lines: [Line] = []
      var line = Line()
      var used: CGFloat = 0

      for index in subviews.indices
      {
         let ideal = subviews[index].sizeThatFits(.unspecified).width
         let is_shrunk = does_stretch(index) && space.isFinite
         let width = min(is_shrunk ? min(ideal, FlowRow.SMALLEST) : ideal, space)

         if !line.items.isEmpty, used + gap + width > space
         {
            lines.append(finished(line, subviews, space))
            (line, used) = (Line(), 0)
         }

         used += width + (line.items.isEmpty ? 0 : gap)
         line.items.append(index)
         line.widths.append(width)
      }

      return line.items.isEmpty ? lines : lines + [finished(line, subviews, space)]
   }

   private func does_stretch(_ index: Int) -> Bool { stretches.indices.contains(index) && stretches[index] }

   /// A line with its free space given to those that stretch, and with its height.
   private func finished(_ line: Line, _ subviews: Subviews, _ space: CGFloat) -> Line
   {
      var made = line
      let stretching = line.items.indices.filter { does_stretch(line.items[$0]) }
      let free = space - line.widths.reduce(0, +) - gap * CGFloat(line.items.count - 1)

      if free.isFinite, free > 0
      {
         stretching.forEach { made.widths[$0] += free / CGFloat(stretching.count) }
      }

      made.height = zip(made.items, made.widths).map { index, width in
         subviews[index].sizeThatFits(ProposedViewSize(width: width, height: nil)).height
      }
      .max() ?? 0
      return made
   }
}
