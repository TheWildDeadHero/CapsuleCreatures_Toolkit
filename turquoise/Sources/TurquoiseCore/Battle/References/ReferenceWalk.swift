/// Finds the places that name an entry and, with a new name, renames them.
struct ReferenceWalk
{
   let old: String

   /// The name the places get, or nil to only find them.
   let new: String?

   /// The places found, in words.
   var found: [String] = []

   init(_ old: String, to new: String?)
   {
      self.old = old
      self.new = new
   }

   /// A key that may hold the name.
   mutating func value(_ holder: JsonObject?, _ key: String, _ place: @autoclosure () -> String)
   {
      guard let holder, holder.text(key) == old else
      {
         return
      }

      found.append(place())

      if let new
      {
         holder[key] = .string(new)
      }
   }

   /// The items of a list that may hold the name, each found on its own.
   mutating func items(_ list: JsonArray?, _ place: @autoclosure () -> String)
   {
      for (index, item) in (list?.items ?? []).enumerated() where item.text == old
      {
         found.append(place())

         if let new
         {
            list?.items[index] = .string(new)
         }
      }
   }

   /// A list that may hold the name, found once however often it does.
   mutating func any_item(_ list: JsonArray?, _ place: @autoclosure () -> String)
   {
      let before = found.count
      items(list, "")

      if found.count > before
      {
         found[before...] = [place()]
      }
   }

   /// A key that may be the name; it keeps its place.
   mutating func key(of holder: JsonObject?, _ place: @autoclosure () -> String)
   {
      guard let holder, holder.has(old) else
      {
         return
      }

      found.append(place())

      if let new
      {
         holder.rename_in_place(old, to: new)
      }
   }

   /// The words of expressions: a function says what a word becomes, or nil to leave it.
   mutating func words(_ places: [ExpressionPlace], _ rename: (String, ExpressionPlace) -> String?)
   {
      for place in places
      {
         let text = place.text

         guard ExpressionWords.words(in: text).contains(where: { rename($0, place) != nil }) else
         {
            continue
         }

         found.append(place.label)

         if new != nil
         {
            place.holder[place.key] = .string(ExpressionWords.replaced(in: text) { rename($0, place) })
         }
      }
   }
}

/// The words of an expression: a name with its parts (stat.attack, knows.dive, marks.0), not inside a longer one.
enum ExpressionWords
{
   private static func is_word_part(_ scalar: Unicode.Scalar) -> Bool
   {
      return scalar == "." || scalar == "_" || scalar.isASCII && scalar.properties.isAlphabetic ||
             ("0"..."9").contains(scalar)
   }

   private static func is_word(_ text: String) -> Bool
   {
      return !text.isEmpty && !("0"..."9").contains(text.first!) &&
             !text.split(separator: ".", omittingEmptySubsequences: false).contains(where: \.isEmpty)
   }

   /// Cuts a text into runs of word characters and what is between them.
   private static func runs(_ text: String) -> [String]
   {
      var found: [String] = []
      var was_part: Bool?

      for scalar in text.unicodeScalars
      {
         let is_part = is_word_part(scalar)

         if is_part == was_part
         {
            found[found.count - 1].unicodeScalars.append(scalar)
         }
         else
         {
            found.append(String(scalar))
            was_part = is_part
         }
      }

      return found
   }

   static func words(in text: String) -> [String] { runs(text).filter(is_word) }

   /// The text with some words changed.
   static func replaced(in text: String, _ rename: (String) -> String?) -> String
   {
      return runs(text).map { is_word($0) ? rename($0) ?? $0 : $0 }.joined()
   }

   /// A word's part before its first dot and what follows, or nil without a dot.
   static func parts(_ word: String) -> (head: String, tail: String)?
   {
      guard let dot = word.firstIndex(of: ".") else
      {
         return nil
      }

      return (String(word[..<dot]), String(word[word.index(after: dot)...]))
   }

   /// The word an entry's name makes after a prefix: item.NAME, sp.NAME, type.NAME.
   static func word(_ prefix: String, _ name: String) -> String
   {
      return prefix + BattleChecks.identifier(name).lowercased()
   }
}
