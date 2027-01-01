// The form for the picked row.
extension BlockEditor
{
   private static let CONDITION = LogicTree.Field(name: "when", kind: .optional_expression)
   private static let RANGE_WIDTH = 140.0

   /// The fields of the picked row: a handler's condition, or what a statement is made of.
   private var form_fields: [LogicTree.Field]
   {
      guard let node, let picked else
      {
         return []
      }

      switch picked.kind
      {
         case .handler:
            return [BlockEditor.CONDITION]

         case .statement:
            return LogicTree.fields(of: node)

         default:
            return []
      }
   }

   var expression_fields: [LogicTree.Field]
   {
      return form_fields.filter { [.expression, .optional_expression, .expressions].contains($0.kind) }
   }

   private var heading: String
   {
      guard let node, let picked else
      {
         return picked == nil ? "Picked: nothing" : "Block"
      }

      switch picked.kind
      {
         case .handler:
            return "Handler: \(LogicOwners.text(ofHandler: node))"

         case .statement:
            return "Statement: \(node.text("stmt") ?? "")"

         default:
            return "Comment"
      }
   }

   var form: Node
   {
      guard let node else
      {
         let hint = picked == nil ? "Pick a row to edit it here." : "A block holds statements."
         return .group(heading, .label(hint, .muted))
      }

      let items = form_fields.map { field in
         control(field, (try? LogicTree.text(of: field, in: node)) ?? "").with(enabled: is_editable)
      }
      return .group(heading, items.isEmpty ? .label("Nothing to set.", .muted) : .column(items))
   }

   private func control(_ field: LogicTree.Field, _ text: String) -> Node
   {
      let take = { [weak self] (given: String) -> Void in
         if given != text
         {
            _ = self?.set(field, given)
         }
      }

      switch field.kind
      {
         case .flag:
            return .check(field.name, !text.isEmpty) { take($0 ? "1" : "") }

         case .expression, .optional_expression, .expressions:
            return expression(field, text)

         case .choice(let words):
            return .choice(field.name, words.contains(text) ? words : words + [text], text, take)

         case .entry(let list, _):
            return .text(field.name, text, names: surroundings?.lists[list] ?? [], take)

         case .subject, .side, .optional_subject:
            // A loop's or a local battler can be typed in.
            return .text(field.name, text, names: LogicLanguage.BATTLER_SUBJECTS, take)

         case .number, .name:
            return .text(field.name, text, take)
      }
   }

   private func expression(_ field: LogicTree.Field, _ text: String) -> Node
   {
      let key = Key.field(field.name)
      let shown = fields.text(key) ?? text
      let found = shown.trimmed.isEmpty ? nil : picked.flatMap { range($0.path + [.string(field.name)], shown) }
      var content = ExpressionFields.Content(value: text) { [weak self] in self?.set(field, $0) ?? false }
      content.is_enabled = is_editable
      content.color = LogicLook.spans

      if let look = surroundings?.look
      {
         content.complete = { DottedWords.completions(after: $0, look.expression_words) }
         content.help = { look.help($1, after: $0) }
      }

      return .row(.label(field.name), fields.node(key, content),
                  .label(found.map { "range \($0.lo)..\($0.hi)" } ?? "range: ?", .muted)
                     .with(key: "range of \(field.name)", width: BlockEditor.RANGE_WIDTH))
   }
}
