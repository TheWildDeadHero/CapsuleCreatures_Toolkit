/// Compiles of one part of the battle data, for pages whose part may be right while others are not yet.
extension BattleProject
{
   private static let LAYOUT_PLACE = "monster_layout"
   static let PLACE = "battle"
   static let STRUCTURE_PLACE = "structure"
   private static let TRAITS_KEY = "traits"

   /// More than any record needs: each platform's own limit is a budget the page shows.
   private static let ANY_RECORD_BYTES = 0xFFFF

   /// The most of something any platform takes.
   private static func most(_ limit: KeyPath<BattlePlatform, Int>) -> Int
   {
      return BattlePlatform.PLATFORMS.compactMap { try? BattlePlatform.limits($0)[keyPath: limit] }.max() ?? 0
   }

   /// A record layout as the engine packs it, of any size.
   static func layout(_ value: Json, stat_count: Int) throws -> RecordLayout
   {
      let limits = RecordLayout.Limits(record_bytes: ANY_RECORD_BYTES, party_size: most(\.max_party_size),
                                       stat_count: stat_count)
      return try RecordLayout(value, LAYOUT_PLACE, limits)
   }

   /// The record layout as it is now.
   func compiled_layout() throws -> RecordLayout
   {
      let given = data_of(BattleProject.LAYOUT_PLACE)[BattleProject.LAYOUT_PLACE]
      return try BattleProject.layout(given, stat_count: stat_names.count)
   }

   /// The ruleset as it is now.
   func compiled_ruleset() throws -> Ruleset
   {
      return try Ruleset(Manifests.strip(.object(ruleset.data)), Files.name(of: ruleset.path))
   }

   /// The species fields as they are now.
   func compiled_species_fields(_ place: String = PLACE) throws -> [SpeciesFields.Field]
   {
      return try SpeciesFields.fields(Manifests.strip(data_of("species_fields")["species_fields"]), place)
   }

   /// The moves' learning as it is now.
   func compiled_learning() throws -> BattleProgression.Learn
   {
      return try BattleProgression.learn(data_of("learn")["learn"], BattleProject.PLACE)
   }

   /// Who gains experience, as it is now.
   func compiled_experience_policy(_ layout: RecordLayout) throws -> BattleProgression.ExperiencePolicy
   {
      return try BattleProgression.experience_policy(data_of("exp_policy")["exp_policy"], layout, BattleProject.PLACE)
   }

   /// How new records are filled by some entries.
   func compiled_generation(_ entries: Json, _ layout: RecordLayout) throws -> [BattleProgression.GenerationEntry]
   {
      return try BattleProgression.generation(
         entries, layout, constants: (try? compiled_ruleset())?.constant_values ?? [:], stat_cap: stat_cap,
         level_max: level_max, traits: rows(BattleProject.TRAITS_KEY).count, BattleProject.PLACE,
         filled: ResourceEdits.persist_roles(self), fields: (try? compiled_species_fields()) ?? [])
   }

   /// What the resources' compile gives and needs.
   typealias CompiledResources = (resources: [BattleResources.Resource], context: BattleResources.Context,
                                  stats: [BattleStats.Stat])

   /// The resources as they are now, for the smallest limits of some platforms.
   func compiled_resources(for platforms: [String]) throws -> CompiledResources
   {
      let data = Manifests.strip(merged())
      let where_ = BattleProject.STRUCTURE_PLACE
      let (ruleset, name) = (try compiled_ruleset(), Files.name(of: ruleset.path))
      let texts = BattleTexts(page: page)
      let stats = try BattleStats.stats(data["stats"], ruleset, name, BattleProject.most(\.max_stats), where_, texts)
      let layout: RecordLayout

      do
      {
         layout = try compiled_layout()
      }
      catch
      {
         throw DocumentError("the record layout does not compile: \(words(for: error))")
      }

      var limits = BattlePlatform()
      limits.max_battler_resources = try ResourceEdits.most("battler", targets: platforms)
      limits.max_move_resources = try ResourceEdits.most("move", targets: platforms)
      let turn = try BattleTurn.turn(data["turn"], where_)
      let context = BattleResources.Context(ruleset: ruleset, ruleset_name: name, layout: layout)
      return (try BattleResources.resources(data["resources"], stats, context, turn, limits, where_, texts), context,
              stats)
   }

   /// Makes a change; refuses it with the engine's words when a part compiled before and does not after.
   func keeping<Part, Value>(_ compile: () throws -> Part, _ change: () throws -> Value) throws -> Value
   {
      let was_right = (try? compile()) != nil
      let made = try change()

      guard was_right else
      {
         return made
      }

      do
      {
         _ = try compile()
      }
      catch
      {
         throw DocumentError(words(for: error))
      }

      return made
   }

   /// Makes a change; refuses it with the engine's words when one part, or else the whole data, compiled before and
   /// does not after.
   func guarded<Part, Value>(by compile: () throws -> Part, _ change: () throws -> Value) throws -> Value
   {
      let before = problem_now()
      let made = try keeping(compile, change)

      if before == nil, let problem = problem_now()
      {
         throw DocumentError(problem)
      }

      return made
   }
}
