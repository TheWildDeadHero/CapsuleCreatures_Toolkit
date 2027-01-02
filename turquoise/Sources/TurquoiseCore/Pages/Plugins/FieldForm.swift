import Foundation

/// A form for a block of a plugin's data: a control for each field, by its kind.
struct FieldForm
{
   /// Stands for no reference.
   private static let NONE = "(none)"
   private static let DECIMALS = 1000.0

   /// The names a reference to a kind of record can have.
   let names: (String) -> [String]

   /// Called with a field's key and its new value.
   let change: (String, Json) -> Void

   func view(_ block: ConnectorField, _ values: JsonObject, refuse: @escaping (String) -> Void) -> Node
   {
      guard !block.fields.isEmpty else
      {
         return .column(.label("The plugin's data here has no fields: being there is all it says.", .muted))
      }

      return .column(block.fields.map { key, field in
         let title = field.title.isEmpty ? key : field.title
         let control = control(title, field, values[key], { change(key, $0) }, refuse)
         return field.tip.isEmpty ? control : control.with(tip: field.tip)
      })
   }

   /// What a record would start with, before it has the plugin's data.
   static func preview(_ block: ConnectorField, _ values: JsonObject) -> Node
   {
      let lines = block.fields.map { key, field in
         "\(field.title.isEmpty ? key : field.title): \(values.has(key) ? values[key].words : "")"
      }
      return .label(lines.joined(separator: "\n"), .muted)
   }

   private func control(_ title: String, _ field: ConnectorField, _ value: Json, _ set: @escaping (Json) -> Void,
                        _ refuse: @escaping (String) -> Void) -> Node
   {
      switch field.kind
      {
         case .integer:
            let (low, high) = (field.minimum.integer ?? .min, field.maximum.integer ?? .max)
            return .number(title, value.integer.map { min(max($0, low), high) } ?? low,
                           low...max(low, high)) { set(.int($0)) }

         case .number:
            return .text(title, JsonText.number_text(value),
                         placeholder: "\(JsonText.number_text(field.minimum)) to " +
                                     "\(JsonText.number_text(field.maximum))")
            { text in
               guard let number = Double(text.trimmed.replacingOccurrences(of: ",", with: ".")), number.isFinite else
               {
                  return refuse("\(title): \(text) is not a number")
               }

               set(FieldForm.rounded(number))
            }

         case .boolean:
            return .check(title, value.is_truthy) { set(.bool($0)) }

         case .choice:
            return .choice(title, field.choices, value.text) { set(.string($0)) }

         case .reference:
            // A name the game does not have yet is allowed; the check says so.
            return .text(title, value.text ?? "", names: [FieldForm.NONE] + names(field.target),
                         placeholder: FieldForm.NONE)
            {
               set($0.isEmpty || $0 == FieldForm.NONE ? .null : .string($0))
            }

         case .text:
            return .text(title, value.text ?? "")
            { text in
               text.unicodeScalars.count > field.limit
                  ? refuse("\(title): at most \(field.limit) characters (\(text.unicodeScalars.count) given)")
                  : set(.string(text))
            }

         case .list, .block, .json:
            return .text(title, JsonText.format_flat(value), placeholder: "JSON")
            { text in
               do
               {
                  set(try JsonText.parse(text.trimmed.isEmpty ? "null" : text))
               }
               catch
               {
                  refuse("\(title): not JSON (\(words(for: error)))")
               }
            }
      }
   }

   /// A number with the decimals the form keeps; a whole one stays whole.
   private static func rounded(_ number: Double) -> Json
   {
      let rounded = (number * DECIMALS).rounded() / DECIMALS
      return Int(exactly: rounded).map(Json.int) ?? .double(rounded)
   }
}
