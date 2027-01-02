/// How the fields for the ruleset's expressions look and what they complete.
enum FormulaLook
{
   private static let KINDS: [ExpressionNames.Kind: CodeField.SpanKind] = [
      .number: .number, .input: .reference, .species_field: .type, .constant: .type, .function: .keyword,
      .bit_operator: .text, .operator: .comment, .unknown: .problem, .invalid: .problem,
   ]

   private static let PRECEDENCE_TIP =
      "Operators, loosest first: \(ExpressionNames.PRECEDENCE_TEXT)\nThe bit operators & | ^ and the shifts << >> " +
      "bind tighter than the comparisons (a & MASK == 0 reads as (a & MASK) == 0); a shift amount stays within " +
      "0-\(RulesetLanguage.SHIFT_MAX)."

   /// The stretches of an expression to color.
   static func spans(_ text: String, _ names: ExpressionNames?) -> [CodeField.Span]
   {
      // The pieces count Unicode scalars, an editor UTF-16 units.
      let places = text.unicodeScalars.reduce(into: [0]) { $0.append($0.last! + UTF16.width($1)) }

      return ExpressionNames.spans(text, names).map { span in
         let start = places[span.start]
         return CodeField.Span(start, places[span.end] - start, KINDS[span.kind] ?? .comment)
      }
   }

   static func tip(_ text: String, _ names: ExpressionNames?) -> String
   {
      let unknown = names?.unknown_names(text) ?? []
      return PRECEDENCE_TIP + (unknown.isEmpty ? "" : "\nUnknown here: \(unknown.joined(separator: ", "))")
   }

   /// A field for an expression.
   /// - Parameter names: what its place may name, or nil to check no names.
   static func node(_ fields: ExpressionFields, _ key: String, _ value: String, _ names: ExpressionNames?,
                    enabled: Bool = true, take: @escaping (String) -> Bool) -> Node
   {
      var content = ExpressionFields.Content(value: value, take: take)
      content.is_enabled = enabled
      content.tip = tip(fields.text(key) ?? value, names)
      content.color = { spans($0, names) }
      let words = names?.completion_words ?? []
      content.complete = { DottedWords.completions(after: $0, words) }
      return fields.node(key, content)
   }
}
