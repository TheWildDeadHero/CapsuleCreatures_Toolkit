import Foundation

/// Changes of a code page's file. Every change is one undo step that the engine's rules accept.
enum CodePageEdits
{
   private static let MAP = "map"
   private static let RANGES = "ranges"
   private static let ALIASES = "aliases"

   /// A code as a page's file writes it.
   static func name(_ code: Int) -> String { String(format: "0x%02X", code) }

   /// Checks a page by the engine's rules.
   @discardableResult
   static func check(_ data: JsonObject) throws -> CodePage
   {
      return try CodePage(data, data.has("id") ? data["id"].words : "code page")
   }

   private static func check_code(_ code: Int) throws
   {
      guard (0...TextFormat.MAX_GLYPH_CODE).contains(code) else
      {
         throw DocumentError("codes go from 0x00 to \(name(TextFormat.MAX_GLYPH_CODE))")
      }
   }

   private static func number(_ key: Json) -> Int? { key.text.map(PythonNumber.parse) ?? key.truncated }

   /// Takes a code out: its own entry, or its place in a range, which splits around it.
   private static func take_out(_ data: JsonObject, _ code: Int) -> Bool
   {
      if let single = data.child(MAP), let key = single.keys.first(where: { PythonNumber.parse($0) == code })
      {
         single.remove(key)
         return true
      }

      guard let ranges = data[RANGES].array else
      {
         return false
      }

      for (index, range) in ranges.items.enumerated()
      {
         guard let first = range.object.flatMap({ number($0["first"]) }), let text = range.object?.text("chars") else
         {
            continue
         }

         let characters = Array(text.unicodeScalars)

         guard (first..<first + characters.count).contains(code) else
         {
            continue
         }

         let parts = [(first, characters[..<(code - first)]), (code + 1, characters[(code - first + 1)...])]
         ranges.items.replaceSubrange(index...index, with: parts.filter { !$0.1.isEmpty }.map { start, part in
            var text = String.UnicodeScalarView()
            text.append(contentsOf: part)
            return ["first": .string(name(start)), "chars": .string(String(text))]
         })
         return true
      }

      return false
   }

   /// Gives a code a character in place of what it had.
   static func set(_ page: Document, _ code: Int, _ character: String) throws
   {
      try check_code(code)

      try page.edit("Set \(name(code))")
      {
         // What stands in the place of the characters by mistake is not thrown away.
         if page.data.has(MAP), page.data.child(MAP) == nil
         {
            try check(page.data)
         }

         _ = take_out(page.data, code)
         let single = page.data.child_or_new(MAP)
         single[name(code)] = .string(character.precomposedStringWithCanonicalMapping)

         // Sorted by code; entries of the same code keep their order.
         let sorted = single.entries.enumerated().sorted {
            let (a, b) = (PythonNumber.parse($0.element.0) ?? 0, PythonNumber.parse($1.element.0) ?? 0)
            return (a, $0.offset) < (b, $1.offset)
         }
         page.data[MAP] = .object(JsonObject(sorted.map { ($0.element.0, $0.element.1) }))
         try check(page.data)
      }
   }

   /// Leaves a code without a character.
   static func clear(_ page: Document, _ code: Int) throws
   {
      try check_code(code)

      try page.edit("Unset \(name(code))")
      {
         guard take_out(page.data, code) else
         {
            throw DocumentError("code \(name(code)) has no character")
         }

         try check(page.data)
      }
   }

   /// Writes a text the page has no code for with other characters.
   static func set_alias(_ page: Document, _ text: String, _ target: String) throws
   {
      try page.edit("Alias")
      {
         page.data.child_or_new(ALIASES)[text.precomposedStringWithCanonicalMapping] =
            .string(target.precomposedStringWithCanonicalMapping)
         try check(page.data)
      }
   }

   static func remove_alias(_ page: Document, _ text: String) throws
   {
      try page.edit("Remove alias")
      {
         let text = text.precomposedStringWithCanonicalMapping

         guard let aliases = page.data.child(ALIASES), aliases.has(text) else
         {
            throw DocumentError("\(JsonText.repr(text)) has no alias")
         }

         aliases.remove(text)
         try check(page.data)
      }
   }
}
