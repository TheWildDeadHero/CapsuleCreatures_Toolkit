/// The words a game uses for the engine's concepts (the terms section of tools/battlec/texts.py).
public enum BattleTerms
{
   /// The concepts with their plain words.
   public static let TERMS: OrderedMap<String, String> = OrderedMap([
      ("party", "Party"), ("presenter", "Presenter"), ("creature", "Creature"), ("species", "Species"),
      ("move", "Move"), ("type", "Type"), ("category", "Category"), ("trait", "Trait"), ("passive", "Passive"),
      ("item", "Held item"), ("status", "Status"), ("weather", "Weather"), ("format", "Format"), ("stat", "Stat"),
      ("level", "Level"), ("exp", "EXP"), ("reward", "Reward"), ("growth", "Growth"), ("genes", "Genes"),
      ("training", "Training"), ("awaken", "Awakening"),
   ])

   /// The section's key of the plural rule.
   public static let PLURAL_KEY = "plural"

   /// How a word's plural is made: English endings, or the word itself.
   public static let PLURAL_RULES = ["english", "same"]

   /// Longest term, in characters.
   public static let MAX_TERM_CHARS = 24

   private static let FORMS = ["one", "many"]

   private static let IRREGULAR_PLURALS = [
      "species": "species", "series": "series", "genes": "genes", "training": "training", "weather": "weather",
      "money": "money", "data": "data", "info": "info", "fish": "fish", "sheep": "sheep", "deer": "deer",
      "child": "children", "person": "people", "man": "men", "woman": "women", "mouse": "mice", "goose": "geese",
      "foot": "feet", "tooth": "teeth",
   ]

   /// Endings that take "es".
   private static let ES_ENDINGS = ["s", "x", "z", "ch", "sh"]

   private static let VOWELS = "aeiou"

   /// Shortest word in capitals that reads as an abbreviation, which keeps its form.
   private static let ABBREVIATION_CHARS = 2

   /// The plural of a word by a rule.
   public static func plural_of(_ word: String, _ rule: String = PLURAL_RULES[0]) -> String
   {
      guard rule == PLURAL_RULES[0], !word.isEmpty else
      {
         return word
      }

      let last = word.lastIndex(of: " ").map { word[word.index(after: $0)...] } ?? word[...]
      let head = String(word.dropLast(last.count))
      let lower = last.lowercased()

      if last.count >= ABBREVIATION_CHARS && last == last.uppercased() && lower != last
      {
         return word
      }

      if let irregular = IRREGULAR_PLURALS[lower]
      {
         let is_capital = last.first?.isUppercase == true
         return head + (is_capital ? irregular.prefix(1).uppercased() + irregular.dropFirst() : irregular)
      }

      if lower.hasSuffix("y"), let before = lower.dropLast().last, !VOWELS.contains(before)
      {
         return head + last.dropLast() + "ies"
      }

      return head + last + (ES_ENDINGS.contains(where: lower.hasSuffix) ? "es" : "s")
   }

   /// The words of every concept, {"one": word, "many": words}, with the plain ones where a game gives none.
   static func compile(_ value: Json, _ where_: String) throws -> JsonObject
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_): must map concepts to words")
      }

      let unknown = given.keys.filter { !TERMS.contains($0) && $0 != PLURAL_KEY }.sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("\(where_): unknown concept(s) \(BattleChecks.listed(unknown)) (concepts: " +
                             "\(BattleChecks.listed(TERMS.keys)))")
      }

      guard let rule = given.get(PLURAL_KEY, missing: .string(PLURAL_RULES[0])).text, PLURAL_RULES.contains(rule) else
      {
         throw ManifestError("\(where_).\(PLURAL_KEY): one of \(BattleChecks.listed(PLURAL_RULES))")
      }

      return JsonObject(try TERMS.entries.map { concept, plain in
         let value = given.get(concept, missing: .string(plain))
         let words = value.text.map { JsonObject([("one", .string($0))]) } ?? value.object

         guard let words, words.has("one"), words.keys.allSatisfy(FORMS.contains) else
         {
            throw ManifestError("\(where_).\(concept): a word, or {\"one\": word, \"many\": words}")
         }

         let one = words["one"]
         let made = one.text.map { Json.string(plural_of($0, given.has(concept) ? rule : PLURAL_RULES[0])) } ?? one
         let many = words.get("many", missing: made)

         for (form, word) in zip(FORMS, [one, many])
         {
            guard let count = word.text?.unicodeScalars.count, (1...MAX_TERM_CHARS).contains(count) else
            {
               throw ManifestError("\(where_).\(concept).\(form): 1-\(MAX_TERM_CHARS) characters")
            }
         }

         return (concept, ["one": one, "many": many])
      })
   }
}
