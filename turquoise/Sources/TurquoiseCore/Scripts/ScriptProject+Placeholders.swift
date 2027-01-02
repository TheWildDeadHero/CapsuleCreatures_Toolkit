import Foundation

/// The placeholders and terms of a game's field texts. Each change is one undo step, and one that would break
/// placeholders that were right is refused.
extension ScriptProject
{
   /// A placeholder as a list shows it.
   public struct PlaceholderRow
   {
      public let name: String

      /// What it is bound to, or nil when the binding is broken.
      public let kind: ScriptPlaceholders.Kind?
      public let value: Json

      /// The keys besides the kind's own: a form or a slot.
      public let extra: [(key: String, value: Json)]

      /// The most cells it prints, or nil when the placeholders are wrong.
      public let cells: Int?

      /// How many texts use it.
      public let uses: Int
   }

   /// A term as a list shows it.
   public struct TermRow
   {
      public let concept: String
      public let word: String
      public let plural: String

      /// The placeholders bound to it.
      public let bindings: [String]
      public let uses: Int
   }

   static let PLACEHOLDERS = "placeholders"
   private static let TERMS = "terms"

   /// A term in a text: "{@concept}" or "{@concept:many}".
   private static let TERM_MARKUP = try! NSRegularExpression(pattern: #"\{@([a-z_][a-z0-9_]*)(?::[a-z]+)?\}"#)

   /// A quoted text as the source writes it, from its start.
   private static let QUOTED = try! NSRegularExpression(pattern: #""(?:[^"\\\n]|\\.)*""#)

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Whether field texts are markup: braces then stand for placeholders, terms and controls.
   public var has_markup: Bool { manifest.has(ScriptProject.PLACEHOLDERS) }

   private var bindings: JsonObject { manifest.child(ScriptProject.PLACEHOLDERS) ?? JsonObject() }
   private var terms: JsonObject { manifest.child(ScriptProject.TERMS) ?? JsonObject() }

   private func compiled(_ page: CodePage) -> Result<ScriptPlaceholders, Error>
   {
      return Result { try ScriptPlaceholders(manifest, page: page, ScriptBattle(roles_of: manifest, at: path)) }
   }

   /// What is wrong with the placeholders, or nil.
   public func placeholder_problem(_ page: CodePage) -> String?
   {
      guard case .failure(let error) = compiled(page) else
      {
         return nil
      }

      return words(for: error)
   }

   /// The quoted texts of all sources: where each stands and how the source writes it.
   private func literals(_ language: ScriptLanguage) -> [(place: String, text: String)]
   {
      return sources.flatMap { source in
         (texts[source].map { ScriptProject.literals(in: $0, language) } ?? []).map {
            ("\(source) line \($0.line)", $0.text)
         }
      }
   }

   private static func literals(in source: String, _ language: ScriptLanguage) -> [(line: Int, range: NSRange, text: String)]
   {
      let characters = Array(source.unicodeScalars)
      let starts = ScriptUses.line_starts(characters)
      let tokens = (try? ScriptLexer.tokens(source, file: "", keywords: language.keywords)) ?? []
      let text = source as NSString
      var at = (scalar: 0, unit: 0)

      return tokens.filter { $0.kind == .text }.compactMap { token in
         // Tokens count characters, regular expressions UTF-16 units; the tokens are in order, so one pass is enough.
         let start = starts[token.line - 1] + token.column - 1
         at.unit += characters[at.scalar..<start].reduce(0) { $0 + UTF16.width($1) }
         at.scalar = start
         let rest = NSRange(location: at.unit, length: text.length - at.unit)

         guard let match = QUOTED.firstMatch(in: source, options: .anchored, range: rest) else
         {
            return nil
         }

         return (token.line, match.range, text.substring(with: match.range))
      }
   }

   private static func terms(in text: String) -> [String]
   {
      let whole = text as NSString
      return TERM_MARKUP.matches(in: text, range: NSRange(location: 0, length: whole.length)).map {
         whole.substring(with: $0.range(at: 1))
      }
   }

   public func placeholder_rows(_ surroundings: ScriptSurroundings) -> [PlaceholderRow]
   {
      let widths = (try? compiled(surroundings.page).get())?.field?.widths
      let literals = literals(surroundings.language)
      return bindings.entries.map { name, value in
         let fields = value.object ?? JsonObject()
         let kind = ScriptPlaceholders.Kind.allCases.first { fields.has($0.rawValue) }
         return PlaceholderRow(name: name, kind: kind, value: kind.map { fields[$0.rawValue] } ?? .null,
                               extra: fields.entries.filter { $0.0 != kind?.rawValue }.map { ($0, $1) },
                               cells: widths?[name], uses: literals.filter { $0.text.contains("{\(name)}") }.count)
      }
   }

   public func term_rows(_ language: ScriptLanguage) -> [TermRow]
   {
      let used = literals(language).flatMap { Set(ScriptProject.terms(in: $0.text)) }
      return terms.entries.map { concept, value in
         let bound = bindings.entries.filter { $1.object?.text(ScriptPlaceholders.Kind.term.rawValue) == concept }
         return TermRow(concept: concept, word: value.text ?? value.object?.text(ScriptPlaceholders.FORMS[0]) ?? "",
                        plural: value.object?.text(ScriptPlaceholders.FORMS[1]) ?? "", bindings: bound.map { $0.0 },
                        uses: used.filter { $0 == concept }.count)
      }
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   /// Runs a change of the placeholders. One that makes right placeholders wrong is refused.
   private func change<Value>(_ label: String, _ page: CodePage, _ work: () throws -> Value) throws -> Value
   {
      let was_right = placeholder_problem(page) == nil
      return try edit(label)
      {
         let result = try work()

         if was_right, let problem = placeholder_problem(page)
         {
            throw DocumentError(problem)
         }

         return result
      }
   }

   private func require(_ name: String) throws
   {
      guard bindings.has(name) else
      {
         throw DocumentError("no placeholder {\(name)}")
      }
   }

   private func new_name(_ given: String) throws -> String
   {
      let name = given.trimmingCharacters(in: .whitespacesAndNewlines)

      guard !name.isEmpty else
      {
         throw DocumentError("placeholder names can't be empty")
      }

      guard !bindings.has(name) else
      {
         throw DocumentError("there is already a placeholder {\(name)}")
      }

      return name
   }

   /// Makes field texts markup, or plain texts when there are no placeholders.
   public func set_markup(_ is_on: Bool) throws
   {
      guard is_on || bindings.count == 0 else
      {
         throw DocumentError("remove the placeholders first (field texts use markup while they exist)")
      }

      try set(ScriptProject.PLACEHOLDERS, is_on ? .object(bindings) : nil, "markup")
   }

   /// Declares a placeholder for a name of the longest length.
   public func add_placeholder(_ given: String, _ page: CodePage) throws
   {
      let name = try new_name(given)
      try change("add placeholder", page)
      {
         manifest.child_or_new(ScriptProject.PLACEHOLDERS)[name] =
            [ScriptPlaceholders.Kind.name.rawValue: .int(ScriptPlaceholders.MAX_CODES)]
      }
   }

   /// Binds a placeholder.
   public func bind_placeholder(_ name: String, _ kind: ScriptPlaceholders.Kind, _ value: Json,
                                extra: [(String, Json)], _ page: CodePage) throws
   {
      try require(name)

      if let unknown = extra.first(where: { !kind.extra_keys.contains($0.0) })
      {
         let allowed = kind.extra_keys.sorted().joined(separator: ", ")
         throw DocumentError("a \(kind.rawValue) binding takes \(allowed.isEmpty ? "no other keys" : allowed), " +
                             "got \(JsonText.repr(unknown.0))")
      }

      try change("placeholder", page)
      {
         bindings[name] = .object(JsonObject([(kind.rawValue, value)] + extra))
      }
   }

   /// Renames a placeholder, in the sources' texts too.
   public func rename_placeholder(_ old: String, to given: String, _ surroundings: ScriptSurroundings) throws
   {
      try require(old)
      let new = try new_name(given)
      try change("rename placeholder", surroundings.page)
      {
         bindings.rename(old, to: new)
         change_texts { _, source in
            let text = NSMutableString(string: source)

            // From the end, so the places before stay right.
            for literal in ScriptProject.literals(in: source, surroundings.language).reversed()
            {
               text.replaceCharacters(in: literal.range,
                                      with: literal.text.replacingOccurrences(of: "{\(old)}", with: "{\(new)}"))
            }

            return text as String
         }
      }
   }

   /// Removes a placeholder no text uses.
   public func remove_placeholder(_ name: String, _ language: ScriptLanguage) throws
   {
      try require(name)
      let used = literals(language).filter { $0.text.contains("{\(name)}") }.map(\.place)

      guard used.isEmpty else
      {
         throw DocumentError("{\(name)} is still used: \(used.joined(separator: ", "))")
      }

      try edit("remove placeholder") { bindings.remove(name) }
   }

   /// Moves a placeholder up (-1) or down (1). The game's code knows it by its place.
   public func move_placeholder(_ name: String, by step: Int) throws
   {
      try require(name)
      var entries = bindings.entries.map { ($0, $1) }
      let from = entries.firstIndex { $0.0 == name } ?? 0

      if entries.indices.contains(from + step)
      {
         entries.swapAt(from, from + step)
         try set(ScriptProject.PLACEHOLDERS, .object(JsonObject(entries)), "move placeholder")
      }
   }

   /// Gives a concept its word, with a plural or without.
   public func set_term(_ given: String, word: String, plural: String, _ page: CodePage) throws
   {
      let concept = given.trimmingCharacters(in: .whitespacesAndNewlines)

      guard TextFormat.is_name(concept, allows_part: false) else
      {
         throw DocumentError("a concept is a lower-case identifier, got \(JsonText.repr(given))")
      }

      guard !word.isEmpty else
      {
         throw DocumentError("a term needs its word")
      }

      let forms = ScriptPlaceholders.FORMS
      try change("term", page)
      {
         manifest.child_or_new(ScriptProject.TERMS)[concept] =
            plural.isEmpty ? .string(word) : [forms[0]: .string(word), forms[1]: .string(plural)]
      }
   }

   /// Removes a term nothing uses.
   public func remove_term(_ concept: String, _ language: ScriptLanguage) throws
   {
      guard let row = term_rows(language).first(where: { $0.concept == concept }) else
      {
         throw DocumentError("no term \(JsonText.repr(concept))")
      }

      let used = row.bindings.map { "placeholder {\($0)}" } +
                 literals(language).filter { ScriptProject.terms(in: $0.text).contains(concept) }.map(\.place)

      guard used.isEmpty else
      {
         throw DocumentError("term \(JsonText.repr(concept)) is still used: \(used.joined(separator: ", "))")
      }

      try edit("remove term")
      {
         terms.remove(concept)

         if terms.count == 0
         {
            manifest.remove(ScriptProject.TERMS)
         }
      }
   }
}
