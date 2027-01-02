/// The placeholders and terms a scripts manifest gives the game's field texts.
public struct ScriptPlaceholders
{
   /// Where a placeholder's text comes from, in the engine's order.
   public enum Kind: String, CaseIterable
   {
      case name, variable = "var", term, record

      var number: Int { Kind.allCases.firstIndex(of: self) ?? 0 }

      /// The keys a placeholder of the kind may have besides its own.
      var extra_keys: Set<String> { self == .term ? ["form"] : self == .record ? ["slot"] : [] }
   }

   public struct Binding
   {
      public let name: String
      public let kind: Kind
      public let value: Json
      fileprivate let fields: JsonObject

      var slot: Int { fields.integer("slot") ?? 0 }
   }

   static let MAX_CODES = 24
   private static let MAX_VARIABLE_DIGITS = 10
   private static let TEXT_WIDTH = 8
   static let FORMS = ["one", "many"]

   public private(set) var bindings: [Binding] = []

   /// The markup of field texts, or nil when the manifest declares no placeholders: braces then are characters.
   public private(set) var field: FieldText?

   private let page: CodePage
   private let terms: JsonObject?
   private let roles: [ScriptBattle.Role]

   /// Reads a scripts manifest.
   public init(_ manifest: JsonObject, page: CodePage, _ battle: ScriptBattle) throws
   {
      self.page = page
      roles = battle.roles

      guard let given = manifest.get("placeholders", missing: .object(JsonObject())).object else
      {
         throw ScriptError("placeholders: an object of name -> binding")
      }

      let terms = manifest["terms"]
      let is_term = { (term: Json) in term.text != nil || term.object?.text(ScriptPlaceholders.FORMS[0]) != nil }

      guard terms.is_null || terms.object?.entries.allSatisfy({ is_term($1) }) == true else
      {
         throw ScriptError("terms: an object of concept -> \"text\" or {\"one\": text, \"many\": text}")
      }

      self.terms = terms.object
      let codes = try ScriptPlaceholders.rephrased { try TextFormat.field_placeholders(given.keys) }
      var widths: [String: Int] = [:]

      for (name, value) in given.entries
      {
         let where_ = "placeholder {\(name)}"
         let kinds = Kind.allCases.filter { value.object?.has($0.rawValue) == true }

         guard let fields = value.object, let kind = kinds.first, kinds.count == 1 else
         {
            throw ScriptError("\(where_): a binding with one of " +
                              Kind.allCases.map(\.rawValue).joined(separator: ", "))
         }

         let unknown = fields.keys.filter { $0 != kind.rawValue && !kind.extra_keys.contains($0) }

         guard unknown.isEmpty else
         {
            throw ScriptError("\(where_): unknown keys \(SequenceValue.listed(unknown))")
         }

         let binding = Binding(name: name, kind: kind, value: fields[kind.rawValue], fields: fields)
         widths[name] = try width(of: binding, where_, battle)
         bindings.append(binding)
      }

      field = manifest.has("placeholders") ? FieldText(page: page, placeholders: codes, widths: widths,
                                                       terms: self.terms ?? JsonObject()) : nil
   }

   /// Runs text code, with its errors as the scripts'.
   private static func rephrased<Value>(_ work: () throws -> Value) throws -> Value
   {
      do
      {
         return try work()
      }
      catch let error as ManifestError
      {
         throw ScriptError(error.message)
      }
   }

   /// Checks a binding's values.
   /// - Returns: the most cells it prints.
   private func width(of binding: Binding, _ where_: String, _ battle: ScriptBattle) throws -> Int
   {
      let most = ScriptPlaceholders.MAX_CODES

      switch binding.kind
      {
         case .name:
            guard let length = binding.value.integer, (1...most).contains(length) else
            {
               throw ScriptError("\(where_): a name slot holds 1-\(most) characters")
            }

            return length

         case .variable:
            guard binding.value.text != nil else
            {
               throw ScriptError("\(where_): var names a declared variable")
            }

            return ScriptPlaceholders.MAX_VARIABLE_DIGITS

         case .term:
            return try term_codes(binding).count - 1

         case .record:
            guard let role = binding.value.text.flatMap(battle.role) else
            {
               throw ScriptError("\(where_): record names a record role " +
                                 "(\(roles.map(\.name).joined(separator: ", ")))")
            }

            guard let slot = binding.fields.get("slot", missing: 0).integer,
                  (0..<battle.party_size).contains(slot) else
            {
               throw ScriptError("\(where_): slot is a party slot, 0-\(battle.party_size - 1)")
            }

            let codes = text_codes(role)
            return codes > 0 ? codes : String(min(1 << role.width - 1, Int(Int32.max))).count
      }
   }

   /// How many characters a role's text has, or 0 for a number.
   func text_codes(_ role: ScriptBattle.Role) -> Int
   {
      let is_text = role.width == ScriptPlaceholders.TEXT_WIDTH && role.count > 1
      return is_text ? min(role.count, ScriptPlaceholders.MAX_CODES) : 0
   }

   /// The codes of a term binding's text.
   func term_codes(_ binding: Binding) throws -> [Int]
   {
      let where_ = "placeholder {\(binding.name)}"
      let form = binding.fields.get("form", missing: .string(ScriptPlaceholders.FORMS[0]))

      guard let concept = binding.value.text, let term = terms?[concept], terms?.has(concept) == true else
      {
         let known = terms?.keys.joined(separator: ", ") ?? ""
         throw ScriptError("\(where_): term names a concept of \"terms\" (\(known.isEmpty ? "none" : known))")
      }

      guard let form = form.text, ScriptPlaceholders.FORMS.contains(form) else
      {
         throw ScriptError("\(where_): form is \(ScriptPlaceholders.FORMS.joined(separator: " or "))")
      }

      guard let text = term.object?.text(form) ?? (form == ScriptPlaceholders.FORMS[0] ? term.text : nil) else
      {
         throw ScriptError("\(where_): term \(JsonText.repr(concept)) has no \(JsonText.repr(form)) form")
      }

      let codes = try ScriptPlaceholders.rephrased { try page.encode(.string(text), where_, nil) }

      guard codes.count - 1 <= ScriptPlaceholders.MAX_CODES else
      {
         throw ScriptError("\(where_): the term's text is longer than \(ScriptPlaceholders.MAX_CODES) characters")
      }

      return codes
   }
}
