/// The field actions: moves used outside battle, on what, by whom and what they run.
final class FieldActionsPanel: RecordListPanel
{
   /// The words of the page's controls, and the keys of those without a word of their own.
   enum Label
   {
      static let LABEL = "Label"
      static let CHECK = "Check"
      static let APPLY = "Apply"
      static let TARGET = "Used on"
      static let TARGET_NAME = "Named"
      static let ASK = "Asks first (yes / no), then runs the script"
      static let EGGS = "Eggs may use it"
      static let PROMPT = "Question"
      static let SCRIPT = "Runs"
      static let PARTY = "Party"
      static let REQUIRES = "requires"
   }

   /// How a line break is typed into the one-line question.
   private static let LINE_BREAK = "\\n"
   private static let CHECK_OK = "The engine takes it."

   /// The requirement being typed, and what the engine says about it.
   private let requirement = TypedExpression()
   private var verdict = ""

   /// A kind of target that is picked but has no name yet.
   private var new_target: String?
   private var party: String?

   override var id: String { "field_actions" }
   override var title: String { "Field actions" }
   override var record_word: String { "field action" }
   override var name_question: String { "Name (lower case):" }
   override var remove_tip: String { "Remove it" }
   override var rename_tip: String { "Rename it; the game's scripts follow" }
   override var names: [String] { FieldActionEdits.names(project) }

   override var note: String
   {
      return "A field action is a move used outside battle. When the walker faces its target (water, a bush) the " +
             "first party member its requirement holds for uses it: it asks first if it asks, then runs its script " +
             "(the member's party slot in \(FieldActionEdits.MEMBER_VARIABLE)). Menu actions (a map tag, or none) " +
             "are used from the party menu. Requirements read the member (level, knows.MOVE, passive == " +
             "passive.NAME, species.FIELD) and the game state (flag.NAME, var.NAME: a badge, a story step)."
   }

   override func clear_picks()
   {
      requirement.drop()
      verdict = ""
      new_target = nil
   }

   override func form(_ name: String) throws -> Node
   {
      guard let row = FieldActionEdits.rows(project).first(where: { $0.name == name }) else
      {
         return .column()
      }

      let project = project
      let question = row.ask_script.isEmpty ? "" : ", question script \(row.ask_script)"

      return .column(
         .text(Label.LABEL, row.label)
         { [weak self] text in
            self?.set { try FieldActionEdits.set_label(project, $0, text) }
         },
         requirement_field(row),
         target(row),
         .check(Label.ASK, row.ask)
         { [weak self] is_on in
            self?.set { try FieldActionEdits.set_ask(project, $0, is_on) }
         },
         .check(Label.EGGS, try EggEdits.takes_eggs(project, .field_actions, name))
         { [weak self] is_on in
            self?.set { try EggEdits.set_takes_eggs(project, .field_actions, $0, is_on) }
         },
         .text(Label.PROMPT, row.prompt.replacingOccurrences(of: "\n", with: FieldActionsPanel.LINE_BREAK))
         { [weak self] text in
            let prompt = text.replacingOccurrences(of: FieldActionsPanel.LINE_BREAK, with: "\n")
            self?.set { try FieldActionEdits.set_prompt(project, $0, prompt) }
         }.with(tip: "\(FieldActionsPanel.LINE_BREAK) breaks the line; at most \(FieldActionEdits.MAX_PROMPT) " +
                     "characters", enabled: row.ask),
         .text(Label.SCRIPT, row.script, names: FieldActionEdits.script_names(project)["script"] ?? [])
         { [weak self] script in
            if !script.is_blank, script.trimmed != row.script
            {
               self?.set { try FieldActionEdits.set_script(project, $0, script.trimmed) }
            }
         },
         .label("Script names: member variable \(FieldActionEdits.MEMBER_VARIABLE)\(question)"),
         .group("Who uses each action (one of the battle's parties, no game state)", preview))
   }

   // -- the requirement ----------------------------------------------------------------------------------------------

   private func requirement_field(_ row: FieldActionEdits.Row) -> Node
   {
      let is_good = verdict == FieldActionsPanel.CHECK_OK

      return .column(
         .row(.label("Requires"),
              requirement.field(Label.REQUIRES, row.requires,
                                placeholder: "(none: any member), e.g. knows.tide_slam && flag.badge_1",
                                words: FieldActionEdits.requirement_words(project)),
              .button(Label.CHECK) { [weak self] in
                 self?.check(row)
                 self?.refresh()
              }.with(tip: "The engine's checks; nothing changes"),
              .button(Label.APPLY) { [weak self] in self?.apply(row) }.with(tip: "State the requirement")),
         verdict.isEmpty ? nil : .label(verdict, is_good ? .muted : .error))
   }

   /// Asks the engine about the typed requirement; says whether it takes it.
   @discardableResult
   private func check(_ row: FieldActionEdits.Row) -> Bool
   {
      let text = requirement.text(over: row.requires)
      let problem = FieldActionEdits.requirement_problem(project, row.name, text)
      verdict = problem ?? FieldActionsPanel.CHECK_OK
      return problem == nil
   }

   private func apply(_ row: FieldActionEdits.Row)
   {
      let text = requirement.text(over: row.requires)

      if check(row), text.trimmed != row.requires
      {
         set { try FieldActionEdits.set_requires(project, $0, text) }
      }

      refresh()
   }

   // -- the target ---------------------------------------------------------------------------------------------------

   private func target(_ row: FieldActionEdits.Row) -> Node
   {
      let kind = new_target ?? row.target
      let name = kind == row.target ? row.target_name : ""
      let choices = FieldActionEdits.target_choices(project, kind)

      return .row(
         .choice(Label.TARGET, FieldActionEdits.TARGETS, kind) { [weak self] in self?.pick_target(row, $0) },
         kind == FieldActionEdits.MENU_TARGET
            ? .text(Label.TARGET_NAME, "") { _ in }.with(enabled: false)
            : .text(Label.TARGET_NAME, name, names: choices) { [weak self] in self?.set_target(row, kind, $0) }
                 .with(fills: true))
   }

   /// Takes a kind of target with the game's first name for it; without one it waits for a name.
   private func pick_target(_ row: FieldActionEdits.Row, _ kind: String)
   {
      if kind == FieldActionEdits.MENU_TARGET
      {
         set_target(row, kind, "")
      }
      else if let name = FieldActionEdits.target_choices(project, kind).first
      {
         set_target(row, kind, name)
      }
      else
      {
         new_target = kind
         refresh()
      }
   }

   private func set_target(_ row: FieldActionEdits.Row, _ kind: String, _ given: String)
   {
      let name = given.trimmed
      let is_menu = kind == FieldActionEdits.MENU_TARGET

      if !is_menu && name.isEmpty || (kind, name) == (row.target, row.target_name)
      {
         new_target = nil
         refresh()
         return
      }

      set
      {
         try FieldActionEdits.set_target(project, $0, kind, name.isEmpty ? nil : name)
         new_target = nil
      }
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   private var preview: Node
   {
      let names = EncounterRuleEdits.party_names(project)
      party = BattlePanel.kept(party, in: names)

      return .column(
         .choice(Label.PARTY, names, party)
         { [weak self] in
            self?.party = $0
            self?.refresh()
         }.with(enabled: !names.isEmpty),
         .label(party.map(users) ?? "(no parties)"))
   }

   /// Who of a party would use each action.
   private func users(_ party: String) -> String
   {
      do
      {
         let records = try FieldActionEdits.party_records(project, party)
         let lines = try FieldActionEdits.preview(project, records).entries.map { name, slot in
            "\(name): " + (slot.map { "member \($0) (\(records[$0].text("species") ?? "?"))" } ?? "nobody")
         }
         return lines.joined(separator: "\n")
      }
      catch
      {
         return "(no preview: \(words(for: error)))"
      }
   }

   // -- the list -----------------------------------------------------------------------------------------------------

   override func add_record()
   {
      let title = "Add field action"
      let scripts = FieldActionEdits.script_names(project)["script"] ?? []

      if let name = ask(title, name_question),
         let script = ask_pick(title, "Script it runs:", scripts, takes_others: true)
      {
         add(name) { try FieldActionEdits.add(project, name, script: script, at: $0) }
      }
   }

   override func remove(_ name: String) throws { try FieldActionEdits.remove(project, name) }

   override func rename(_ name: String, to new: String) throws
   {
      _ = try FieldActionEdits.rename(project, name, to: new)
   }

   override func move(_ name: String, by delta: Int) throws
   {
      try FieldActionEdits.move(project, name, by: delta)
   }
}
