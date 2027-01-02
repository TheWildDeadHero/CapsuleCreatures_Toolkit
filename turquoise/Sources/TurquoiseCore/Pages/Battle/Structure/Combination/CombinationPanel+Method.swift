// The method itself and its slots.
extension CombinationPanel
{
   /// The words of the method's controls, and the key of the table of the slots.
   enum MethodLabel
   {
      static let LABEL = "Label"
      static let KIND = "Kind"
      static let DELIVERY = "Delivery"
      static let AFTERWARDS = "Inputs afterwards"
      static let HELD_ITEMS = "Their held items"
      static let EGGS = "Eggs may be inputs"
      static let BOXES = "Inputs may come out of the storage boxes"
      static let FEWEST = "Inputs"
      static let MOST = "to"
      static let LEVEL = "Level"
      static let ODDS = "Odds (of 100)"
      static let FEE = "Fee"
      static let SLOTS = "slots"
   }

   /// The columns of the slots.
   enum SlotColumn: Int
   {
      case input, role, requires, items, quantity, afterwards
   }

   private static let METHOD = "Set combination method"
   private static let SLOT = "Combination slot"

   /// What a slot's input does when it says nothing of its own.
   static let AS_METHOD = "as the method"

   private func text(_ label: String, _ value: String, _ placeholder: String = "",
                     _ set: @escaping (BattleProject, String, String) throws -> Void) -> Node
   {
      return .text(label, value, placeholder: placeholder) { [weak self] text in
         if text.trimmed != value
         {
            self?.edit(CombinationPanel.METHOD) { try set($0, $1, text) }
         }
      }
   }

   private func choice(_ label: String, _ choices: [String], _ value: String?,
                       _ set: @escaping (BattleProject, String, String) throws -> Void) -> Node
   {
      return .choice(label, choices, value) { [weak self] picked in
         self?.edit(CombinationPanel.METHOD) { try set($0, $1, picked) }
      }
   }

   func method_form(_ method: JsonObject, _ row: CombineEdits.Row?) throws -> Node
   {
      let limits = try CombineEdits.limits()
      let range = limits.min_inputs...limits.inputs
      let count = CombineEdits.count(of: method)
      let value = { (key: String) in method.child(key).map { $0["value"].is_null ? "" : $0["value"].words } ?? "" }

      return .column(
         text(MethodLabel.LABEL, row?.label ?? "") { try CombineEdits.set_label($0, $1, $2) },
         choice(MethodLabel.KIND, CombineEdits.KINDS, row?.kind) { try CombineEdits.set_kind($0, $1, $2) },
         choice(MethodLabel.DELIVERY, CombineEdits.DELIVERIES, row?.delivery)
         {
            try CombineEdits.set_delivery($0, $1, $2)
         },
         choice(MethodLabel.AFTERWARDS, CombineEdits.AFTERWARDS, row?.afterwards)
         {
            try CombineEdits.set_afterwards($0, $1, $2)
         },
         choice(MethodLabel.HELD_ITEMS, CombineEdits.HELD_ITEMS, row?.held_items)
         {
            try CombineEdits.set_held_items($0, $1, $2)
         },
         .check(MethodLabel.EGGS, method["allow_eggs"].flag ?? false)
         { [weak self] is_on in
            self?.edit(CombinationPanel.METHOD) { try CombineEdits.set_allow_eggs($0, $1, is_on) }
         },
         .check(MethodLabel.BOXES, CombineEdits.takes_from_boxes(method))
         { [weak self] is_on in
            self?.edit(CombinationPanel.METHOD) { try CombineEdits.set_from_boxes($0, $1, is_on) }
         },
         .row(.number(MethodLabel.FEWEST, count.min, range) { [weak self] in self?.set_count($0, max($0, count.max)) },
              .number(MethodLabel.MOST, count.max, range)
              { [weak self] in
                 self?.set_count(count.min, max(count.min, $0))
              }),
         text(MethodLabel.LEVEL, method["level"].is_null ? "" : method["level"].words,
              "e.g. level_avg, first.level + 1") { try CombineEdits.set_level($0, $1, $2) },
         text(MethodLabel.ODDS, value("odds"), "(none: always) e.g. 50 if same_species")
         {
            try CombineEdits.set_value($0, $1, .odds, $2)
         },
         text(MethodLabel.FEE, value("fee"), "(none: free) e.g. result.level * 10")
         {
            try CombineEdits.set_value($0, $1, .fee, $2)
         })
   }

   private func set_count(_ fewest: Int, _ most: Int)
   {
      edit("Combination inputs") { try CombineSlotEdits.set_count($0, $1, fewest, most) }
   }

   // -- slots --------------------------------------------------------------------------------------------------------

   func slots(_ method: JsonObject) -> Node
   {
      let rows = CombineEdits.slots(of: method).enumerated().map { index, slot -> [DataTable.Cell] in
         let is_item = CombineSlotEdits.is_item(slot)
         let afterwards = [CombinationPanel.AS_METHOD] + CombineSlotEdits.afterwards_choices(is_item: is_item)

         // What only the other kind of slot has is empty and can't be typed.
         return [
            DataTable.Cell("input \(index + 1)"),
            DataTable.Cell(slot.text("role") ?? "", input: .text,
                           tip: "The slot's name in expressions (ROLE.level) and in effect logic (input.ROLE)"),
            DataTable.Cell(slot.has("requires") ? slot["requires"].words : "", input: is_item ? .fixed : .text,
                           tip: "A condition over the creature given (empty: any creature)"),
            DataTable.Cell(CombineText.items(of: slot), input: .text,
                           tip: "What it takes from the bag: an item, several, or any (empty: a creature)"),
            DataTable.Cell(is_item ? slot.get("quantity", missing: 1).words : "", input: is_item ? .text : .fixed,
                           tip: "How many of the item: a number or an expression"),
            DataTable.Cell(slot.text("afterwards") ?? CombinationPanel.AS_METHOD, input: .choice(afterwards),
                           tip: "What happens to this input")]
      }
      let columns = [DataTable.Column("", width: 60), DataTable.Column("Role", width: 90),
                     DataTable.Column("Requires", width: 170), DataTable.Column("Items", width: 140),
                     DataTable.Column("Quantity", width: 100), DataTable.Column("Afterwards")]
      let table = DataTable(columns, rows, commit: { [weak self] row, column, text in
         SlotColumn(rawValue: column).map { self?.type_slot(row, $0, text.trimmed) }
      })
      return Node(.table(table)).with(key: MethodLabel.SLOTS, fills: true, height: CombinationPanel.GRID_HEIGHT)
   }

   private func type_slot(_ index: Int, _ column: SlotColumn, _ text: String)
   {
      switch column
      {
         case .input:
            break

         case .role where text.isEmpty:
            refresh()

         case .role:
            edit(CombinationPanel.SLOT) { _ = try CombineSlotEdits.rename($0, $1, index, to: text) }

         case .requires:
            edit(CombinationPanel.SLOT) { try CombineSlotEdits.set_requires($0, $1, index, text) }

         case .items:
            edit(CombinationPanel.SLOT) { try CombineSlotEdits.set_items($0, $1, index, CombineText.items(from: text)) }

         case .quantity:
            edit(CombinationPanel.SLOT) { try CombineSlotEdits.set_quantity($0, $1, index, text) }

         case .afterwards:
            let own = text == CombinationPanel.AS_METHOD ? nil : text
            edit(CombinationPanel.SLOT) { try CombineSlotEdits.set_afterwards($0, $1, index, own) }
      }
   }
}
