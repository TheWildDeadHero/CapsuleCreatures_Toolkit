/// The combination methods: what each takes, what it gives and what the result keeps of its inputs.
final class CombinationPanel: RecordListPanel
{
   /// The page's tabs.
   enum Tab: String, CaseIterable
   {
      case method = "Method"
      case slots = "Slots"
      case tables = "Tables"
      case rules = "Rules"
      case moves = "Moves"
      case messages = "Messages"
   }

   /// The pages of what the result inherits.
   enum Inherited: String, CaseIterable
   {
      case moves = "Inherited moves"
      case lists = "Other lists"
   }

   static let NO_MESSAGE = "(none)"
   static let GRID_HEIGHT = 190.0

   var tab = Tab.method
   var inherited = Inherited.moves

   /// What is picked inside the method: a table, a rule's place and a list's role.
   var table_name: String?
   var rule = 0
   var list_role: String?

   /// The preview's inputs.
   var preview = CombinationPreview()

   override var id: String { "combination" }
   override var title: String { "Combination" }
   override var record_word: String { "combination method" }
   override var name_question: String { "Name (lower case):" }
   override var remove_tip: String { "Remove it (refused while effect logic or a script names it)" }
   override var rename_tip: String { "Rename it; the effect logic and the game's scripts follow" }
   override var names: [String] { CombineEdits.names(project) }

   override var note: String
   {
      return "A combination method makes one creature out of others, items from the bag, or both: a script runs it " +
             "(`combine open NAME`), the player picks the inputs, each slot's requirement must hold, then the first " +
             "result rule that matches names the result (none: refused; or one is picked among all that match). Its " +
             "level, its moves and what the inputs leave it (the `on combine` logic: inherit ...) follow; consumed " +
             "inputs go once it is placed."
   }

   override func clear_picks() { (table_name, rule, list_role) = (nil, 0, nil) }

   override func form(_ name: String) throws -> Node
   {
      let method = try CombineEdits.method(project, name)
      let row = try CombineEdits.rows(project).first { $0.name == name }
      let users = try (row?.users ?? []) + CombineEdits.script_users(project, name)

      let tabs = Tabs(Tab.allCases.map { Tabs.Tab($0.rawValue, $0.rawValue) }, selected: tab.rawValue,
                      content: .column(try content(name, method, row)).with(key: tab.rawValue))
      { [weak self] in
         self?.tab = Tab(rawValue: $0) ?? .method
         self?.refresh()
      }

      return .column(
         Node(.tabs(tabs)),
         .label("Named by: \(users.isEmpty ? "no effect logic or script" : users.joined(separator: ", "))", .muted),
         .group("Preview (as the engine would, no random parts)", preview_form(name, method)))
   }

   private func content(_ name: String, _ method: JsonObject, _ row: CombineEdits.Row?) throws -> Node
   {
      switch tab
      {
         case .method:
            return try method_form(method, row)

         case .slots:
            return slots(method)

         case .tables:
            return try tables(name, method)

         case .rules:
            return rules(method)

         case .moves:
            let pages = Inherited.allCases.map { Tabs.Tab($0.rawValue, $0.rawValue) }
            let content = inherited == .moves ? moves(method) : lists(method)
            return Node(.tabs(Tabs(pages, selected: inherited.rawValue, content: content.with(key: inherited.rawValue))
            { [weak self] in
               self?.inherited = Inherited(rawValue: $0) ?? .moves
               self?.refresh()
            }))

         case .messages:
            return messages(method)
      }
   }

   private func messages(_ method: JsonObject) -> Node
   {
      let none = CombinationPanel.NO_MESSAGE
      let choices = [none] + StepEffectEdits.message_choices(project)
      let given = method.child("messages")

      return .column(CombineEdits.MOMENTS.map { moment in
         .choice(moment, choices, given?.text(moment) ?? none) { [weak self] key in
            self?.edit("Combination message") { try CombineEdits.set_message($0, $1, moment, key == none ? nil : key) }
         }
      })
   }

   /// Changes the picked method.
   func edit(_ label: String, _ work: (BattleProject, String) throws -> Void)
   {
      set(label) { try work(project, $0) }
   }

   // -- the list -----------------------------------------------------------------------------------------------------

   override func insert(_ name: String, at place: Int?) throws { try CombineEdits.add(project, name, at: place) }
   override func remove(_ name: String) throws { try CombineEdits.remove(project, name) }

   override func rename(_ name: String, to new: String) throws
   {
      _ = try CombineEdits.rename(project, name, to: new)
   }

   override func move(_ name: String, by delta: Int) throws { try CombineEdits.move(project, name, by: delta) }
}
