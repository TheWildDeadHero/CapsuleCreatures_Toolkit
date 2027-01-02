// What a condition says: a text of its own or one of the engine's messages for each moment.
extension ConditionsPanel
{
   /// The columns of the texts.
   private enum TextColumn: Int
   {
      case slot, kind, text, verdict
   }

   private static let TEXT = "text"
   private static let MESSAGE = "message"
   private static let MESSAGE_KEY = "message"

   /// What a new text says.
   private static let NEW_TEXT = "{user}"
   private static let TEXTS_HEIGHT = 160.0

   func texts(_ name: String) -> Node
   {
      let texts = (try? ConditionEdits.texts(project, kind, name)) ?? []
      let is_fixed = !ConditionEdits.fixed_slots(kind).isEmpty
      slot = slot.flatMap { slot in texts.contains { $0.slot == slot } ? slot : nil }

      let columns = [DataTable.Column("Slot", width: 90), DataTable.Column("Kind", width: 90),
                     DataTable.Column("Text or message", width: 300), DataTable.Column("Engine says")]
      let table = DataTable(columns, texts.map { row($0, is_fixed: is_fixed) },
                            selected: texts.firstIndex { $0.slot == slot },
                            select: { [weak self] in
                               self?.slot = texts[$0].slot
                               self?.refresh()
                            },
                            commit: { [weak self] row, column, text in
                               self?.type(texts[row], TextColumn(rawValue: column) ?? .text, text)
                            })

      return .column(
         Node(.table(table)).with(key: Label.TEXTS, height: ConditionsPanel.TEXTS_HEIGHT),
         .row(is_fixed ? nil
                       : .button(Label.ADD_TEXT) { [weak self] in self?.add_text(texts.map(\.slot)) }
                            .with(tip: "A text slot: start, already, end, skip or a name the record's logic shows"),
              .button(Label.REMOVE_TEXT) { [weak self] in self?.remove_text() }
                 .with(tip: "Remove the selected text", enabled: slot != nil)))
   }

   private func row(_ text: ConditionEdits.SlotText, is_fixed: Bool) -> [DataTable.Cell]
   {
      let kinds: DataTable.Input = is_fixed ? .fixed : .choice([ConditionsPanel.TEXT, ConditionsPanel.MESSAGE])

      if let message = text.value.object?.text(ConditionsPanel.MESSAGE_KEY)
      {
         return [DataTable.Cell(text.slot), DataTable.Cell(ConditionsPanel.MESSAGE, input: kinds),
                 DataTable.Cell(message, input: .choice(ConditionEdits.messages(project))),
                 DataTable.Cell("engine message", .muted)]
      }

      let problem = text.value.text.flatMap { ConditionEdits.text_problem(project, kind, $0) }
      let verdict = problem ?? (text.value.is_null ? "(none)" : "fine")
      return [DataTable.Cell(text.slot), DataTable.Cell(ConditionsPanel.TEXT, input: kinds),
              DataTable.Cell(text.value.text ?? "", input: .text),
              DataTable.Cell(verdict, problem == nil ? .muted : .error)]
   }

   private func type(_ text: ConditionEdits.SlotText, _ column: TextColumn, _ typed: String)
   {
      let is_message = text.value.object != nil

      switch column
      {
         case .kind where typed == ConditionsPanel.MESSAGE:
            set_text(text.slot, [ConditionsPanel.MESSAGE_KEY: .optional(ConditionEdits.messages(project).first)])

         case .kind:
            set_text(text.slot, .string(ConditionsPanel.NEW_TEXT))

         case .text where is_message:
            set_text(text.slot, [ConditionsPanel.MESSAGE_KEY: .string(typed)])

         default:
            set_text(text.slot, typed.is_blank ? .null : .string(typed))
      }
   }

   private func set_text(_ slot: String, _ value: Json)
   {
      guard let name, let record = try? ConditionEdits.record(project, kind, name),
            record.child("texts")?[slot] ?? .null != value else
      {
         return
      }

      change("Condition text") { try ConditionEdits.set_text(project, kind, name, slot, value) }
   }

   private func add_text(_ used: [String])
   {
      let free = ConditionEdits.template_slots(kind).filter { !used.contains($0) }

      if let slot = ask_pick("Add text", "Slot:", free, takes_others: true)
      {
         set_text(slot, .string(ConditionsPanel.NEW_TEXT))
      }
   }

   private func remove_text()
   {
      if let slot
      {
         set_text(slot, .null)
      }
   }
}
