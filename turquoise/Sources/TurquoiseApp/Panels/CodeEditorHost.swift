import SwiftUI
import TurquoiseCore

/// An editor for source text: line numbers, colors, marked problems and completion.
struct CodeEditorHost: NSViewRepresentable
{
   let code: CodeField
   let wishes: DoneWishes

   typealias Coordinator = CodeCoordinator

   func makeCoordinator() -> CodeCoordinator { CodeCoordinator() }

   func makeNSView(context: Context) -> NSScrollView
   {
      let scroller = CodeScroller()
      scroller.borderType = .bezelBorder

      let view = CodeTextView.make()
      view.delegate = context.coordinator
      scroller.documentView = view

      if code.is_line
      {
         view.is_line = true
         view.on_focus = { [weak coordinator = context.coordinator] in coordinator?.focus() }
         view.on_enter = { [weak coordinator = context.coordinator] in coordinator?.finish() }
      }
      else
      {
         scroller.hasVerticalScroller = true
         scroller.hasHorizontalScroller = true
         scroller.verticalRulerView = LineNumbers(view, in: scroller)
         scroller.hasVerticalRuler = true
         scroller.rulersVisible = true
      }

      context.coordinator.view = view
      return scroller
   }

   func updateNSView(_ scroller: NSScrollView, context: Context) { context.coordinator.show(code, wishes) }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSScrollView, context: Context) -> CGSize?
   {
      return proposal.replacingUnspecifiedDimensions(by: Spacing.LIST)
   }
}

/// A scroll view that starts at the left end of the lines. Newer systems let the text begin below the line numbers, so
/// that place is not zero.
@MainActor
final class CodeScroller: NSScrollView
{
   private var is_placed = false

   override func layout()
   {
      super.layout()

      guard !is_placed, contentView.bounds.width > 0 else
      {
         return
      }

      is_placed = true
      var shown = contentView.bounds
      shown.origin.x = -shown.width
      contentView.scroll(to: contentView.constrainBoundsRect(shown).origin)
      reflectScrolledClipView(contentView)
   }
}

/// Keeps the text view and the panel's code field the same.
@MainActor
final class CodeCoordinator: NSObject, NSTextViewDelegate
{
   /// Letters of a word after which the completion list opens by itself.
   private static let LETTERS_BEFORE_COMPLETION = 2

   weak var view: CodeTextView?

   private var code: CodeField?

   /// Whether the text is being changed by the program, not by the user.
   private var is_filling = false

   /// Whether the completion list is about to open or open: it changes the text itself.
   private var is_completing = false

   /// Whether the last change added a letter at the cursor.
   private var has_typed_letter = false

   func show(_ next: CodeField, _ wishes: DoneWishes)
   {
      guard let view else
      {
         return
      }

      let has_new_marks = code?.marks != next.marks
      code = next
      view.isEditable = !next.is_read_only
      view.marks = next.marks
      view.find_help = next.help
      view.placeholder = next.is_read_only ? "" : next.placeholder

      let shown = next.is_read_only && next.text.isEmpty ? next.placeholder : next.text

      // Text an input method is still composing is not in the panel yet.
      if !view.hasMarkedText(), !(view.string as NSString).isEqual(to: shown)
      {
         let cursor = min(view.selectedRange().location, (shown as NSString).length)
         is_filling = true
         view.string = shown
         view.setSelectedRange(NSRange(location: cursor, length: 0))
         is_filling = false
         recolor()
      }
      else if has_new_marks
      {
         recolor()
      }

      fulfil(next, wishes, in: view)
   }

   /// Does the page's one-time wishes: showing a place, putting in a text.
   private func fulfil(_ code: CodeField, _ wishes: DoneWishes, in view: CodeTextView)
   {
      let target = code.target
      let insertion = code.insertion
      let is_new_target = target != nil && target?.number != wishes.target
      let is_new_insertion = insertion != nil && insertion?.number != wishes.insertion
      wishes.target = target?.number ?? 0
      wishes.insertion = insertion?.number ?? 0

      guard is_new_target || is_new_insertion else
      {
         return
      }

      // Later: the view may not be in the window yet, and a change of text must not run inside SwiftUI's update.
      DispatchQueue.main.async
      { [weak view] in
         guard let view else
         {
            return
         }

         if let target, is_new_target
         {
            view.go_to(line: target.line, column: target.column, flashes: target.takes_focus)
         }

         if let insertion, is_new_insertion
         {
            view.insertText(insertion.text, replacementRange: view.selectedRange())
         }

         if is_new_insertion || target?.takes_focus == true
         {
            view.window?.makeFirstResponder(view)
         }
      }
   }

   private func recolor()
   {
      if let view, let code
      {
         view.show_colors(code.is_read_only ? [] : code.color(view.string))
      }
   }

   // -- what the user does -------------------------------------------------------------------------------------------

   func textView(_ textView: NSTextView, shouldChangeTextIn range: NSRange, replacementString text: String?) -> Bool
   {
      has_typed_letter = range.length == 0 && text?.count == 1 && text?.first.map(CodeTextView.is_word_part) == true
      return true
   }

   func focus() { code?.focus() }
   func finish() { code?.finish() }

   func textDidEndEditing(_ notification: Notification)
   {
      if view?.is_line == true
      {
         finish()
      }
   }

   func textDidChange(_ notification: Notification)
   {
      guard !is_filling, let view else
      {
         return
      }

      recolor()
      view.enclosingScrollView?.verticalRulerView?.needsDisplay = true
      code?.commit(view.string)

      if has_typed_letter, !is_completing, view.rangeForUserCompletion.length >= CodeCoordinator.LETTERS_BEFORE_COMPLETION
      {
         is_completing = true

         // Later: the text system is still busy with the key.
         DispatchQueue.main.async
         { [weak self] in
            self?.view?.complete(nil)
            self?.is_completing = false
         }
      }
   }

   func textView(_ textView: NSTextView, completions words: [String], forPartialWordRange range: NSRange,
                 indexOfSelectedItem index: UnsafeMutablePointer<Int>?) -> [String]
   {
      // Nothing is chosen yet, so typing on doesn't take a word that wasn't meant.
      index?.pointee = -1
      return code?.complete((textView.string as NSString).substring(to: NSMaxRange(range))) ?? []
   }
}

/// The text view of source text.
@MainActor
final class CodeTextView: NSTextView
{
   private static let INDENT = "    "
   private static let MARGIN = NSSize(width: 4, height: 4)

   /// Colors and marks are put on this much text at once at most; a longer source stays plain.
   private static let MOST_COLORED = 1_000_000

   var marks: [CodeField.Mark] = []
   var find_help: (String, String) -> String? = { _, _ in nil }

   /// Whether it is a field of one line: Enter and Tab leave it.
   var is_line = false
   var on_focus: () -> Void = {}
   var on_enter: () -> Void = {}

   /// Shown in muted letters while there is no text.
   var placeholder = ""
   {
      didSet { needsDisplay = true }
   }

   static var code_font: NSFont { .monospacedSystemFont(ofSize: NSFont.systemFontSize, weight: .regular) }

   static func make() -> CodeTextView
   {
      // The older text system: line numbers and colors use its layout manager.
      let view = CodeTextView(usingTextLayoutManager: false)
      let unlimited = CGFloat.greatestFiniteMagnitude
      view.font = code_font
      view.textColor = .textColor
      view.isRichText = false
      view.importsGraphics = false
      view.usesFindBar = true
      view.isIncrementalSearchingEnabled = true
      view.textContainerInset = MARGIN

      // The page has one undo history for the whole of the scripts.
      view.allowsUndo = false

      // Source text stays as typed.
      view.isAutomaticQuoteSubstitutionEnabled = false
      view.isAutomaticDashSubstitutionEnabled = false
      view.isAutomaticTextReplacementEnabled = false
      view.isAutomaticSpellingCorrectionEnabled = false
      view.isContinuousSpellCheckingEnabled = false
      view.isGrammarCheckingEnabled = false
      view.isAutomaticLinkDetectionEnabled = false

      // Long lines run on to the right instead of wrapping.
      view.isVerticallyResizable = true
      view.isHorizontallyResizable = true
      view.maxSize = NSSize(width: unlimited, height: unlimited)
      view.textContainer?.widthTracksTextView = false
      view.textContainer?.size = NSSize(width: unlimited, height: unlimited)
      view.autoresizingMask = [.width]
      return view
   }

   static func is_word_part(_ character: Character) -> Bool
   {
      return character == "_" || character.isLetter || character.isNumber
   }

   // -- places -------------------------------------------------------------------------------------------------------

   /// The place of a line and column, both counted from 1, inside the text.
   private func place(line: Int, column: Int) -> Int
   {
      let text = string as NSString
      var start = 0

      for _ in 1..<max(line, 1) where start < text.length
      {
         start = NSMaxRange(text.lineRange(for: NSRange(location: start, length: 0)))
      }

      return min(start + max(column, 1) - 1, text.length)
   }

   /// - Parameter flashes: whether the line is pointed out.
   func go_to(line: Int, column: Int, flashes: Bool)
   {
      let range = NSRange(location: place(line: line, column: column), length: 0)
      setSelectedRange(range)
      scrollRangeToVisible(range)

      if flashes
      {
         showFindIndicator(for: (string as NSString).lineRange(for: range))
      }
   }

   /// The word at a place, or an empty range there.
   private func word(at place: Int) -> NSRange
   {
      let text = string as NSString
      let is_part = { (at: Int) in
         UnicodeScalar(text.character(at: at)).map { CodeTextView.is_word_part(Character($0)) } == true
      }
      var (start, end) = (place, place)

      while start > 0, is_part(start - 1)
      {
         start -= 1
      }

      while end < text.length, is_part(end)
      {
         end += 1
      }

      return NSRange(location: start, length: end - start)
   }

   // -- colors and marks ---------------------------------------------------------------------------------------------

   func show_colors(_ spans: [CodeField.Span])
   {
      let length = (string as NSString).length

      guard let layoutManager, length <= CodeTextView.MOST_COLORED else
      {
         return
      }

      let everything = NSRange(location: 0, length: length)

      for name in [NSAttributedString.Key.foregroundColor, .underlineStyle, .underlineColor]
      {
         layoutManager.removeTemporaryAttribute(name, forCharacterRange: everything)
      }

      for span in spans where span.start + span.length <= length
      {
         layoutManager.addTemporaryAttribute(.foregroundColor, value: span.kind.color,
                                             forCharacterRange: NSRange(location: span.start, length: span.length))
      }

      for mark in marks
      {
         let style = NSUnderlineStyle.thick.rawValue | NSUnderlineStyle.patternDot.rawValue
         layoutManager.addTemporaryAttributes([.underlineStyle: style,
                                               .underlineColor: mark.is_error ? NSColor.systemRed : .systemOrange],
                                              forCharacterRange: range(of: mark))
      }

      enclosingScrollView?.verticalRulerView?.needsDisplay = true
   }

   /// What a mark underlines: the word it is at, or else one character.
   private func range(of mark: CodeField.Mark) -> NSRange
   {
      let start = place(line: mark.line, column: mark.column)
      let found = word(at: start)
      let length = (string as NSString).length
      return found.length > 0 ? found : NSRange(location: min(start, max(length - 1, 0)), length: min(1, length))
   }

   // -- mouse and keys -----------------------------------------------------------------------------------------------

   /// Shows the problem, or the help, of the word under the pointer.
   override func mouseMoved(with event: NSEvent)
   {
      super.mouseMoved(with: event)
      let place = characterIndexForInsertion(at: convert(event.locationInWindow, from: nil))
      let messages = marks.filter { NSLocationInRange(place, range(of: $0)) }.map(\.message)

      if !messages.isEmpty
      {
         toolTip = messages.joined(separator: "\n")
         return
      }

      let found = word(at: place)
      let text = string as NSString
      toolTip = found.length == 0 ? nil : find_help(text.substring(to: found.location), text.substring(with: found))
   }

   override func insertTab(_ sender: Any?)
   {
      if is_line
      {
         window?.selectNextKeyView(self)
      }
      else
      {
         insertText(CodeTextView.INDENT, replacementRange: selectedRange())
      }
   }

   override func becomeFirstResponder() -> Bool
   {
      let is_taken = super.becomeFirstResponder()

      if is_taken
      {
         on_focus()
      }

      return is_taken
   }

   override func draw(_ dirtyRect: NSRect)
   {
      super.draw(dirtyRect)

      if string.isEmpty, !placeholder.isEmpty
      {
         let inset = textContainerInset.width + (textContainer?.lineFragmentPadding ?? 0)
         let look: [NSAttributedString.Key: Any] = [.font: CodeTextView.code_font,
                                                    .foregroundColor: NSColor.placeholderTextColor]
         NSAttributedString(string: placeholder, attributes: look)
            .draw(at: NSPoint(x: inset, y: textContainerInset.height))
      }
   }

   /// A new line starts as far in as the last one, and one step further after an opening brace.
   override func insertNewline(_ sender: Any?)
   {
      if is_line
      {
         on_enter()
         return
      }

      let text = string as NSString
      let cursor = selectedRange().location
      let line = text.lineRange(for: NSRange(location: cursor, length: 0))
      let before = text.substring(with: NSRange(location: line.location, length: cursor - line.location))
      let indent = String(before.prefix { $0 == " " || $0 == "\t" })
      let is_block = before.trimmingCharacters(in: .whitespaces).hasSuffix("{")
      insertText("\n" + indent + (is_block ? CodeTextView.INDENT : ""), replacementRange: selectedRange())
   }

   override var rangeForUserCompletion: NSRange
   {
      let cursor = selectedRange().location
      let found = word(at: cursor)
      return NSRange(location: found.location, length: cursor - found.location)
   }
}

/// The line numbers beside a text view.
@MainActor
final class LineNumbers: NSRulerView
{
   private static let WIDTH: CGFloat = 44
   private static let GAP: CGFloat = 6

   init(_ view: NSTextView, in scroller: NSScrollView)
   {
      super.init(scrollView: scroller, orientation: .verticalRuler)
      clientView = view
      ruleThickness = LineNumbers.WIDTH
      clipsToBounds = true
   }

   @available(*, unavailable)
   required init(coder: NSCoder) { fatalError("made in code only") }

   override func drawHashMarksAndLabels(in rect: NSRect)
   {
      guard let view = clientView as? NSTextView, let layout = view.layoutManager, let container = view.textContainer else
      {
         return
      }

      let text = view.string as NSString
      let look: [NSAttributedString.Key: Any] = [.font: CodeTextView.code_font, .foregroundColor: NSColor.tertiaryLabelColor]
      let shown = layout.characterRange(forGlyphRange: layout.glyphRange(forBoundingRect: view.visibleRect, in: container),
                                        actualGlyphRange: nil)
      var line = 1
      var start = 0

      // Counts the lines above the shown part, then numbers those in it.
      while start <= text.length
      {
         let range = text.lineRange(for: NSRange(location: start, length: 0))

         if start > NSMaxRange(shown)
         {
            return
         }

         if NSMaxRange(range) >= shown.location
         {
            let top = LineNumbers.top(of: start, in: layout, length: text.length) + view.textContainerInset.height
            let label = NSAttributedString(string: String(line), attributes: look)
            let x = bounds.width - label.size().width - LineNumbers.GAP
            label.draw(at: NSPoint(x: x, y: convert(NSPoint(x: 0, y: top), from: view).y))
         }

         let ends_text = NSMaxRange(range) >= text.length

         // A text that ends with a line break has one more, empty line.
         if ends_text && (start == text.length || layout.extraLineFragmentRect.isEmpty)
         {
            return
         }

         start = NSMaxRange(range)
         line += 1
      }
   }

   /// Where a line starts from the top of the text.
   private static func top(of place: Int, in layout: NSLayoutManager, length: Int) -> CGFloat
   {
      if place >= length
      {
         return layout.extraLineFragmentRect.minY
      }

      return layout.lineFragmentRect(forGlyphAt: layout.glyphIndexForCharacter(at: place), effectiveRange: nil).minY
   }
}
