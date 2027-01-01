/// A value edited as JSON: what is typed is put into the document with Apply, once it can be read.
final class JsonEditor
{
   private static let APPLY = "Apply"

   /// What was typed and isn't applied yet, or nil.
   private var draft: String?
   private var problem: String?

   /// Forgets what isn't applied.
   func drop() { (draft, problem) = (nil, nil) }

   private func apply(_ take: (Json) -> Void)
   {
      guard let draft else
      {
         return
      }

      do
      {
         let value = try JsonText.parse(draft)
         drop()
         take(value)
      }
      catch
      {
         problem = words(for: error)
      }
   }

   /// The editor.
   /// - Parameters:
   ///   - note: why it can't be changed; nil: it can.
   ///   - refresh: shows the panel again.
   ///   - apply: takes the value.
   func node(_ value: Json, key: String, note: String? = nil, refresh: @escaping () -> Void,
             apply take: @escaping (Json) -> Void) -> Node
   {
      var field = CodeField(text: note == nil ? draft ?? JsonText.format(value) : JsonText.format(value),
                            color: { _ in [] })
      { [weak self] in
         self?.draft = $0
         self?.problem = nil
         refresh()
      }
      field.is_read_only = note != nil

      let state = note ?? problem ?? (draft == nil ? "" : "Not applied yet.")
      let button = Node.button(JsonEditor.APPLY) { [weak self] in
         self?.apply(take)
         refresh()
      }

      return .column(Node(.code(field)).with(key: key, fills: true),
                     .row(button.with(key: "\(key) apply", enabled: note == nil && draft != nil),
                          .label(state, problem == nil || note != nil ? .muted : .error))).with(fills: true)
   }
}
