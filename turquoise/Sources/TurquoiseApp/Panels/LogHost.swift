import SwiftUI
import TurquoiseCore

/// A program's output. New lines are added to what is shown already; the view follows the end while it is in view.
struct LogHost: NSViewRepresentable
{
   private let log: OutputLog

   /// How far the log goes: SwiftUI leaves a view out of an update when nothing in it has changed, and the log is the
   /// same object however long it is.
   private let end: Int
   private let dropped: Int

   init(log: OutputLog)
   {
      self.log = log
      end = log.end
      dropped = log.dropped
   }

   func makeCoordinator() -> Coordinator { Coordinator() }

   func makeNSView(context: Context) -> NSScrollView
   {
      let scroller = NSTextView.scrollableTextView()
      scroller.hasHorizontalScroller = true
      scroller.borderType = .bezelBorder

      if let text = scroller.documentView as? NSTextView
      {
         text.isEditable = false
         text.usesFindBar = true
         text.setAccessibilityLabel("Output")

         // Long lines go on to the right.
         text.isHorizontallyResizable = true
         text.autoresizingMask = [.width, .height]
         text.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
         text.textContainer?.widthTracksTextView = false
         text.textContainer?.containerSize = text.maxSize
      }

      return scroller
   }

   func updateNSView(_ scroller: NSScrollView, context: Context) { context.coordinator.show(log, in: scroller) }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSScrollView, context: Context) -> CGSize?
   {
      return proposal.replacingUnspecifiedDimensions(by: Spacing.LIST)
   }

   @MainActor
   final class Coordinator
   {
      /// Points from the end that still count as being at it.
      private static let NEAR = 24.0

      private weak var log: OutputLog?

      /// The numbers of the first line shown and of the one after the last.
      private var first = 0
      private var end = 0

      /// The lengths of the lines shown.
      private var lengths: [Int] = []

      func show(_ next: OutputLog, in scroller: NSScrollView)
      {
         guard let text = scroller.documentView as? NSTextView, let storage = text.textStorage else
         {
            return
         }

         if next !== log
         {
            storage.setAttributedString(NSAttributedString(string: ""))
            (log, first, end, lengths) = (next, next.dropped, next.dropped, [])
         }

         guard next.end != end || next.dropped != first else
         {
            return
         }

         let is_at_end = text.bounds.maxY - scroller.contentView.bounds.maxY < Coordinator.NEAR
         let gone = min(next.dropped - first, lengths.count)
         let new = next.lines.dropFirst(max(end - next.dropped, 0)).map { $0 + "\n" }
         let look: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedSystemFont(ofSize: NSFont.smallSystemFontSize, weight: .regular),
            .foregroundColor: NSColor.labelColor]

         storage.beginEditing()
         storage.deleteCharacters(in: NSRange(location: 0, length: lengths.prefix(gone).reduce(0, +)))
         storage.append(NSAttributedString(string: new.joined(), attributes: look))
         storage.endEditing()

         lengths = lengths.dropFirst(gone) + new.map { $0.utf16.count }
         (first, end) = (next.dropped, next.end)

         if is_at_end
         {
            text.scrollToEndOfDocument(nil)
         }
      }
   }
}
