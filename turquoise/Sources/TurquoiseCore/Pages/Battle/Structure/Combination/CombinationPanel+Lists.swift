// The other lists the result takes over, such as abilities or amounts per stat.
extension CombinationPanel
{
   /// The words of the lists' controls, and the key of their list.
   enum ListLabel
   {
      static let ADD = "Add list…"
      static let REMOVE = "Remove list"
      static let UP = "List up"
      static let DOWN = "List down"
      static let HOLDS = "Holds"
      static let AMOUNTS = "Amounts beside"
      static let FROM = "From"
      static let CHOOSER = "Chooser"
      static let LIMIT = "Limit"
      static let FILL = "The result's own entries stay in the room left"
      static let AMOUNT = "Amount"
      static let NAMES = "Names"
      static let LISTS = "lists"
   }

   static let NO_AMOUNTS = "(none)"

   func lists(_ method: JsonObject) -> Node
   {
      let lists = CombineListEdits.lists(of: method)
      let roles = lists.map { $0["role"].words }
      list_role = BattlePanel.kept(list_role, in: roles)
      let shown = lists.first { $0["role"].words == list_role }

      let entries = zip(roles, lists).map { ListEntry($0, CombineText.line(ofList: $1)) }
      let list = EntryList(entries, selected: list_role) { [weak self] in
         self?.list_role = $0
         self?.refresh()
      }
      let has_list = shown != nil

      return .column(
         Node(.list(list)).with(key: ListLabel.LISTS, height: CombinationPanel.GRID_HEIGHT),
         .row(.button(ListLabel.ADD) { [weak self] in self?.add_list(lists) }
                 .with(tip: "Another list the creatures store"),
              .button(ListLabel.REMOVE) { [weak self] in self?.remove_list() }
                 .with(tip: "The result keeps its own entries", enabled: has_list),
              .button(ListLabel.UP) { [weak self] in self?.move_list(by: -1) }.with(enabled: has_list),
              .button(ListLabel.DOWN) { [weak self] in self?.move_list(by: 1) }.with(enabled: has_list)),
         shown.map { list_form($0, method) })
   }

   private func set_list(_ key: String, _ value: Json)
   {
      if let list_role
      {
         edit("Combination list") { try CombineListEdits.set($0, $1, list_role, [(key, value)]) }
      }
   }

   private func list_choice(_ label: String, _ key: String, _ choices: [String], _ value: String,
                            none: String? = nil) -> Node
   {
      return .choice(label, choices, value) { [weak self] in
         self?.set_list(key, $0 == none ? .null : .string($0))
      }
   }

   private func list_form(_ list: JsonObject, _ method: JsonObject) -> Node
   {
      let role = list["role"].words
      let (values, places) = (CombineListEdits.ENTRIES[0], CombineListEdits.ENTRIES[1])

      // The places of a list per stat are its stats: there is nothing to choose.
      let is_by_place = CombineListEdits.is_per_stat(role)
      let holds = list.text("entries") ?? (is_by_place ? places : values)
      let amounts = CombineListEdits.amount_roles(project, role)
      let limit = list.integer("limit") ?? 0
      let most = max(CombineListEdits.role_counts(project)[role] ?? limit, limit)
      let parts = CombineText.WORDS.entry.map { "entry.\($0)" }.joined(separator: ", ")
      let inputs = [CombinationPanel.ANY_INPUT] + CombineEdits.record_roles(of: method)
      let text = { (key: String) in list[key].is_null ? "" : list[key].words }

      return .column(
         list_choice(ListLabel.HOLDS, "entries", is_by_place ? [places] : [values, places], holds)
            .with(tip: "values: a list of values, 0 is an empty one; places: one amount per place"),
         list_choice(ListLabel.AMOUNTS, "amounts", [CombinationPanel.NO_AMOUNTS] + amounts,
                     list.text("amounts") ?? CombinationPanel.NO_AMOUNTS, none: CombinationPanel.NO_AMOUNTS)
            .with(enabled: !amounts.isEmpty && holds == values),
         list_choice(ListLabel.FROM, "from", inputs, list.text("from") ?? CombinationPanel.ANY_INPUT,
                     none: CombinationPanel.ANY_INPUT),
         list_choice(ListLabel.CHOOSER, "chooser", CombineMoveEdits.CHOOSERS,
                     list.text("chooser") ?? CombineMoveEdits.CHOOSERS[0]),
         .row(.number(ListLabel.LIMIT, limit, 0...most) { [weak self] in self?.set_list("limit", .int($0)) },
              .label(limit == 0 ? "as many as fit" : "", .muted)),
         .check(ListLabel.FILL, list["fill"].flag ?? true) { [weak self] in self?.set_list("fill", .bool($0)) },
         .text(ListLabel.AMOUNT, text("amount"), placeholder: "(entry.best) e.g. (entry.sum + result.level) / 2")
         { [weak self] in
            self?.set_list("amount", .string($0.trimmed))
         }.with(tip: "Reads \(parts) besides the inputs and the result; 0 or less leaves a value out"),
         .text(ListLabel.NAMES, CombineText.names(list["names"]),
               placeholder: "\(CombineListEdits.NAME_WORDS.joined(separator: ", ")), or names, comma separated")
         { [weak self] in
            self?.set_list("names", CombineText.names(from: $0))
         })
   }

   // -- adding, moving and removing ----------------------------------------------------------------------------------

   private func add_list(_ lists: [JsonObject])
   {
      let used = Set(lists.flatMap { [$0.text("role"), $0.text("amounts")] }.compactMap { $0 })
      let free = CombineListEdits.role_counts(project).keys.filter { !used.contains($0) }

      guard !free.isEmpty else
      {
         say("The creatures store no other list")
         return
      }

      if let role = ask_pick("Add list", "What the creatures store:", free)
      {
         edit("Add combination list")
         {
            try CombineListEdits.add($0, $1, role)
            list_role = role
         }
      }
   }

   private func remove_list()
   {
      if let list_role
      {
         edit("Remove combination list") { try CombineListEdits.remove($0, $1, list_role) }
      }
   }

   private func move_list(by delta: Int)
   {
      if let list_role
      {
         edit("Move combination list") { try CombineListEdits.move($0, $1, list_role, by: delta) }
      }
   }
}
