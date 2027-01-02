import Foundation

/// Reads the namespaces in the names a C++ compiler gives its symbols (the Itanium rules).
enum MangledName
{
   private static let START = "_Z"
   private static let SPECIAL = ["GV", "TV", "TI", "TS", "TT", "TH", "TW"]
   private static let LOCAL = "Z"
   private static let NESTED = "N"
   private static let QUALIFIERS = "rVKRO"
   private static let STANDARD = "St"
   private static let INTERNAL = "L"
   private static let ANONYMOUS = "_GLOBAL__N_1"

   /// A step the linker adds between two kinds of code: it counts as what it leads to.
   private static let VENEER = Pattern(#"^__(.+)_from_(?:arm|thumb)$"#)

   private static let ENGINE = "capsule"

   /// Where a symbol's module is among its scopes: capsule::MODULE::...
   private static let MODULE_PLACE = 1

   /// Namespaces of the engine that live in a module of another name.
   private static let MODULES = ["rng": "core", "clock": "core", "rules": "battle", "video": "gfx"]

   /// Reads source names, each with its length in front.
   private struct Reader
   {
      var rest: Substring
      var scopes: [String] = []

      mutating func skip(_ mark: String) -> Bool
      {
         guard rest.hasPrefix(mark) else
         {
            return false
         }

         rest = rest.dropFirst(mark.count)
         return true
      }

      /// Reads one name; says whether there was one.
      mutating func read_name() -> Bool
      {
         _ = skip(INTERNAL)
         let digits = rest.prefix { $0.isASCII && $0.isNumber }

         guard let length = Int(digits) else
         {
            return false
         }

         let name = rest.dropFirst(digits.count).prefix(length)
         rest = rest.dropFirst(digits.count + name.count)

         if name != ANONYMOUS
         {
            scopes.append(String(name))
         }

         return true
      }
   }

   /// The scopes of a name: namespaces, classes, then the thing itself. None for a name of C.
   static func scopes(_ name: String) -> [String]
   {
      guard name.hasPrefix(START) else
      {
         return []
      }

      var reader = Reader(rest: name.dropFirst(START.count))
      var goes_on = true

      while goes_on
      {
         goes_on = false

         for mark in SPECIAL + [LOCAL] where reader.skip(mark)
         {
            goes_on = true
         }
      }

      if reader.skip(STANDARD)
      {
         reader.scopes.append("std")
         _ = reader.read_name()
         return reader.scopes
      }

      guard reader.skip(NESTED) else
      {
         _ = reader.read_name()
         return reader.scopes
      }

      reader.rest = reader.rest.drop { QUALIFIERS.contains($0) }

      if reader.skip(STANDARD)
      {
         reader.scopes.append("std")
      }

      while !reader.rest.isEmpty, reader.read_name() {}

      return reader.scopes
   }

   /// The engine module a symbol or a section named after one belongs to, or nil.
   static func module(_ name: String, _ modules: Set<String>) -> String?
   {
      guard let start = name.range(of: START) else
      {
         return nil
      }

      let mangled = String(name[start.lowerBound...])
      let scopes = scopes(VENEER.start(of: mangled)?[1] ?? mangled)

      guard scopes.count > MODULE_PLACE, scopes[0] == ENGINE else
      {
         return nil
      }

      let module = MODULES[scopes[MODULE_PLACE]] ?? scopes[MODULE_PLACE]
      return modules.contains(module) ? module : nil
   }
}
