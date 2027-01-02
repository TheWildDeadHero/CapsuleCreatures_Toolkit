/// How a game writes the texts of its assets: its code page, and what its scripts manifest gives field texts.
struct GameTexts
{
   let page: CodePage

   /// The markup of field texts; nil when the game declares no placeholders: braces then are characters.
   var field: FieldText?

   /// The codes of each placeholder that stands for a term, by its argument, without the end code.
   var terms: [Int: [Int]] = [:]

   init(page: CodePage)
   {
      self.page = page
   }

   /// What a scripts manifest declares.
   init(page: CodePage, _ placeholders: ScriptPlaceholders) throws
   {
      self.page = page
      field = placeholders.field

      for binding in placeholders.bindings where binding.kind == .term
      {
         if let argument = field?.placeholders[binding.name]
         {
            terms[argument] = try placeholders.term_codes(binding).dropLast()
         }
      }
   }

   /// A text's codes, with the end code.
   func encode(_ value: Json, _ where_: String) throws -> [Int]
   {
      return try field?.encode(value, where_) ?? page.encode(value, where_, nil)
   }
}
