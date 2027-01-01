/// The reveal rules: which parameters and functions an entry shows once it is seen or caught, or once a counter or the
/// research reaches a value. A preview lists what an entry shows.
final class BestiaryRevealPanel: BestiaryPanel
{
   static let RULES = "rules"
   static let SUBJECTS = "shown"

   private static let ANY_ENTRY = "(any entry)"
   private static let FIRST_CONDITION = "seen"
   private static let NUMBER_WIDTH = 44.0
   private static let WHEN_HINT = "seen | caught | COUNTER>=N | research_level>=N, joined with ',' (all must hold)"

   /// The chosen rule's place, and what was entered for it and not applied yet.
   private(set) var chosen: Int?
   private var ticked: [String]?
   private var when: String?

   private var state = Bestiary.DexState.unseen
   private var counters = ""
   private var entry: String?

   override func view() -> Node
   {
      guard bestiary.function(.reveal) != nil else
      {
         return .column(.label("The bestiary declares no reveal function: every parameter shows.", .muted),
                        button("Add reveal function", "Which parameters an entry shows by its dex state and counters")
                        { [self] in
                           attempt("Add reveal function") { try bestiary.add_function("reveal", kind: "reveal") }
                        },
                        preview)
      }

      let rules = bestiary.reveal_rules
      chosen = rules.isEmpty ? nil : min(chosen ?? 0, rules.count - 1)
      return Node.split(is_horizontal: true, rules_view(rules).with(fills: true),
                        .scroll(.column(chosen.map { rule_view(rules[$0]) }, preview)).with(fills: true))
         .with(fills: true)
   }

   private func choose(_ place: Int?)
   {
      (chosen, ticked, when) = (place, nil, nil)
      refresh()
   }

   // -- the rules ----------------------------------------------------------------------------------------------------

   private func rules_view(_ rules: [JsonObject]) -> Node
   {
      let columns = [DataTable.Column("#", width: BestiaryRevealPanel.NUMBER_WIDTH), DataTable.Column("Shows"),
                     DataTable.Column("When")]
      let rows = rules.enumerated().map { i, rule in
         ["\(i + 1)", BestiaryText.joined(rule.array("params")?.items.map(\.words) ?? []),
          BestiaryText.format(condition: rule["when"])].map { DataTable.Cell($0) }
      }
      let table = DataTable(columns, rows, selected: chosen, select: { [self] in choose($0) })
      let has_one = chosen != nil
      return .column(
         .label("Rules (one naming a parameter shows it when its condition holds; rules naming the same one are " +
                "alternatives)", .muted),
         Node(.table(table)).with(key: BestiaryRevealPanel.RULES, fills: true),
         .row(button("Add rule", "Shows the ticked parameters once seen") { [self] in add() },
              button("Remove", enabled: has_one) { [self] in
                 if let chosen, attempt("Remove rule", { try bestiary.remove_rule(chosen) })
                 {
                    choose(chosen)
                 }
              },
              button("Up", enabled: has_one) { [self] in move(by: -1) },
              button("Down", enabled: has_one) { [self] in move(by: 1) }))
   }

   private func add()
   {
      let shown = ticked ?? chosen.map { bestiary.reveal_rules[$0].texts("params") } ?? []
      var place: Int?
      attempt("Add rule")
      {
         place = try bestiary.add_rule(shown.isEmpty ? Array(bestiary.subjects.prefix(1)) : shown,
                                       when: .string(BestiaryRevealPanel.FIRST_CONDITION))
      }
      place.map { choose($0) }
   }

   private func move(by delta: Int)
   {
      var place: Int?
      chosen.map { from in _ = attempt("Move rule") { place = try bestiary.move_rule(from, by: delta) } }
      place.map { choose($0) }
   }

   private func rule_view(_ rule: JsonObject) -> Node
   {
      let named = ticked ?? rule.texts("params")
      let subjects = bestiary.subjects
      let counters = bestiary.counters
      let list = EntryList(subjects.map { ListEntry($0, $0, ticked: named.contains($0)) }, selected: nil,
                           tick: { [self] name, is_shown in
         ticked = subjects.filter { $0 == name ? is_shown : named.contains($0) }
         refresh()
      }, select: { _ in })
      let text = when ?? BestiaryText.format(condition: rule["when"])
      let known = "Counters (save numbers): \(counters.isEmpty ? "none declared" : counters.joined(separator: ", "))"
      return .column(
         .label("The chosen rule shows"),
         Node(.list(list)).with(key: BestiaryRevealPanel.SUBJECTS, fills: true),
         .text("When", text, placeholder: BestiaryRevealPanel.WHEN_HINT) { [self] in
            when = $0
            refresh()
         },
         .label(known + (bestiary.function(.research) == nil ? ""
                         : "; research_level>=N asks the entry's research level"), .muted),
         .row(button("Apply", "Store the rule's parameters and condition") { [self] in apply(named, text) }))
   }

   private func apply(_ shown: [String], _ text: String)
   {
      if let chosen, attempt("Reveal rule", {
         try bestiary.set_rule(chosen, shown, when: try BestiaryText.condition(text))
      })
      {
         choose(chosen)
      }
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   private var preview: Node
   {
      let keys = bestiary.entry_keys
      entry = entry.flatMap { keys.contains($0) ? $0 : nil }
      return .group("Preview", .column(
         .choice("An entry", Bestiary.DexState.allCases.map(\.rawValue), state.rawValue) { [self] in
            state = Bestiary.DexState(rawValue: $0) ?? .unseen
            refresh()
         },
         .text("Counters", counters, placeholder: "COUNTER=N, ...") { [self] in
            counters = $0
            refresh()
         },
         .choice("Research of", [BestiaryRevealPanel.ANY_ENTRY] + keys, entry ?? BestiaryRevealPanel.ANY_ENTRY)
         { [self] in
            entry = $0 == BestiaryRevealPanel.ANY_ENTRY ? nil : $0
            refresh()
         },
         .label(shown).with(key: "preview")))
   }

   /// What an entry in the preview's state shows and hides.
   private var shown: String
   {
      do
      {
         let found = try bestiary.reveal(state, try BestiaryPanel.counters(counters), entry: entry)

         func names(_ is_shown: Bool) -> String
         {
            let names = found.filter { $0.is_shown == is_shown }.map(\.name)
            return names.isEmpty ? "-" : names.joined(separator: ", ")
         }

         return "Shows: \(names(true))\nHides: \(names(false))"
      }
      catch
      {
         return words(for: error)
      }
   }
}
