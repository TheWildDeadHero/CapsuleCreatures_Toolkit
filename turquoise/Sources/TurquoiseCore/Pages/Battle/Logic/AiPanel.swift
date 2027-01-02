/// The AI page: the battle's AI profiles and the lists of rules each of them has.
///
/// Every list stands in the order the engine runs it. A number a rule leaves out is the engine's own and can be put
/// back to it; renaming a profile also renames it in the parties and bench scenarios that name it.
final class AiPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let PROFILES = "profiles"
      static let USERS = "used by"
      static let MIGRATE = "Migrate AI flags"

      /// The boxes around the profiles and around each list of rules.
      static let PROFILE_BOX = "Profiles"

      static func box(_ list: AiEdits.List) -> String { AiPanel.TITLES[list]! }
   }

   /// What is picked in a list of rules.
   private struct Picks
   {
      /// The picked rule's place.
      var index: Int?

      /// The rule to add.
      var rule: String
   }

   private static let NOTE =
      "An AI party names a profile (Content > Parties); a party naming none, a party of records and an unowned one " +
      "use the default profile. The scoring rules run in order for every usable move and target (only a noise rule " +
      "draws); the switching rules run once the best move is known, the first that says so switching out. A hook " +
      "rule runs the effect hook ai_score of the move, the user's owners and the target's. The item-use rules run " +
      "last: below_hp uses the item on the AI's own battler below a share of its HP, hook when the item's own " +
      "ai_score beats the best move by its margin; the party carries the items (Content > Parties)."
   private static let TITLES: [AiEdits.List: String] = [.scoring: "Scoring rules", .switching: "Switching rules",
                                                        .items: "Item-use rules"]
   private static let DEFAULT_MARK = " (default)"
   private static let PROFILES_WIDTH = 240.0
   private static let INDEX_WIDTH = 40.0
   private static let RULE_WIDTH = 140.0

   /// The picked profile's name.
   private var selected: String?
   private var picks: [AiEdits.List: Picks] = [:]

   override var id: String { "ai" }
   override var title: String { "AI" }
   override var group: BattleGroup { .logic }
   override var own_document: Document { project.battle }

   override func pick(_ entry: String) -> Bool
   {
      guard AiEdits.names(project).contains(entry) else
      {
         return false
      }

      select(entry)
      return true
   }

   private func select(_ name: String?)
   {
      show(name)
      refresh()
   }

   private func show(_ name: String?)
   {
      selected = name

      for list in AiEdits.List.allCases
      {
         picks[list]?.index = nil
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      let names = AiEdits.names(project)
      let kept = BattlePanel.kept(selected, in: names)

      if kept != selected
      {
         show(kept)
      }

      let hook = AiEdits.hook
      let verdicts = hook.results.isEmpty ? "none" : hook.results.sorted().joined(separator: ", ")
      let users = selected.map { AiEdits.users(project, $0) } ?? []
      let lists = selected.map { name in AiEdits.List.allCases.map { rules_view(name, $0) } } ?? []

      return .column(
         .label(AiPanel.NOTE, .muted),
         .split(is_horizontal: true, .group(Key.PROFILE_BOX, profiles_view(names)).with(width: AiPanel.PROFILES_WIDTH),
                .column(lists + [
                   .label(selected.map { "\($0) is used by: " + (users.isEmpty ? "no party" :
                                                                 users.joined(separator: ", ")) } ?? "")
                      .with(key: Key.USERS)])
                   .with(fills: true)).with(fills: true),
         .label("Hook \(hook.name): \(hook.binds). Verdicts: \(verdicts); pure: reads, modify and block only.", .muted),
         compile_line)
   }

   private func profiles_view(_ names: [String]) -> Node
   {
      let default_name = AiEdits.default_name(project)
      let entries = names.map { ListEntry($0, $0 + ($0 == default_name ? AiPanel.DEFAULT_MARK : "")) }
      let list = EntryList(entries, selected: selected) { [weak self] in self?.select($0) }
      let has_profile = selected != nil
      let is_first = selected == names.first
      let is_last = selected == names.last

      return .column(
         Node(.list(list)).with(key: Key.PROFILES, fills: true),
         .row(.button("Add…") { [weak self] in self?.add_profile(like: nil) }
                 .with(tip: "A new profile (the engine's implicit rules)"),
              .button("Copy…") { [weak self] in self?.add_profile(like: self?.selected) }
                 .with(tip: "A copy of this profile", enabled: has_profile)),
         .row(.button("Rename…") { [weak self] in self?.rename_profile() }
                 .with(tip: "Parties and bench scenarios follow", enabled: has_profile),
              .button("Remove") { [weak self] in self?.remove_profile() }
                 .with(tip: "Refused while a party names it", enabled: has_profile)),
         .row(.button("Up") { [weak self] in self?.move_profile(by: -1) }.with(enabled: has_profile && !is_first),
              .button("Down") { [weak self] in self?.move_profile(by: 1) }.with(enabled: has_profile && !is_last),
              .button("Default") { [weak self] in self?.set_default() }
                 .with(tip: "The profile of parties naming none", enabled: has_profile)),
         AiEdits.flag_parties(project).isEmpty ? nil : .button(Key.MIGRATE) { [weak self] in self?.migrate_flags() }
            .with(tip: "Turn the parties' former AI flags into profiles"))
   }

   private func rules_view(_ name: String, _ list: AiEdits.List) -> Node
   {
      let rows = (try? AiEdits.rules(project, name, list)) ?? []
      var pick = picks[list] ?? Picks(index: nil, rule: list.rules[0])
      pick.index = pick.index.flatMap { rows.isEmpty ? nil : min($0, rows.count - 1) }
      picks[list] = pick

      let columns = [DataTable.Column("#", width: AiPanel.INDEX_WIDTH),
                     DataTable.Column("Rule", width: AiPanel.RULE_WIDTH), DataTable.Column("Numbers")]
      let cells = rows.map { row in
         [String(row.index), row.rule, AiPanel.numbers(row)].map { DataTable.Cell($0) }
      }
      let table = DataTable(columns, cells, selected: pick.index, select: { [weak self] in
         self?.picks[list]?.index = $0
         self?.refresh()
      })

      return .group(Key.box(list), .column(
         Node(.table(table)).with(key: list.rawValue, fills: true),
         .row(.choice("", list.rules, pick.rule) { [weak self] in
                 self?.picks[list]?.rule = $0
                 self?.refresh()
              },
              .button("Add") { [weak self] in self?.add_rule(list) }.with(tip: "Add the rule after the selected one"),
              .button("Remove") { [weak self] in self?.remove_rule(list) }.with(enabled: pick.index != nil),
              .button("Up") { [weak self] in self?.move_rule(list, by: -1) }
                 .with(tip: "Runs earlier", enabled: pick.index != nil),
              .button("Down") { [weak self] in self?.move_rule(list, by: 1) }
                 .with(tip: "Runs later", enabled: pick.index != nil)),
         pick.index.map { numbers_view(list, rows[$0]) })).with(fills: true)
   }

   /// A rule's item and numbers in one line; those the engine gives are marked.
   private static func numbers(_ row: AiEdits.Row) -> String
   {
      let numbers = row.args.entries.filter { !$0.1.is_null }.map { name, value in
         "\(name) \(value.words)" + (row.stated.contains(name) ? "" : DEFAULT_MARK)
      }
      let text = numbers.joined(separator: ", ")
      return [row.item, text.isEmpty ? nil : text].compactMap { $0 }.joined(separator: "; ")
   }

   private func numbers_view(_ list: AiEdits.List, _ row: AiEdits.Row) -> Node
   {
      let arguments = (try? AiEdits.arguments(list, row.rule)) ?? []
      let choices = AiEdits.item_choices(project)
      let item = list != .items ? nil : Node.choice("item", choices, row.item) { [weak self] item in
         self?.change_rule(list, "Set AI rule item") { try AiEdits.set_item($0, $1, $2, item) }
      }
      let numbers = arguments.map { argument -> Node in
         let (name, range) = (argument.name, argument.range)
         let value = row.args[name]?.integer ?? argument.missing ?? range.lo
         let rest = argument.missing.map { "; the engine's default \($0)" } ?? "; none stated: not used"

         return .row(
            .number(name, value, range.lo...range.hi) { [weak self] in self?.set_number(list, name, $0) }
               .with(tip: "\(range.lo) to \(range.hi)\(rest)"),
            .button("default") { [weak self] in self?.set_number(list, name, nil) }
               .with(key: "default \(name)", tip: "Back to the engine's default", enabled: row.stated.contains(name)))
      }

      return .column([item].compactMap { $0 } + numbers)
   }

   // -- changes of the rules -----------------------------------------------------------------------------------------

   /// Changes the picked rule of a list.
   @discardableResult
   private func change_rule(_ list: AiEdits.List, _ label: String,
                            _ work: (BattleProject, _ profile: String, _ index: Int) throws -> Void) -> Bool
   {
      guard let selected, let index = picks[list]?.index else
      {
         return false
      }

      return change(label) { try work(project, selected, index) }
   }

   private func add_rule(_ list: AiEdits.List)
   {
      guard let selected, let pick = picks[list] else
      {
         return
      }

      let place = pick.index.map { $0 + 1 } ?? (try? AiEdits.rules(project, selected, list).count) ?? 0

      if change("Add AI rule", { try AiEdits.add_rule(project, selected, pick.rule, list, at: place) })
      {
         picks[list]?.index = place
         refresh()
      }
   }

   private func remove_rule(_ list: AiEdits.List)
   {
      change_rule(list, "Remove AI rule") { try AiEdits.remove_rule($0, $1, $2, list) }
   }

   private func move_rule(_ list: AiEdits.List, by delta: Int)
   {
      guard let selected, let index = picks[list]?.index,
            (try? AiEdits.rules(project, selected, list))?.indices.contains(index + delta) == true else
      {
         return
      }

      if change_rule(list, "Move AI rule", { try AiEdits.move_rule($0, $1, $2, by: delta, list) })
      {
         picks[list]?.index = index + delta
         refresh()
      }
   }

   private func set_number(_ list: AiEdits.List, _ name: String, _ value: Int?)
   {
      change_rule(list, "Set AI rule") { try AiEdits.set_number($0, $1, $2, name, value, list) }
   }

   // -- changes of the profiles --------------------------------------------------------------------------------------

   private func add_profile(like other: String?)
   {
      guard let name = ask("Add AI profile") else
      {
         return
      }

      let place = selected.flatMap { AiEdits.names(project).firstIndex(of: $0) }.map { $0 + 1 }

      if change("Add AI profile", { try AiEdits.add(project, name, like: other, at: place) })
      {
         select(name)
      }
   }

   private func remove_profile()
   {
      if let selected, change("Remove AI profile", { try AiEdits.remove(project, selected) })
      {
         select(nil)
      }
   }

   private func rename_profile()
   {
      guard let old = selected, let name = ask("Rename AI profile", "New name:", start: old), name != old else
      {
         return
      }

      if change("Rename AI profile", { _ = try AiEdits.rename(project, old, to: name) })
      {
         selected = name
         refresh()
      }
   }

   private func move_profile(by delta: Int)
   {
      if let selected
      {
         change("Move AI profile") { try AiEdits.move(project, selected, by: delta) }
      }
   }

   private func set_default()
   {
      if let selected
      {
         change("Default AI profile") { try AiEdits.set_default(project, selected) }
      }
   }

   private func migrate_flags()
   {
      change("Migrate AI flags") { _ = try AiEdits.migrate_flags(project) }
   }
}
