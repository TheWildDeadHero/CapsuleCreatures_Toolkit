/// The game's words for the engine's concepts (party, move, level, ...). Changes run inside `BattleProject.edit`.
public enum BattleWords
{
   private static let TERMS_KEY = "terms"

   /// The concept that names each kind of entry.
   static let KIND_CONCEPTS = BattleEntries.SINGULAR

   /// A concept's word, for one and for many.
   public struct Term: Equatable
   {
      public let one: String
      public let many: String
   }

   /// The engine's words.
   public static func default_terms() -> OrderedMap<String, Term>
   {
      return OrderedMap(BattleTerms.TERMS.entries.map { ($0, Term(one: $1, many: BattleTerms.plural_of($1))) })
   }

   /// The rule that makes a plural the game leaves out, or nil for the engine's default.
   public static func plural_rule(_ project: BattleProject) -> String?
   {
      return project.section(TERMS_KEY)?.text(BattleTerms.PLURAL_KEY)
   }

   public static func set_plural_rule(_ project: BattleProject, _ rule: String?) throws
   {
      if let rule, !BattleTerms.PLURAL_RULES.contains(rule)
      {
         throw DocumentError("plural rules: \(BattleChecks.listed(BattleTerms.PLURAL_RULES)); got " +
                             "\(JsonText.repr(rule))")
      }

      project.structure.data.child_or_new(TERMS_KEY).set(BattleTerms.PLURAL_KEY, rule.map(Json.string))
   }

   /// The plural the engine makes of a word the game gives without one.
   public static func derived_plural(_ project: BattleProject, _ one: String) -> String
   {
      return BattleTerms.plural_of(one, plural_rule(project) ?? BattleTerms.PLURAL_RULES[0])
   }

   /// The game's words over the engine's. One the compiler would refuse shows the engine's.
   public static func terms(_ project: BattleProject) -> OrderedMap<String, Term>
   {
      var words = default_terms()

      for (concept, value) in (project.section(TERMS_KEY)?.entries).map(Array.init) ?? [] where words.contains(concept)
      {
         guard let one = value.text ?? value.object?.text("one") else
         {
            continue
         }

         let many = value.object?.has("many") == true ? value.object?.text("many") : derived_plural(project, one)

         if let many
         {
            words[concept] = Term(one: one, many: many)
         }
      }

      return words
   }

   /// The game's words as the texts' {@concept} markup takes them.
   static func markup(_ project: BattleProject) -> JsonObject
   {
      return JsonObject(terms(project).entries.map { ($0, ["one": .string($1.one), "many": .string($1.many)]) })
   }

   private static func unknown(_ concept: String) -> DocumentError
   {
      return DocumentError("unknown concept \(JsonText.repr(concept)) (concepts: " +
                           "\(BattleChecks.listed(BattleTerms.TERMS.keys)))")
   }

   /// A concept's word in the game.
   public static func term(_ project: BattleProject, _ concept: String, many: Bool = false) throws -> String
   {
      guard let term = terms(project)[concept] else
      {
         throw unknown(concept)
      }

      return many ? term.many : term.one
   }

   /// The game's word for a kind of entry.
   public static func kind_label(_ project: BattleProject, _ kind: String, many: Bool = false) throws -> String
   {
      guard let concept = KIND_CONCEPTS[kind] else
      {
         throw DocumentError("unknown kind \(JsonText.repr(kind)) (kinds: \(BattleChecks.listed(BattleEntries.KINDS)))")
      }

      return try term(project, concept, many: many)
   }

   /// Sets the game's word for a concept, or without one the engine's again.
   public static func set_term(_ project: BattleProject, _ concept: String, _ one: String?,
                               many: String? = nil) throws
   {
      guard BattleTerms.TERMS.contains(concept) else
      {
         throw unknown(concept)
      }

      let words = project.structure.data.child_or_new(TERMS_KEY)

      guard let one else
      {
         words.remove(concept)
         return
      }

      let word = Json.string(try BattleEditing.name(one, "a term can't be empty"))
      words[concept] = many.map { ["one": word, "many": .string($0.trimmed)] } ?? word
   }
}
