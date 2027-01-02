/// The values of a role of the game's own, typed in to add one or to change the picked one.
final class CustomRoleForm
{
   static let NO_NUMBER = "Default: a whole number"

   private static let NEW_WIDTH = 8
   private static let HEX_PREFIX = "0x"

   private(set) var name = ""
   private(set) var width = NEW_WIDTH
   private(set) var count = 1

   /// Decimal, or hexadecimal with 0x.
   private var default_text = "0"

   /// The role the form was filled from, as it was then.
   private var source: [String] = []

   /// A whole number typed in a cell or the form: null for an empty text, nil when it is none.
   static func number(_ text: String) -> Json?
   {
      let text = text.trimmed

      guard !text.isEmpty else
      {
         return .null
      }

      let is_hexadecimal = text.lowercased().hasPrefix(HEX_PREFIX)
      return (is_hexadecimal ? HexText.read(String(text.dropFirst(HEX_PREFIX.count))) : Int(text)).map(Json.int)
   }

   /// The default, null for the usual 0; nil when the text is no number.
   var default_value: Json? { CustomRoleForm.number(default_text).map { $0 == 0 ? .null : $0 } }

   /// The count as the layout states it: one element is not stated.
   var stated_count: Int? { count == 1 ? nil : count }

   /// Takes a role's values when it is another one than before or has changed; without a role what is typed stays.
   func fill(from row: RecordEdits.Row?)
   {
      guard let row, let name = row.name else
      {
         source = []
         return
      }

      let state = [name] + [row.width, row.count, row.default].map { $0.map(String.init) ?? "" }

      guard state != source else
      {
         return
      }

      source = state
      self.name = name
      width = row.width ?? width
      count = row.count ?? count
      default_text = row.default.map(String.init) ?? "0"
   }

   /// - Parameter changed: called after a value is taken.
   func view(_ changed: @escaping () -> Void) -> Node
   {
      return .column(
         .text("Name", name, placeholder: "lower-case name, e.g. met_level") { [weak self] in
            self?.name = $0
            changed()
         },
         .row(.number("Width (bits)", width, 1...RecordRoleTable.MAX_ROLE_BITS) { [weak self] in
                 self?.width = $0
                 changed()
              },
              .number("Count", count, 1...RecordRoleTable.MAX_CUSTOM_COUNT) { [weak self] in
                 self?.count = $0
                 changed()
              },
              .text("Default", default_text) { [weak self] in
                 self?.default_text = $0
                 changed()
              }.with(tip: "Decimal, or hexadecimal with 0x")))
   }
}
