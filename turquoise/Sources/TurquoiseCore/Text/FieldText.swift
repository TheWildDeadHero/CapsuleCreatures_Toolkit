/// How a game writes its field texts: its code page, and the placeholders and terms of its scripts manifest.
public struct FieldText
{
   /// The code page.
   public let page: CodePage

   /// Each placeholder's argument.
   public let placeholders: [String: Int]

   /// The most cells each placeholder prints.
   public let widths: [String: Int]

   /// The texts of the game's terms.
   public let terms: JsonObject

   public init(page: CodePage, placeholders: [String: Int], widths: [String: Int], terms: JsonObject = JsonObject())
   {
      self.page = page
      self.placeholders = placeholders
      self.widths = widths
      self.terms = terms
   }

   /// A text's codes, with the end code.
   public func encode(_ value: Json, _ where_: String) throws -> [Int]
   {
      return try page.encode(value, where_, .field(placeholders, terms: terms))
   }

   /// The most cells a text's codes print.
   public func cells(_ codes: [Int]) -> Int
   {
      let width_of = Dictionary(widths.compactMap { name, width in placeholders[name].map { ($0, width) } },
                                uniquingKeysWith: { first, _ in first })
      var cells = 0
      var rest = codes.prefix { $0 != TextFormat.END }[...]

      while let code = rest.popFirst()
      {
         switch code
         {
            case TextFormat.PLACEHOLDER:
               cells += rest.popFirst().flatMap { width_of[$0] } ?? 0

            case TextFormat.CONTROL:
               _ = rest.popFirst()

            case ...TextFormat.MAX_GLYPH_CODE:
               cells += 1

            default:
               break
         }
      }

      return cells
   }
}
