/// An expression in a source editor: it stays as it is typed until it is applied, so that it can be checked first.
final class TypedExpression
{
   private static let HEIGHT = 44.0

   /// The applied text it was typed over, and what was typed.
   private var base: String?
   private var typed: String?

   /// What it shows over the text the data has: a text typed over another one is forgotten.
   func text(over applied: String) -> String { (base == applied ? typed : nil) ?? applied }

   /// Takes a text as if it was typed.
   func type(_ text: String, over applied: String) { (base, typed) = (applied, text) }

   /// Forgets what was typed.
   func drop() { (base, typed) = (nil, nil) }

   /// The editor.
   /// - Parameters:
   ///   - names: what the expression may name, for its colors and completions; nil colors nothing.
   ///   - words: what it completes besides.
   func field(_ key: String, _ applied: String, placeholder: String = "", names: ExpressionNames? = nil,
              words: [String] = [], is_enabled: Bool = true) -> Node
   {
      let color = { (text: String) in names.map { TypedExpression.colors(text, $0) } ?? [] }
      var code = CodeField(text: text(over: applied), color: color) { [weak self] in self?.type($0, over: applied) }
      let known = words + (names?.completion_words ?? [])
      code.placeholder = placeholder
      code.is_read_only = !is_enabled
      code.complete = { TypedExpression.completions($0, known) }
      return Node(.code(code)).with(key: key, tip: names.map { _ in ExpressionNames.PRECEDENCE_TEXT },
                                    enabled: is_enabled, fills: true, height: TypedExpression.HEIGHT)
   }

   /// The words with the one before the cursor in them.
   private static func completions(_ before: String, _ words: [String]) -> [String]
   {
      let begun = String(before.reversed().prefix { $0.isLetter || $0.isNumber || $0 == "_" || $0 == "." }.reversed())
      return begun.isEmpty ? words : words.filter { $0.lowercased().contains(begun.lowercased()) }
   }

   private static func colors(_ text: String, _ names: ExpressionNames) -> [CodeField.Span]
   {
      let scalars = Array(text.unicodeScalars)

      // The spans count characters, a text view counts UTF-16 units.
      let width = { (range: Range<Int>) in scalars[range].reduce(0) { $0 + UTF16.width($1) } }

      return ExpressionNames.spans(text, names).compactMap { span in
         look(of: span.kind).map { CodeField.Span(width(0..<span.start), width(span.start..<span.end), $0) }
      }
   }

   private static func look(of kind: ExpressionNames.Kind) -> CodeField.SpanKind?
   {
      switch kind
      {
         case .number:
            return .number

         case .input, .species_field:
            return .reference

         case .constant:
            return .type

         case .function, .bit_operator:
            return .keyword

         case .unknown, .invalid:
            return .problem

         case .operator:
            return nil
      }
   }
}
