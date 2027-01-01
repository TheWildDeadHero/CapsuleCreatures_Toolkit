/// The tabs of the Species page: what the species turns into, its forms, what defeating it gives, and the moves a
/// combination can give it.
///
/// A rule or a form is edited in the rows below its table, which Add and Apply take.
final class SpeciesGrowthTabs
{
   enum Tab: String, CaseIterable
   {
      case transformations, forms, yields, combine_moves

      var title: String
      {
         switch self
         {
            case .transformations: return "Transformations"
            case .forms: return "Forms"
            case .yields: return "Yields"
            case .combine_moves: return "Combine moves"
         }
      }
   }

   /// The keys of the tabs' controls.
   enum Key
   {
      static let RULES = "transformation_rules"
      static let FORMS = "forms"
      static let COMBINE_MOVES = "combine_moves"
      static let PREVIEW_ITEM = "preview_item"
      static let PREVIEW_LEVEL = "preview_rule_level"
      static let TRAINING_LEVEL = "training_level"

      static func rule(_ name: String) -> String { "rule_\(name)" }
      static func form(_ name: String) -> String { "form_\(name)" }
      static func combine(_ name: String) -> String { "combine_\(name)" }
      static func context(_ name: String) -> String { "context_\(name)" }
      static func growth_yield(_ stat: String) -> String { "yield_\(stat)" }
   }

   static let TABLE_HEIGHT = 140.0
   private static let HEIGHT = 380.0

   unowned let panel: SpeciesPanel
   private var tab = Tab.transformations
   private var species = ""

   // What the rows below the tables hold.
   var rule = SpeciesRuleDraft()
   var rule_row: Int?
   var form = SpeciesFormDraft()
   var form_row: Int?
   var combine_row: Int?
   var combine_move: String?

   // What the previews ask.
   var trigger = GrowthEdits.TRIGGERS[0]
   var preview_item: String?
   var preview_level = 1
   var preview_context: [String: Json] = [:]
   var preview_roles = ""
   var training_level = 1

   var project: BattleProject { panel.project }

   init(_ panel: SpeciesPanel)
   {
      self.panel = panel
   }

   func view(_ species: String) -> Node
   {
      if species != self.species
      {
         self.species = species
         rule_row = nil
         form_row = nil
         combine_row = nil
      }

      let content: Node

      switch tab
      {
         case .transformations: content = transformations(species)
         case .forms: content = forms(species)
         case .yields: content = yields(species)
         case .combine_moves: content = combine_moves(species)
      }

      let tabs = Tab.allCases.map { Tabs.Tab($0.rawValue, $0.title) }
      return Node(.tabs(Tabs(tabs, selected: tab.rawValue, content: content.with(key: tab.rawValue)) { [weak self] in
         self?.tab = Tab(rawValue: $0) ?? .transformations
         self?.panel.refresh()
      })).with(height: SpeciesGrowthTabs.HEIGHT)
   }

   /// A box for each event that can start a rule.
   func trigger_boxes(_ ticked: Set<String>, key: @escaping (String) -> String,
                      _ set: @escaping (Set<String>) -> Void) -> Node
   {
      return .row([.label("On")] + GrowthEdits.TRIGGERS.map { trigger in
         .check(trigger, ticked.contains(trigger)) { [weak self] is_on in
            set(is_on ? ticked.union([trigger]) : ticked.subtracting([trigger]))
            self?.panel.refresh()
         }.with(key: key(trigger))
      })
   }

   /// A change of a draft, which the page then shows.
   func keep(_ change: () -> Void)
   {
      change()
      panel.refresh()
   }

   // -- what defeating it gives ---------------------------------------------------------------------------------------

   private func yields(_ species: String) -> Node
   {
      let rows = (try? GrowthEdits.yields(project, species)) ?? []
      let most = max(1, project.level_max)
      training_level = min(training_level, most)

      let fields = rows.map { row -> Node in
         let tip = "species field \(row.field)\(row.own ? "" : " (the field's default)")"
         return .number(row.stat, row.value.integer ?? 0, 0...max(0, row.max)) { [weak self] in
            self?.set_yield(species, row, $0)
         }.with(key: Key.growth_yield(row.stat), tip: tip)
      }

      return .column(
         .label("What defeating this species gives each stat of everyone sharing its experience (Structure > Growth " +
                "& training: the gain formula, the caps, the yield fields).", .muted),
         .row(fields.isEmpty ? [.label("no yields (Structure > Growth & training)", .muted)] : fields),
         .row(.label("Defeated by a creature of level"),
              .number("Defeated by a creature of level", training_level, 1...most) { [weak self] level in
                 self?.keep { self?.training_level = level }
              }.with(key: Key.TRAINING_LEVEL, label_hidden: true),
              .label(training_text(species))))
   }

   private func training_text(_ species: String) -> String
   {
      do
      {
         let result = try GrowthPreview.training(project, foe: species, level: training_level)
         let gains = zip(result.stats, result.gain).filter { $0.1 != 0 }.map { "\($0) +\($1)" }
         return gains.isEmpty ? "nothing" : gains.joined(separator: ", ")
      }
      catch
      {
         return "(\(words(for: error)))"
      }
   }

   private func set_yield(_ species: String, _ row: GrowthEdits.Yield, _ value: Int)
   {
      if row.value != .int(value)
      {
         panel.change("Set yield") { _ = try GrowthEdits.set_yield(project, species, row.stat, value) }
      }
   }

   // -- the moves a combination gives ---------------------------------------------------------------------------------

   private func combine_moves(_ species: String) -> Node
   {
      let given = panel.entry?.array(BattleEntries.COMBINE_MOVES_KEY)?.texts ?? []
      let moves = project.names_of("moves")
      combine_row = combine_row.flatMap { given.indices.contains($0) ? $0 : nil }
      combine_move = BattlePanel.kept(combine_move, in: moves)

      // A move can be listed twice in damaged data, so the places tell them apart.
      let list = EntryList(given.enumerated().map { ListEntry(String($0.offset), $0.element) },
                           selected: combine_row.map { String($0) }) { [weak self] id in
         self?.keep { self?.combine_row = Int(id) }
      }
      let is_picked = combine_row != nil

      return .column(
         .label("Moves a combination may teach a result of this species (Structure > Combination: a method's " +
                "combine_moves source).", .muted),
         Node(.list(list)).with(key: Key.COMBINE_MOVES, height: SpeciesGrowthTabs.TABLE_HEIGHT),
         .row(.choice(panel.word("move"), moves, combine_move) { [weak self] name in
                 self?.keep { self?.combine_move = name }
              }.with(key: Key.combine("move")),
              .button("Add") { [weak self] in self?.add_combine_move(given) }
                 .with(key: Key.combine("add"), tip: "Add the move at the end",
                       enabled: combine_move.map { !given.contains($0) } ?? false),
              .button("Remove") { [weak self] in self?.remove_combine_move(given) }
                 .with(key: Key.combine("remove"), tip: "Remove the selected move", enabled: is_picked),
              .button("Up") { [weak self] in self?.move_combine_move(given, by: -1) }
                 .with(key: Key.combine("up"), enabled: is_picked),
              .button("Down") { [weak self] in self?.move_combine_move(given, by: 1) }
                 .with(key: Key.combine("down"), enabled: is_picked)))
   }

   private func set_combine_moves(_ moves: [String])
   {
      panel.set_field(BattleEntries.COMBINE_MOVES_KEY, moves.isEmpty ? .null : .strings(moves),
                      label: "Set combine moves")
   }

   private func add_combine_move(_ given: [String])
   {
      if let combine_move
      {
         set_combine_moves(given + [combine_move])
      }
   }

   private func remove_combine_move(_ given: [String])
   {
      if let row = combine_row
      {
         set_combine_moves(given.enumerated().filter { $0.offset != row }.map(\.element))
      }
   }

   private func move_combine_move(_ given: [String], by delta: Int)
   {
      guard let row = combine_row, given.indices.contains(row + delta) else
      {
         return
      }

      var moved = given
      moved.swapAt(row, row + delta)
      combine_row = row + delta
      set_combine_moves(moved)
   }
}
