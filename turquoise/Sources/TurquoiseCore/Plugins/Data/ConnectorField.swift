/// One value of a plugin's data: what it may be, and what a form shows for it. A connector declares its fields in
/// Python and describes them as JSON; this reads the description.
struct ConnectorField
{
   enum Kind: String
   {
      case integer, number, boolean, choice, text, json, list, block
      case reference = "ref"
   }

   /// Stands in a path for every entry of a list.
   static let EVERY_ENTRY = "*"

   let kind: Kind

   /// The value when it is left out, or nil: it must be given.
   let missing: Json?

   /// What a form calls it, and its help.
   let title: String
   let help: String

   /// The range of a number.
   let minimum: Json
   let maximum: Json

   /// The names of a choice.
   let choices: [String]

   /// The most characters of a text, or entries of a list.
   let limit: Int

   /// What a reference names, such as "species".
   let target: String

   /// The field of a list's entries.
   private let entry: [ConnectorField]

   /// The fields of a block, by their keys.
   let fields: [(key: String, field: ConnectorField)]

   init(_ data: JsonObject)
   {
      // A newer kind is edited as JSON.
      kind = data.text("type").flatMap(Kind.init) ?? .json
      missing = data.has("default") ? data["default"] : Json?.none
      title = data.text("title") ?? ""
      help = data.text("help") ?? ""
      minimum = data["minimum"]
      maximum = data["maximum"]
      choices = data.texts("choices")
      limit = data.integer("max_length") ?? data.integer("max_items") ?? .max
      target = data.text("kind") ?? ""
      entry = [data.child("item")].compactMap { $0 }.map(ConnectorField.init)
      fields = (data.child("fields")?.entries).map { $0.compactMap { key, field in
         field.object.map { (key, ConnectorField($0)) }
      } } ?? []
   }

   /// A value for a form's tip, with the help.
   var tip: String
   {
      let shown = missing.map { " (default: \(JsonText.format_flat($0)))" } ?? ""
      return (help + shown).trimmed
   }

   private static func number(_ value: Json) -> Double?
   {
      switch value
      {
         case .int(let number):
            return Double(number)

         case .big(let digits):
            return Double(digits)

         case .double(let number):
            return number.isNaN ? nil : number

         default:
            return nil
      }
   }

   private func check_range(_ value: Json, _ place: String) -> [String]
   {
      let (low, high) = (ConnectorField.number(minimum), ConnectorField.number(maximum))

      guard let number = ConnectorField.number(value), let low, let high, low <= number, number <= high else
      {
         return ["\(place): \(JsonText.number_text(value)) is outside \(JsonText.number_text(minimum)).." +
                 JsonText.number_text(maximum)]
      }

      return []
   }

   /// What is wrong with a value, as the build says it.
   func check(_ value: Json, _ place: String) -> [String]
   {
      func needed(_ what: String) -> [String] { ["\(place): \(what) is needed, not \(JsonText.repr(value))"] }

      switch kind
      {
         case .integer:
            switch value
            {
               case .int, .big:
                  return check_range(value, place)

               default:
                  return needed("a whole number")
            }

         case .number:
            return ConnectorField.number(value) == nil ? needed("a number") : check_range(value, place)

         case .boolean:
            return value.flag == nil ? needed("true or false") : []

         case .choice:
            return value.text.map(choices.contains) == true ? [] : needed("one of \(choices.joined(separator: ", "))")

         case .text:
            guard let text = value.text else
            {
               return needed("text")
            }

            let length = text.unicodeScalars.count
            return length > limit ? ["\(place): at most \(limit) characters (\(length) given)"] : []

         case .json:
            return []

         case .reference:
            let is_left_out = value.is_null && missing?.is_null == true
            return is_left_out || value.text?.isEmpty == false ? [] : needed("the name of a \(target)")

         case .list:
            return check_list(value, place)

         case .block:
            return check_block(value, place)
      }
   }

   private func check_list(_ value: Json, _ place: String) -> [String]
   {
      guard let entries = value.array?.items else
      {
         return ["\(place): a list is needed, not \(JsonText.repr(value))"]
      }

      guard entries.count <= limit else
      {
         return ["\(place): at most \(limit) entries (\(entries.count) given)"]
      }

      return entries.enumerated().flatMap { n, item in entry.flatMap { $0.check(item, "\(place)[\(n)]") } }
   }

   private func check_block(_ value: Json, _ place: String) -> [String]
   {
      guard let block = value.object else
      {
         return ["\(place): an object is needed, not \(JsonText.repr(value))"]
      }

      let known = fields.map(\.key)
      let unknown = block.keys.filter { !known.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         let has = known.isEmpty ? "none" : known.joined(separator: ", ")
         return ["\(place): unknown key(s) \(unknown.joined(separator: ", ")) (it has \(has))"]
      }

      return fields.flatMap { key, field in
         if block.has(key)
         {
            return field.check(block[key], "\(place).\(key)")
         }

         return field.missing == nil ? ["\(place): \(key) is needed"] : []
      }
   }

   /// A block with the values that are left out filled in. A value that must be given stays out when it is missing.
   func complete(_ block: JsonObject) -> JsonObject
   {
      return JsonObject(fields.compactMap { key, field in
         guard let value = block.has(key) ? block[key] : field.missing?.copy() else
         {
            return nil
         }

         let inner = field.kind == .block ? value.object : nil
         return (key, inner.map { .object(field.complete($0)) } ?? value)
      })
   }

   /// A block to start with: only the values that must be given, where their kind has one to start with. A reference
   /// stays out, so the check asks for it.
   func new_block() -> JsonObject
   {
      return JsonObject(fields.compactMap { key, field in
         guard field.missing == nil, let start = field.start, !start.is_null else
         {
            return nil
         }

         return (key, start)
      })
   }

   private var start: Json?
   {
      switch kind
      {
         case .choice:
            return choices.first.map(Json.string)

         case .integer, .number:
            return minimum

         case .boolean:
            return false

         case .text:
            return ""

         case .list:
            return []

         case .json, .block, .reference:
            return nil
      }
   }

   /// The key paths to the references to a kind of record.
   func references(to kind: String, _ path: [String] = []) -> [[String]]
   {
      switch self.kind
      {
         case .reference:
            return target == kind ? [path] : []

         case .list:
            return entry.flatMap { $0.references(to: kind, path + [ConnectorField.EVERY_ENTRY]) }

         default:
            return fields.flatMap { key, field in field.references(to: kind, path + [key]) }
      }
   }
}
