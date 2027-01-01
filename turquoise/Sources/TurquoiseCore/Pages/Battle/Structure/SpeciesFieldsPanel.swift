/// The number fields every species has (Structure > Species fields).
final class SpeciesFieldsPanel: RowsPanel
{
   private enum Column: String, TableColumn
   {
      case index, name, width_bits = "width", default_value = "default", most, species, readers

      var title: String
      {
         switch self
         {
            case .index: return "#"
            case .name: return "Name"
            case .width_bits: return "Width (bits)"
            case .default_value: return "Default"
            case .most: return "Highest"
            case .species: return "Species with their own"
            case .readers: return "Read by"
         }
      }

      var input: DataTable.Input { [.name, .width_bits, .default_value].contains(self) ? .text : .fixed }
   }

   private static let NEW_WIDTH = 8

   /// What the form for a new field holds.
   private var new_name = ""
   private var new_width = min(NEW_WIDTH, SpeciesFieldEdits.MAX_WIDTH)
   private var new_default = 0

   override var id: String { "species_fields" }
   override var title: String { "Species fields" }

   override var note: String
   {
      return "Numeric data every species has (Content > Species gives each species' values; a species that gives " +
             "none has the default). The generation list's derived expressions read a field as species.NAME. Type a " +
             "name, width or default to change it."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      return NamedRows(self, word: "species field", names: { SpeciesFieldEdits.names(project) }, .init(
         remove: { _ = try SpeciesFieldEdits.remove(project, $0) },
         rename: { _ = try SpeciesFieldEdits.rename(project, $0, to: $1) },
         move: { try SpeciesFieldEdits.move(project, $0, by: $1) }))
   }

   /// The rows, and why they can't be read, such as effect code that doesn't parse.
   private var shown: (rows: [SpeciesFieldEdits.Row], problem: String?)
   {
      do
      {
         return (try SpeciesFieldEdits.rows(project), nil)
      }
      catch
      {
         return ([], words(for: error))
      }
   }

   override func content() -> [Node]
   {
      let (fields, problem) = shown
      let bits = SpeciesFieldEdits.MAX_WIDTH
      let count = "\(SpeciesFieldEdits.names(project).count)/\(SpeciesFieldEdits.MAX_FIELDS) species fields (the " +
                  "engine's limit); each up to \(bits) bits; read as species.NAME"

      return [
         .label(count),
         problem.map { .label($0, .error) },
         table(fields, { (row, column: Column) in
            switch column
            {
               case .index: return .init("\(row.index)")
               case .name: return .init(row.name)
               case .width_bits: return .init(row.width.words, enabled: true, tip: "1-\(bits) bits")
               case .most: return .init("\(row.max)")
               case .species: return .init("\(row.species)")
               case .readers: return .init(BattleChecks.listed(row.readers))

               case .default_value:
                  return .init(row.default.words, row.default_stated ? .normal : .muted, enabled: true,
                               tip: row.default_stated ? nil : "Not stated: the engine's 0")
            }
         }, commit: { [weak self] in self?.enter($0.name, $1, $2.trimmed) }),
         rows.buttons(.init(remove: "Remove the selected field and every species' value of it",
                            up: "Earlier in the list", down: "Later in the list")),
         form,
      ].compactMap { $0 }
   }

   private var form: Node
   {
      let most = SpeciesFieldEdits.top(of: .int(new_width))

      return .group("New field", .row(
         .text("Name", new_name, placeholder: "lower-case name, e.g. gender_ratio") { [weak self] in
            self?.new_name = $0
         }.with(fills: true),
         .number("Width", new_width, 1...SpeciesFieldEdits.MAX_WIDTH) { [weak self] width in
            self?.new_width = width
            self.map { $0.new_default = min($0.new_default, SpeciesFieldEdits.top(of: .int(width))) }
            self?.refresh()
         },
         .number("Default", new_default, 0...most) { [weak self] in self?.new_default = $0 },
         .button("Add") { [weak self] in self?.add() }.with(tip: "Add the field after the selected one")))
   }

   private func add()
   {
      let (width, value) = (new_width, new_default == 0 ? nil : Optional(new_default))

      let is_done = rows.add(new_name.trimmed) {
         _ = try SpeciesFieldEdits.add(project, $0, width: width, default: value, at: $1)
      }

      if is_done
      {
         new_name = ""
         refresh()
      }
   }

   private func enter(_ name: String, _ column: Column, _ text: String)
   {
      guard column != .name else
      {
         rows.rename(name, to: text)
         return
      }

      let value: Json = text.isEmpty && column == .default_value ? .null : .optional(Int(text))

      guard !value.is_null || text.isEmpty && column == .default_value else
      {
         say("\(column.rawValue): a whole number")
         refresh()
         return
      }

      change("Species field") { _ = try SpeciesFieldEdits.set(project, name, column.rawValue, value) }
   }
}
