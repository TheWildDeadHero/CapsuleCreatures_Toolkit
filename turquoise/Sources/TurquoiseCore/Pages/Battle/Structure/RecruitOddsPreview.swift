/// The odds of recruiting a creature for a situation the user picks, computed as the engine does it.
final class RecruitOddsPreview
{
   private static let PERCENT = 100
   private static let START_HP = 50
   private static let START_LEVEL = 10

   private unowned let page: BattlePanel
   private var species: String?
   private var hp = START_HP
   private var item: String?
   private var status: String?
   private var level = START_LEVEL

   /// The addend to the rate the user gave, or nil for the item's own.
   private var rate_bonus: Int?

   init(_ page: BattlePanel) { self.page = page }

   private var project: BattleProject { page.project }

   func view() -> Node
   {
      let (species_names, items) = (project.names_of("species"), RecruitEdits.items(project))
      let bonuses = RecruitEdits.section(project).child("status_bonus") ?? JsonObject()
      let chosen_item = BattlePanel.kept(item, in: items)
      let own = chosen_item.flatMap { RecruitEdits.call(project, $0)?.rate }.flatMap { Int($0) } ?? 0
      let range = RecruitEdits.RATE_BONUS_RANGE

      species = BattlePanel.kept(species, in: species_names)
      item = chosen_item
      status = BattlePanel.kept(status, in: bonuses.keys)

      return .group("Odds preview (recruit_odds)", .column(
         .choice("Species", species_names, species) { [weak self] in self?.update(\.species, $0) },
         .number("HP (percent)", hp, 1...RecruitOddsPreview.PERCENT) { [weak self] in self?.update(\.hp, $0) },
         .choice("Item", items, item) { [weak self] in
            // Another item brings its own addend.
            self?.rate_bonus = nil
            self?.update(\.item, $0)
         },
         .number("Rate bonus", rate_bonus ?? own, range.lo...range.hi) { [weak self] in self?.update(\.rate_bonus, $0) }
            .with(tip: "recruit_odds' rate_bonus: what `recruit holder BONUS rate N` adds to the rate"),
         .choice("Status", bonuses.keys, status) { [weak self] in self?.update(\.status, $0) },
         .number("Levels", level, 1...RecruitOddsPreview.PERCENT) { [weak self] in self?.update(\.level, $0) },
         odds(rate_bonus ?? own, bonuses)))
   }

   private func update<Value>(_ path: ReferenceWritableKeyPath<RecruitOddsPreview, Value>, _ value: Value)
   {
      self[keyPath: path] = value
      page.refresh()
   }

   private func odds(_ rate_bonus: Int, _ bonuses: JsonObject) -> Node?
   {
      guard RecruitEdits.is_stated(project), let species else
      {
         return nil
      }

      do
      {
         let bonus = item.flatMap { RecruitEdits.call(project, $0)?.bonus }.flatMap { Int($0) } ?? 0
         let inputs = ["target_hp": hp, "target_max_hp": RecruitOddsPreview.PERCENT,
                       "recruit_rate": try RecruitEdits.species_rate(project, species), "bonus": bonus,
                       "status_bonus": status.flatMap(bonuses.integer) ?? 0, "target_level": level,
                       "user_level": level, "rate_bonus": rate_bonus]
         return .label(try RecruitEdits.odds(project, inputs).text)
      }
      catch
      {
         return .label(words(for: error), .error)
      }
   }
}
