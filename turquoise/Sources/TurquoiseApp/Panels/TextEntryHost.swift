import SwiftUI

/// A text box whose text counts once the user leaves it or presses Enter. AppKit's own box is used because it tells the
/// end of editing at once, so nothing typed is missing from a save.
struct TextEntryHost: NSViewRepresentable
{
   /// Least width, and the one without an offer.
   private static let SMALLEST: CGFloat = 48
   private static let USUAL: CGFloat = 160

   let label: String
   let value: String
   let placeholder: String
   let is_enabled: Bool
   let commit: (String) -> Void

   func makeCoordinator() -> Coordinator { Coordinator() }

   func makeNSView(context: Context) -> NSTextField
   {
      let box = NSTextField(string: value)
      box.delegate = context.coordinator
      box.lineBreakMode = .byTruncatingTail
      box.cell?.isScrollable = true
      box.setContentHuggingPriority(.defaultLow, for: .horizontal)
      box.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
      return box
   }

   func updateNSView(_ box: NSTextField, context: Context)
   {
      let has_changed = context.coordinator.value != value
      context.coordinator.value = value
      context.coordinator.commit = commit
      box.placeholderString = placeholder
      box.isEnabled = is_enabled
      box.setAccessibilityLabel(label)

      // What is being typed stays, unless the value itself has changed.
      if has_changed || box.currentEditor() == nil, box.stringValue != value
      {
         box.stringValue = value
      }
   }

   /// As wide as offered, and one line high: without this it would take all the height there is.
   func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSTextField, context: Context) -> CGSize?
   {
      return CGSize(width: max(proposal.width ?? TextEntryHost.USUAL, TextEntryHost.SMALLEST),
                    height: nsView.intrinsicContentSize.height)
   }

   @MainActor
   final class Coordinator: NSObject, NSTextFieldDelegate
   {
      var value = ""
      var commit: (String) -> Void = { _ in }

      func controlTextDidEndEditing(_ notification: Notification)
      {
         guard let box = notification.object as? NSTextField, box.stringValue != value else
         {
            return
         }

         let typed = box.stringValue

         // A change that is refused leaves the old value; one that is taken comes back with the next update.
         box.stringValue = value
         commit(typed)
      }
   }
}
