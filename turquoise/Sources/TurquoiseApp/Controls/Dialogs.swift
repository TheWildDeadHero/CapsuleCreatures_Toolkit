import SwiftUI
import TurquoiseCore

/// The questions the editor asks.
@MainActor
enum Dialogs
{
   private static let FIELD_WIDTH: CGFloat = 280
   private static let ROW_HEIGHT: CGFloat = 24
   private static let LIST_HEIGHT: CGFloat = 220
   private static let COLOR_HEIGHT: CGFloat = 36
   private static let FORM_WIDTH: CGFloat = 360

   /// Shows a message.
   static func tell(_ title: String, _ message: String)
   {
      _ = show(title, message, ["OK"])
   }

   /// Asks whether to go ahead.
   static func confirm(_ title: String, _ question: String, action: String) -> Bool
   {
      return show(title, question, [action, "Cancel"]) == .alertFirstButtonReturn
   }

   /// Asks what to do with unsaved changes.
   static func ask_to_save(_ question: String) -> SaveAnswer
   {
      // macOS gives Cancel the Escape key; "Don't Save" gets the usual Command-D.
      switch show(question, "Changes that are not saved are lost.",
                  ["Save", "Cancel", "Don't Save"])
      {
         case .alertFirstButtonReturn:
            return .save

         case .alertThirdButtonReturn:
            return .discard

         default:
            return .cancel
      }
   }

   /// Asks a question with a button for each answer and one to cancel; nil when cancelled.
   static func ask_which(_ title: String, _ question: String, _ answers: [String]) -> Int?
   {
      let picked = show(title, question, answers + ["Cancel"]).rawValue
                   - NSApplication.ModalResponse.alertFirstButtonReturn.rawValue
      return answers.indices.contains(picked) ? picked : nil
   }

   /// Asks for a name; nil when cancelled or empty.
   static func ask_name(_ title: String, _ label: String, start: String = "") -> String?
   {
      let box = NSTextField(string: start)
      box.frame = NSRect(x: 0, y: 0, width: FIELD_WIDTH, height: ROW_HEIGHT)
      box.setAccessibilityLabel(label)

      guard show(title, label, ["OK", "Cancel"], box, focus: box) == .alertFirstButtonReturn else
      {
         return nil
      }

      let name = box.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
      return name.isEmpty ? nil : name
   }

   /// Shows a form.
   /// - Returns: whether it was accepted.
   static func show_form(_ title: String, _ form: Panel, action: String) -> Bool
   {
      let content = NSHostingView(rootView: PanelView(form).frame(width: FORM_WIDTH))
      content.frame = NSRect(origin: .zero, size: content.fittingSize)
      return show(title, "", [action, "Cancel"], content) == .alertFirstButtonReturn
   }

   /// Asks for one of some choices; nil when cancelled.
   static func ask_choice(_ title: String, _ label: String, _ choices: [String]) -> Int?
   {
      let box = NSPopUpButton(frame: NSRect(x: 0, y: 0, width: FIELD_WIDTH, height: ROW_HEIGHT), pullsDown: false)

      // Items go in one by one: addItems drops equal titles.
      for choice in choices
      {
         box.menu?.addItem(NSMenuItem(title: choice, action: nil, keyEquivalent: ""))
      }

      box.selectItem(at: 0)
      box.setAccessibilityLabel(label)
      return show(title, label, ["OK", "Cancel"], box) == .alertFirstButtonReturn ? box.indexOfSelectedItem : nil
   }

   /// Asks for any number of some names; nil when cancelled.
   static func ask_names(_ title: String, _ label: String, _ names: [String], ticked: [String]) -> [String]?
   {
      let boxes = names.map { name in
         let box = NSButton(checkboxWithTitle: name, target: nil, action: nil)
         box.state = ticked.contains(name) ? .on : .off
         return box
      }

      let content = FlippedView(frame: NSRect(x: 0, y: 0, width: FIELD_WIDTH,
                                              height: CGFloat(boxes.count) * ROW_HEIGHT))

      for (row, box) in boxes.enumerated()
      {
         box.frame = NSRect(x: Spacing.SMALL, y: CGFloat(row) * ROW_HEIGHT, width: FIELD_WIDTH, height: ROW_HEIGHT)
         content.addSubview(box)
      }

      let list = NSScrollView(frame: NSRect(x: 0, y: 0, width: FIELD_WIDTH,
                                            height: min(LIST_HEIGHT, content.frame.height)))
      list.documentView = content
      list.hasVerticalScroller = true
      list.drawsBackground = false

      guard show(title, label, ["OK", "Cancel"], list) == .alertFirstButtonReturn else
      {
         return nil
      }

      return zip(names, boxes).filter { $1.state == .on }.map { $0.0 }
   }

   /// Asks for a color; nil when cancelled.
   static func ask_color(_ title: String, start: NSColor) -> Color8?
   {
      let well = NSColorWell(frame: NSRect(x: 0, y: 0, width: FIELD_WIDTH, height: COLOR_HEIGHT))
      well.color = start
      let panel = NSColorPanel.shared
      panel.worksWhenModal = true
      panel.showsAlpha = false
      let answer = show(title, "Click the color to change it.", ["OK", "Cancel"], well)
      well.deactivate()
      panel.close()

      guard answer == .alertFirstButtonReturn, let color = well.color.usingColorSpace(.sRGB) else
      {
         return nil
      }

      let channel = { (part: CGFloat) in UInt8((min(max(part, 0), 1) * CGFloat(UInt8.max)).rounded()) }
      return Color8(channel(color.redComponent), channel(color.greenComponent), channel(color.blueComponent))
   }

   private static func show(_ title: String, _ message: String, _ buttons: [String], _ content: NSView? = nil,
                            focus: NSView? = nil) -> NSApplication.ModalResponse
   {
      let alert = NSAlert()
      alert.messageText = title
      alert.informativeText = message
      buttons.forEach { alert.addButton(withTitle: $0) }
      alert.accessoryView = content

      if let focus
      {
         alert.layout()
         alert.window.initialFirstResponder = focus
      }

      let answer = alert.runModal()

      // A box still being edited hands over its text now.
      alert.window.makeFirstResponder(nil)
      return answer
   }
}

/// A view whose first row is at the top.
final class FlippedView: NSView
{
   override var isFlipped: Bool { true }
}
