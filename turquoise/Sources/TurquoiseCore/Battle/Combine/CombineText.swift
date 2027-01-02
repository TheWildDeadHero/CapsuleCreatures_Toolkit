/// The parts of a way to combine creatures as text a person reads and types.
public enum CombineText
{
   private static let SEPARATOR: Character = ","
   private static let VALUE_MARK: Character = "="
   private static let GAME_PREFIXES = FieldActions.GAME_REF_KINDS.map { $0 + "." }

   /// The words an expression of a method may use besides its slots' and the battle's names, for completing them.
   public struct Words
   {
      /// Values over all inputs, and a creature's species, base stage and type.
      public let aggregates = [CombineScope.COUNT_INPUT] + CombineScope.AGGREGATES
      public let parts = CombineScope.INPUT_PARTS

      /// What a word starts with that is about no slot.
      public let prefixes = [CombineScope.CANDIDATE, CombineScope.RESULT, CombineScope.ENTRY] +
                            [CombineScope.SPECIES_WORD, CombineScope.TYPE_WORD].map { String($0.dropLast()) } +
                            FieldActions.GAME_REF_KINDS

      /// What follows a slot besides its parts, roles and fields.
      public let reads = [WhenScope.STAT_PREFIX, FieldActions.move_word("x"), CombineScope.has_type_word("x"),
                          FieldActions.passive_word("x")].map { String($0.prefix { $0 != "." }) }

      /// What follows a list's entry.
      public let entry = CombineScope.ENTRY_PARTS
   }

   public static let WORDS = Words()

   // -- reading text -------------------------------------------------------------------------------------------------

   /// A whole number typed as text, or the text.
   static func number_or_name(_ text: String) -> Json
   {
      let is_number = !text.isEmpty && text.unicodeScalars.allSatisfy { ("0"..."9").contains($0) }
      return is_number ? Int(text).map(Json.int) ?? .string(text) : .string(text)
   }

   private static func parts(_ text: String) -> [String]
   {
      return text.split(separator: SEPARATOR).map { String($0).trimmed }.filter { !$0.isEmpty }
   }

   /// The text before and after the first equals sign; no second part without one.
   private static func halves(_ text: String) -> (String, String?)
   {
      let halves = text.split(separator: VALUE_MARK, maxSplits: 1, omittingEmptySubsequences: false)
      return (String(halves[0]).trimmed, halves.count > 1 ? String(halves[1]).trimmed : nil)
   }

   /// The items of a slot from text; nil for none.
   public static func items(from text: String) -> [String]?
   {
      let names = parts(text)
      return names.isEmpty ? nil : names
   }

   /// What a list's entries are called, from text: a word of the engine, names of their own, or null.
   public static func names(from text: String) -> Json
   {
      let names = parts(text)
      let is_word = names.count == 1 && CombineListEdits.NAME_WORDS.contains(names[0])
      return names.isEmpty ? .null : is_word ? .string(names[0]) : .strings(names)
   }

   /// A recipe from text: species, `any`, `field=value`, `type=TYPE`, `item=ITEM` or `when=CONDITION` with commas
   /// between them; a comma in brackets belongs to a condition.
   public static func recipe(from text: String) -> [Json]
   {
      var depth = 0
      var texts = [""]

      for mark in text
      {
         depth += mark == "(" ? 1 : mark == ")" ? -1 : 0

         if mark == SEPARATOR, depth == 0
         {
            texts.append("")
         }
         else
         {
            texts[texts.count - 1].append(mark)
         }
      }

      return texts.map(\.trimmed).compactMap { part in
         let (key, value) = halves(part)
         return value.map { .object(JsonObject([(key, number_or_name($0))])) } ?? (part.isEmpty ? .none : .string(part))
      }
   }

   /// What a preview's conditions read besides the creatures.
   public struct State
   {
      /// The structure's own values, as numbers or names.
      public internal(set) var context: OrderedMap<String, Json> = OrderedMap()

      /// The game's flags and variables ("flag.gate_open").
      public internal(set) var game: OrderedMap<String, Int> = OrderedMap()

      public init() {}
   }

   /// A preview's state from text: `moon_phase=full, flag.gate_open=1`.
   public static func state(from text: String) throws -> State
   {
      var state = State()

      for pair in parts(text)
      {
         let (name, given) = halves(pair)

         guard let value = given, !name.isEmpty, !value.isEmpty else
         {
            throw DocumentError("\(JsonText.repr(pair)): NAME=VALUE")
         }

         guard GAME_PREFIXES.contains(where: name.hasPrefix) else
         {
            state.context[name] = Int(value).map(Json.int) ?? .string(value)
            continue
         }

         guard let number = Int(value) else
         {
            throw DocumentError("\(name): a number")
         }

         state.game[name] = number
      }

      return state
   }

   // -- showing ------------------------------------------------------------------------------------------------------

   private static func listed(_ value: Json) -> String
   {
      return value.array.map { BattleChecks.listed($0.items.map(\.words)) } ?? (value.is_null ? "" : value.words)
   }

   /// What an item slot takes; `items(from:)` reads it back.
   public static func items(of slot: JsonObject) -> String { listed(slot[CombineRecord.ITEM_KEY]) }

   /// What a list's entries are called; `names(from:)` reads it back.
   public static func names(_ given: Json) -> String { listed(given) }

   /// A rule's chance, or nothing.
   public static func chance(of rule: JsonObject) -> String
   {
      return rule.child("chance").map {
         "\($0["value"].words) in \($0.get("out_of", missing: .int(CombineRule.DEFAULT_OUT_OF)).words)"
      } ?? ""
   }

   private static func matcher(_ value: Json) -> String
   {
      return value.object.map { BattleChecks.listed($0.entries.map { "\($0) \($1.words)" }) } ?? value.words
   }

   private static func table(_ rule: JsonObject) -> String
   {
      let pick = rule.text("pick").map { JsonObject([("where", .string($0))]) } ?? rule.child("pick") ?? JsonObject()
      let parts = ["where", "order", "choose", "else"].filter(pick.has).map { "\($0) \(pick[$0].words)" }
      return "table \(rule["table"].words)" + (parts.isEmpty ? "" : " pick \(BattleChecks.listed(parts))")
   }

   /// One result rule as a line.
   public static func line(of rule: JsonObject) -> String
   {
      let chance = chance(of: rule)
      let when = (rule.text("when").map { " when \($0)" } ?? "") + (chance.isEmpty ? "" : " chance \(chance)") +
                 (rule.has("weight") ? " weight \(rule["weight"].words)" : "")

      switch CombineRuleEdits.kind(of: rule)
      {
         case "recipe":
            let recipe = (rule.array("recipe")?.items ?? []).map(matcher).joined(separator: " + ")
            return "recipe \(recipe) -> \(rule["result"].words)\(when)"

         case "table":
            return table(rule) + when

         case "expression":
            return "expression \(rule["expression"].words)\(when)"

         default:
            return "(broken rule)\(when)"
      }
   }

   /// One list of a method as a line.
   public static func line(ofList list: JsonObject) -> String
   {
      let part = { (key: String, words: (String) -> String) in list.has(key) ? words(list[key].words) : "" }
      let limit = list.get("limit", missing: "as many as fit").words
      let chooser = list.get("chooser", missing: .string(CombineMoves.CHOOSERS[0])).words

      return list["role"].words + part("amounts") { " with \($0)" } + part("entries") { " (\($0))" } +
             ": \(chooser) picks \(limit)" + part("from") { " from \($0)" } + part("amount") { ", amount \($0)" } +
             (list.get("fill", missing: true).is_truthy ? "" : ", its own emptied") +
             (list.has("names") ? ", named \(names(list["names"]))" : "")
   }
}
