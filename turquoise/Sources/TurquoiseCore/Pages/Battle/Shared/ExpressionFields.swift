/// A page's one-line expression fields: what is being typed in each until the user leaves it, and which was used last,
/// so a name picked elsewhere can be put into it.
final class ExpressionFields
{
   /// What a field shows and does.
   struct Content
   {
      let value: String
      var is_enabled = true
      var tip: String?
      var placeholder = ""
      var color: (String) -> [CodeField.Span] = { _ in [] }
      var complete: (String) -> [String] = { _ in [] }
      var help: (String, String) -> String? = { _, _ in nil }

      /// Takes the text once the user is done with it; says whether it was taken.
      let take: (String) -> Bool
   }

   /// Called when a text being typed has changed what the page shows, such as its range.
   var on_typed: () -> Void = {}

   private var texts: [String: String] = [:]
   private var contents: [String: Content] = [:]
   private var last: String?
   private var insertion: (field: String, wish: CodeField.Insertion)?
   private var insertions = 0

   /// A field as it is shown.
   func node(_ key: String, _ content: Content) -> Node
   {
      contents[key] = content
      var code = CodeField(text: text(key) ?? content.value, color: content.color) { [weak self] in
         self?.type($0, in: key)
      }
      code.is_line = true
      code.is_read_only = !content.is_enabled
      code.placeholder = content.placeholder
      code.complete = content.complete
      code.help = content.help
      code.insertion = insertion?.field == key ? insertion?.wish : nil
      code.focus = { [weak self] in self?.last = key }
      code.finish = { [weak self] in _ = self?.finish(key) }
      return Node(.code(code)).with(key: key, tip: content.tip, enabled: content.is_enabled, fills: true)
   }

   /// The text being typed in a field, or nil.
   func text(_ key: String) -> String? { texts[key] }

   private func type(_ text: String, in key: String)
   {
      texts[key] = text
      (last, insertion) = (key, nil)
      on_typed()
   }

   /// Puts a text in at the cursor of the field used last, or of another one before any was used.
   func insert(_ text: String, otherwise first: String?)
   {
      guard let key = last.flatMap({ contents[$0] == nil ? nil : $0 }) ?? first, !text.isEmpty else
      {
         return
      }

      insertions += 1
      insertion = (key, CodeField.Insertion(number: insertions, text: text))
      on_typed()
   }

   /// Hands on what was typed in a field. Says whether nothing was refused.
   @discardableResult
   func finish(_ key: String) -> Bool
   {
      guard let text = texts.removeValue(forKey: key)?.trimmed, let content = contents[key],
            text != content.value else
      {
         return true
      }

      return content.take(text)
   }

   /// Hands on what is still being typed. Says whether nothing was refused.
   @discardableResult
   func finish() -> Bool { texts.keys.sorted().map { finish($0) }.allSatisfy { $0 } }

   /// Forgets the fields, as another entry's are shown.
   func clear() { (texts, contents, last, insertion) = ([:], [:], nil, nil) }
}

/// Completion of names with dots, such as "holder.hp": the editor replaces what follows the last dot.
enum DottedWords
{
   /// The words that can go on from the end of a text, each without the part up to the last dot typed.
   static func completions(after text: String, _ words: [String]) -> [String]
   {
      let is_part = { (mark: Character) in
         mark.isASCII && (mark.isLetter || mark.isNumber || mark == "_" || mark == ".")
      }
      let typed = String(text.reversed().prefix(while: is_part).reversed())

      guard let first = typed.first, !first.isNumber, first != "." else
      {
         return []
      }

      let head = typed.lastIndex(of: ".").map { typed.distance(from: typed.startIndex, to: $0) + 1 } ?? 0
      return words.filter { $0.lowercased().hasPrefix(typed.lowercased()) && $0.count > typed.count }
         .map { String($0.dropFirst(head)) }
   }
}
