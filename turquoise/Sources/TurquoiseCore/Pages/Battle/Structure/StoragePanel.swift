/// The boxes that store creatures outside the party (Structure > Storage).
final class StoragePanel: StructurePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let BOXES = "boxes"
   }

   private enum Column: String, TableColumn
   {
      case index = "#", name = "Name", first = "First slot", size = "Slots"

      var title: String { rawValue }
      var input: DataTable.Input { self == .name ? .text : .fixed }
   }

   private static let NAMES_KEY = "names"

   /// Most boxes and slots a field takes; the platform's own limit decides.
   private static let MOST = 4096

   override var id: String { "storage" }
   override var title: String { "Storage" }

   override var note: String
   {
      return "A recruit with a full party goes to the storage boxes (the current box first); the script statements " +
             "deposit_box, withdraw_box, count_boxed and open_boxes move creatures between the party and the boxes. " +
             "Saved games keep every slot: changing the boxes or the record layout makes older saves another game's."
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func content() -> [Node]
   {
      let is_on = StorageEdits.is_stated(project)
      let boxes = StorageEdits.rows(project)
      let state = is_on ? "\(boxes.count) storage boxes."
                        : "No storage boxes: a recruit with a full party has no room."

      return [
         .row(.label(state).with(fills: true),
              .button("Enable") { [weak self] in self?.enable() }
                 .with(tip: "Give the structure storage boxes", enabled: !is_on),
              .button("Disable") { [weak self] in self?.disable() }
                 .with(tip: "Take the storage boxes out", enabled: is_on)),
         fields(is_on),
         is_on ? StructurePanel.budget_line { try StorageEdits.budget(project, targets: project.targets()) } : nil,
         Node(.table(DataTable.keyed(boxes, { (row, column: Column) in
            switch column
            {
               case .index: return .init("\(row.index)")
               case .name: return .init(row.name)
               case .first: return .init("\(row.first)")
               case .size: return .init("\(row.size)")
            }
         }, commit: { [weak self] in self?.rename($0, $2.trimmed) }))).with(key: Key.BOXES, fills: true),
         save_line,
      ].compactMap { $0 }
   }

   private func fields(_ is_on: Bool) -> Node
   {
      let (count, size) = (StorageEdits.count(project), StorageEdits.size(project))
      let pattern = StorageEdits.section(project).text(StoragePanel.NAMES_KEY)

      return .column(
         .number("Boxes", count > 0 ? count : StorageEdits.NEW_COUNT, 1...StoragePanel.MOST) { [weak self] in
            self?.set(StorageEdits.COUNT_KEY, $0, count)
         }.with(enabled: is_on),
         .number("Slots per box", size > 0 ? size : StorageEdits.NEW_SIZE, 1...StoragePanel.MOST) { [weak self] in
            self?.set(StorageEdits.SIZE_KEY, $0, size)
         }.with(enabled: is_on),
         .text("Names", pattern ?? "", placeholder: pattern == nil ? "every box has its own name" : "") { [weak self] in
            self?.set_pattern($0.trimmed, pattern)
         }.with(tip: "One name for every box, \(StorageEdits.NUMBER_PLACEHOLDER) the box number", enabled: is_on))
   }

   /// The size of a saved game with the boxes.
   private var save_line: Node
   {
      return StructurePanel.budget_line {
         let report = try SaveReport(project)
         return (report.text, report.is_over)
      }
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func enable() { change("Enable storage") { try StorageEdits.enable(project) } }
   private func disable() { change("Disable storage") { try StorageEdits.disable(project) } }

   private func set(_ field: String, _ value: Int, _ old: Int)
   {
      if value != old
      {
         change("Storage \(field)") { try StorageEdits.set(project, field, .int(value)) }
      }
   }

   private func set_pattern(_ text: String, _ old: String?)
   {
      guard !text.isEmpty, text != old else
      {
         // The field shows the pattern again.
         refresh()
         return
      }

      change("Storage names") { try StorageEdits.set_names(project, pattern: text) }
   }

   private func rename(_ box: StorageEdits.Row, _ name: String)
   {
      if name != box.name
      {
         change("Rename box") { try StorageEdits.rename(project, box: box.index, to: name) }
      }
   }
}
