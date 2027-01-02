/// How creatures change in general (parts of the engine's tools/battlec/growth.py).
public struct Transformation
{
   private static let KEYS: Set = ["context_values", "cancel", "blocked", "learn", "form_role", "allow_eggs"]

   /// The values conditions read besides the record.
   public let contexts: [GrowthContext]

   /// A bit for each trigger the player may stop.
   public let cancel: Int

   /// Whether a changed creature learns its new moves.
   public let learn: Bool

   /// The role with a creature's form.
   public let form_role: Int?
   public let form_role_name: String?

   /// Whether the record keeps the form.
   public let form_stored: Bool

   /// The condition that stops every change.
   public let blocked_text: Json

   init(_ value: Json, _ layout: RecordLayout, _ where_: String) throws
   {
      let place = "\(where_): transformation"
      let given = try BattleChecks.keys(value.is_null ? .object(JsonObject()) : value, Transformation.KEYS, place)
      let triggers = GrowthRules.TRIGGERS

      guard let cancel = given.get("cancel", missing: []).array,
            cancel.items.allSatisfy({ triggers.contains($0.text ?? "") }) else
      {
         throw ManifestError("\(place).cancel: a list of triggers (\(BattleChecks.listed(triggers)))")
      }

      if let fixed = cancel.texts.first(where: GrowthRules.UNCANCELLABLE.contains)
      {
         throw ManifestError("\(place).cancel: \(JsonText.repr(fixed)) is the item's own logic (it transforms or " +
                             "fails); a player cannot stop it")
      }

      self.cancel = cancel.texts.reduce(0) { $0 | 1 << triggers.firstIndex(of: $1)! }
      learn = try BattleChecks.flag(given, "learn", true, place)
      form_role_name = given.text("form_role")

      if given["form_role"].is_null
      {
         (form_role, form_stored) = (nil, false)
      }
      else
      {
         let shape = try Transformation.form_role(given["form_role"], layout, place)
         form_role = shape.id
         form_stored = layout.role_info(form_role_name!) != nil
      }

      contexts = try GrowthContext.contexts(given["context_values"], "\(place).context_values")
      blocked_text = given["blocked"]
   }

   private static func form_role(_ value: Json, _ layout: RecordLayout,
                                 _ where_: String) throws -> RecordLayout.Shape
   {
      guard let name = value.text, (layout.custom + layout.unstored).contains(where: { $0.name == name }),
            let shape = layout.role_info(name) ?? layout.unstored_info(name) else
      {
         throw ManifestError("\(where_).form_role: a custom role of the layout (the record's form)")
      }

      guard shape.count == 1 else
      {
         throw ManifestError("\(where_).form_role: \(JsonText.repr(name)) holds \(shape.count) elements; a form is " +
                             "one value")
      }

      return shape
   }
}
