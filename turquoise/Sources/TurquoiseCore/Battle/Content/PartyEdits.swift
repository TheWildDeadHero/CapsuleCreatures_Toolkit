/// The members and presenters of the parties. Changes run inside `BattleProject.edit`.
public enum PartyEdits
{
   private static let MEMBERS_KEY = "members"
   private static let PRESENTERS_KEY = "presenters"

   /// Adds a creature to a party and says its place.
   /// - Parameter fields: what else the member states (its moves, item, trait, genes, ...); null values are left out.
   @discardableResult
   public static func add_member(_ project: BattleProject, _ party: String, _ species: String, _ level: Int,
                                 _ fields: JsonObject = JsonObject()) throws -> Int
   {
      guard project.names_of("species").contains(species) else
      {
         throw DocumentError("no species \(JsonText.repr(species))")
      }

      let members = try BattleEntries.entry(project, "parties", party).array_or_new(MEMBERS_KEY)
      let most = RecordEdits.party_size(project)

      guard members.count < most else
      {
         throw DocumentError("a party has at most \(most) members (the record layout's party_size)")
      }

      try project.check_level(level)

      if let genes = fields.integer("genes")
      {
         try RecordEdits.check_stat_inputs(project, [("gene", [genes])])
      }

      let member = JsonObject([("species", .string(species)), ("level", .int(level))])

      for (key, value) in fields.entries where !value.is_null
      {
         member[key] = value.copy()
      }

      members.append(.object(member))
      return members.count - 1
   }

   /// Removes a member of a party.
   public static func remove_member(_ project: BattleProject, _ party: String, _ index: Int) throws
   {
      let members = try BattleEntries.entry(project, "parties", party).array(MEMBERS_KEY)

      guard let members, members.items.indices.contains(index) else
      {
         throw DocumentError("\(party) has no member \(index)")
      }

      members.items.remove(at: index)
   }

   /// Adds a presenter to those a party shows; the first enters first.
   public static func attach_presenter(_ project: BattleProject, _ party: String, _ presenter: String) throws
   {
      _ = try BattleEntries.entry(project, "presenters", presenter)
      let shown = try BattleEntries.entry(project, "parties", party).array_or_new(PRESENTERS_KEY)

      guard !shown.texts.contains(presenter) else
      {
         throw DocumentError("\(party) already shows \(presenter)")
      }

      guard shown.count < BattlePresenters.MAX_PRESENTERS else
      {
         throw DocumentError("a party shows at most \(BattlePresenters.MAX_PRESENTERS) presenters")
      }

      shown.append(.string(presenter))
   }

   /// Removes a presenter from those a party shows.
   public static func detach_presenter(_ project: BattleProject, _ party: String, _ presenter: String) throws
   {
      let shown = try BattleEntries.entry(project, "parties", party).array(PRESENTERS_KEY)

      guard let shown, let index = shown.items.firstIndex(where: { $0.text == presenter }) else
      {
         throw DocumentError("\(party) does not show \(presenter)")
      }

      shown.items.remove(at: index)
   }
}
