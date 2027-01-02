/// Who leads the party when a wild creature is met, and the logic that changes the encounter.
final class EncounterRulesPanel: BattlePanel
{
   /// The words of the page's controls, and the keys of those without a word of their own.
   enum Label
   {
      static let LEAD = "Leads when"
      static let CLEAR_LEAD = "Clear lead rule"
      static let HOOK_MEMBER = "Hooks' member when"
      static let CLEAR_HOOK_MEMBER = "Clear hooks' member rule"
      static let PARTY = "Preview with"
      static let LOGIC = "Logic…"
      static let ADD = "Add global rule…"
      static let HANDLERS = "handlers"
   }

   private static let TABLE_HEIGHT = 200.0

   /// The picked row of the logic's table, and the party of the preview.
   private var handler: Int?
   private var party: String?

   override var id: String { "encounter_rules" }
   override var title: String { "Encounter rules" }
   override var group: BattleGroup { .structure }

   /// The logic that runs at an encounter; none while a source does not parse.
   private var handlers: [EncounterRuleEdits.Handler] { (try? EncounterRuleEdits.handlers(project)) ?? [] }

   override func view() -> Node
   {
      let note = "When the walker meets a creature, the global rules run their `on encounter` handlers, then the " +
                 "lead's passive and held item (before the pick: the rate, the level range, a bias, a skip); after " +
                 "the pick `on encounter_made` may re-roll or block it. The ruleset's encounter_rate and " +
                 "encounter_level pipelines turn the result into the odds and the level."
      let stated = (try? EncounterRuleEdits.pipelines(project))?.entries.map { name, is_own in
         "\(name) (\(is_own ? "the ruleset" : "engine default"))"
      } ?? []
      let has_handler = handler.map(handlers.indices.contains) == true

      return .column(
         .label(note, .muted),
         .group("Lead", lead),
         .label("Pipelines: \(stated.joined(separator: ", "))"),
         .label("Logic running the encounter hooks, in run order"),
         table,
         .row(.button(Label.LOGIC) { [weak self] in self?.handler.map { self?.show_logic($0) } }
                 .with(tip: "Show the selected owner on Logic > Effects", enabled: has_handler),
              .button(Label.ADD) { [weak self] in self?.add_global_rule() }
                 .with(tip: "A game rule with an empty `on encounter` handler (runs before the lead's)")),
         compile_line)
   }

   // -- the lead -----------------------------------------------------------------------------------------------------

   private var lead: Node
   {
      let names = EncounterRuleEdits.party_names(project)
      party = BattlePanel.kept(party, in: names)

      return .column(
         .label("Leads: \(EncounterRuleEdits.describe(project, .lead)) (its level and the global rules); passive " +
                "and held item: \(EncounterRuleEdits.describe(project, .hook_member))"),
         rule(.lead, Label.LEAD, "(none: the first member that can battle leads), e.g. level >= 5", "Lead rule",
              "State the lead rule", clear: Label.CLEAR_LEAD, "The first member that can battle leads"),
         rule(.hook_member, Label.HOOK_MEMBER,
              "(none: the lead's passive and held item run the hooks), e.g. 1 for the first slot even when fainted",
              "Hooks' member rule", "State which member's passive and held item run the encounter hooks",
              clear: Label.CLEAR_HOOK_MEMBER, "The lead runs them"),
         .row(.choice(Label.PARTY, names, party)
              { [weak self] in
                 self?.party = $0
                 self?.refresh()
              }.with(enabled: !names.isEmpty),
              .label(preview)))
   }

   private func rule(_ rule: EncounterRuleEdits.Rule, _ label: String, _ placeholder: String, _ step: String,
                     _ tip: String, clear: String, _ clear_tip: String) -> Node
   {
      let given = EncounterRuleEdits.rule(project, rule)

      return .row(
         .text(label, given ?? "", placeholder: placeholder)
         { [weak self] text in
            if text.trimmed != given ?? ""
            {
               self?.set(rule, text, step)
            }
         }.with(tip: tip, fills: true),
         .button(clear) { [weak self] in self?.set(rule, nil, clear) }.with(tip: clear_tip, enabled: given != nil))
   }

   private func set(_ rule: EncounterRuleEdits.Rule, _ when: String?, _ label: String)
   {
      change(label) { try EncounterRuleEdits.set_rule(project, rule, when) }
   }

   /// Who of the picked party leads, and who runs the hooks when that is another member.
   private var preview: String
   {
      guard let party else
      {
         return "(no parties)"
      }

      do
      {
         let slot = try EncounterRuleEdits.preview(project, party)
         let hooks = try EncounterRuleEdits.preview(project, party, .hook_member)
         let members = project.rows("parties").first { $0.text("name") == party }?.objects("members") ?? []
         let shown = { (slot: Int) -> String in
            let species = members.indices.contains(slot) ? members[slot].text("species") : nil
            return "member \(slot) (\(species ?? "?"))"
         }

         let leads = slot.map { "\(shown($0)) leads" } ?? "nobody leads"
         let runs = hooks.map { "; \(shown($0)) runs the hooks" } ?? "; nobody runs the hooks"
         return hooks == slot ? leads : leads + runs
      }
      catch
      {
         return "(no preview: \(words(for: error)))"
      }
   }

   // -- the logic ----------------------------------------------------------------------------------------------------

   private var table: Node
   {
      let rows = handlers.map { ["\($0.kind) \($0.name)", "on \($0.hook)", $0.file].map { DataTable.Cell($0) } }
      let columns = [DataTable.Column("Owner"), DataTable.Column("Hook"), DataTable.Column("Source")]
      let table = DataTable(columns, rows, selected: handler,
                            select: { [weak self] in
                               self?.handler = $0
                               self?.refresh()
                            },
                            activate: { [weak self] in self?.show_logic($0) })
      return Node(.table(table)).with(key: Label.HANDLERS, fills: true, height: EncounterRulesPanel.TABLE_HEIGHT)
   }

   private func show_logic(_ row: Int)
   {
      let handlers = handlers

      if handlers.indices.contains(row)
      {
         open_logic("\(handlers[row].kind):\(handlers[row].name)")
      }
   }

   private func add_global_rule()
   {
      if let name = ask("Add global rule")
      {
         step("Add global rule") { _ = try EncounterRuleEdits.add_global_rule(project, name) }
      }
   }
}
