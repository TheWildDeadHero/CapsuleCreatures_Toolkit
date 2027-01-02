/// A rule for the fade colors of warps between maps of some kinds.
public struct FadeRule: Equatable
{
   /// Kind number that stands for every map.
   public static let ANY_MAP_KIND = 0xFF

   static let MAX_RULES = 255
   static let COLORS = ["black", "white"]
   private static let KEYS: Set = ["from", "to", "out", "in"]

   /// Kind number of the map left (1 is the world's first), or `ANY_MAP_KIND`.
   public let from: Int

   /// Kind number of the map entered, or `ANY_MAP_KIND`.
   public let to: Int

   /// Whether the screen fades out to white rather than black.
   public let white_out: Bool

   /// Whether it fades in from white rather than black.
   public let white_in: Bool

   /// The rule in words.
   public let text: String

   /// A list of rules, checked.
   /// - Parameter place: what messages call one rule, before its number.
   public static func read(_ value: Json, kinds: [String], place: String = "world fade rule") throws -> [FadeRule]
   {
      guard let listed = value.array, listed.count <= MAX_RULES else
      {
         throw ManifestError("world: fade_rules must be a list of at most \(MAX_RULES) rules")
      }

      return try listed.items.enumerated().map { try read_one($1, kinds, "\(place) \($0)") }
   }

   private static func read_one(_ value: Json, _ kinds: [String], _ where_: String) throws -> FadeRule
   {
      guard let rule = value.object, rule.keys.allSatisfy(KEYS.contains) else
      {
         throw ManifestError("\(where_): an object with \(KEYS.sorted().joined(separator: ", "))")
      }

      let kind = { (side: String) throws -> Int in
         guard !rule[side].is_null else
         {
            return ANY_MAP_KIND
         }

         guard let name = rule.text(side), let index = kinds.firstIndex(of: name) else
         {
            throw ManifestError("\(where_): \(side) \(JsonText.repr(rule[side])) is not one of the world's map_kinds")
         }

         return index + 1
      }

      let is_white = { (side: String) throws -> Bool in
         guard let name = rule.get(side, missing: .string(COLORS[0])).text, COLORS.contains(name) else
         {
            throw ManifestError("\(where_): \(side) must be one of \(COLORS.joined(separator: ", "))")
         }

         return name != COLORS[0]
      }

      let shown = { (side: String) -> String in
         let given = rule.get(side, missing: "any")
         return given.text ?? JsonText.repr(given)
      }

      return FadeRule(from: try kind("from"), to: try kind("to"), white_out: try is_white("out"),
                      white_in: try is_white("in"), text: "\(shown("from")) -> \(shown("to"))")
   }
}
