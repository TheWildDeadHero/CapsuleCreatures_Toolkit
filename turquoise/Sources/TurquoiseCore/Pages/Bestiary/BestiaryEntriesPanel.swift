/// The entries: one row each with a column per parameter, and the chosen entry's values with a field for each kind.
final class BestiaryEntriesPanel: BestiaryPanel
{
   static let TABLE = "entries"

   /// Columns before the parameters'.
   private static let KEY = 1
   private static let SPECIES = 2
   private static let FIXED_COLUMNS = 3

   private static let NUMBER_WIDTH = 44.0
   private static let KEY_WIDTH = 130.0
   private static let VALUE_WIDTH = 130.0
   private static let FORM_HEIGHT = 230.0
   private static let TEXT_CAP = 255
   private static let SAVE_TIP = "Values come from play; a new game starts at the default"
   private static let LIST_TIP = "Items separated by commas (a list of flags: a+b, c)"

   private(set) var chosen: String?

   override func view() -> Node
   {
      let keys = bestiary.entry_keys
      chosen = chosen.flatMap { keys.contains($0) ? $0 : nil }
      let has_one = chosen != nil
      let buttons: [Node] = [
         button("Add entry...", "A new entry after the chosen one") { [self] in add() },
         button("Remove", "Its values and its places in the dexes go", enabled: has_one) { [self] in
            change("Remove entry") { try self.bestiary.remove_entry($0) }
         },
         button("Up", "Its number in the bestiary's order", enabled: has_one) { [self] in
            change("Move entry") { try self.bestiary.move_entry($0, by: -1) }
         },
         button("Down", enabled: has_one) { [self] in
            change("Move entry") { try self.bestiary.move_entry($0, by: 1) }
         },
         button("Fill from species", "An entry for every species of the battle data no entry has") { [self] in fill() }]
      return Node.split(is_horizontal: false,
                        .column(.label("Double-click a cell to edit it. A value in brackets is the parameter's " +
                                       "default; save parameters get their values from play.", .muted),
                                Node(.table(table(keys))).with(key: BestiaryEntriesPanel.TABLE, fills: true),
                                .row(buttons)).with(fills: true),
                        form.with(height: BestiaryEntriesPanel.FORM_HEIGHT)).with(fills: true)
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func change(_ label: String, _ work: (String) throws -> Any)
   {
      if let chosen
      {
         attempt(label) { _ = try work(chosen) }
      }
   }

   private func add()
   {
      let place = BestiaryPanel.place(after: chosen, in: bestiary.entry_keys)

      if let key = ask("Add entry", "Key of the new entry:"),
         attempt("Add entry", { try bestiary.add_entry(key, at: place) })
      {
         choose(key)
      }
   }

   private func fill()
   {
      var made: [String] = []

      if attempt("Fill from species", { made = try bestiary.fill_entries() })
      {
         say(made.isEmpty ? "Every species has an entry" : "\(made.count) entries added")
      }
   }

   private func rename(_ key: String, to new: String)
   {
      if new != key, attempt("Rename entry", { try bestiary.rename_entry(key, to: new) })
      {
         choose(new.trimmed)
      }
   }

   func choose(_ key: String?)
   {
      chosen = key
      refresh()
   }

   /// Sets a value; null: the parameter's default.
   private func set(_ key: String, _ parameter: JsonObject, _ value: Json)
   {
      let name = parameter["name"].words
      attempt("\(key) \(name)") { try bestiary.set_value(key, name, value) }
   }

   /// Sets a value as it was typed.
   private func type(_ key: String, _ parameter: JsonObject, _ text: String)
   {
      let name = parameter["name"].words
      attempt("\(key) \(name)")
      {
         let value: Json

         do
         {
            value = try BestiaryText.value(parameter, text)
         }
         catch
         {
            throw DocumentError("\(name): \(words(for: error))")
         }

         try bestiary.set_value(key, name, value)
      }
   }

   // -- the table ----------------------------------------------------------------------------------------------------

   /// The names a parameter's value is picked from, with "-" for none; nil: it is typed.
   private func options(_ parameter: JsonObject, _ species: [String]) -> [String]?
   {
      switch parameter.text("kind")
      {
         case "choice": return parameter.array("choices")?.items.map(\.words) ?? []
         case "species": return [BestiaryText.NONE] + species
         case "area": return [BestiaryText.NONE] + bestiary.area_names
         default: return nil
      }
   }

   private func table(_ keys: [String]) -> DataTable
   {
      let parameters = bestiary.parameters
      let species = (try? bestiary.species_names()) ?? []
      let columns = [DataTable.Column("#", width: BestiaryEntriesPanel.NUMBER_WIDTH),
                     DataTable.Column("Key", .text, width: BestiaryEntriesPanel.KEY_WIDTH),
                     DataTable.Column("Species", .choice([BestiaryText.NONE] + species),
                                      width: BestiaryEntriesPanel.VALUE_WIDTH)] + parameters.map { parameter in
         let title = "\(parameter["name"].words) (\(parameter["kind"].words))"
         let input: DataTable.Input = parameter.text("storage") == BestiaryFormat.SAVE ? .fixed
            : options(parameter, species).map { .choice($0) } ?? .text
         return DataTable.Column(title, input, width: BestiaryEntriesPanel.VALUE_WIDTH)
      }
      let rows = bestiary.entries.enumerated().map { i, entry in
         let key = entry["key"].words
         return [DataTable.Cell("\(i + 1)"), DataTable.Cell(key),
                 DataTable.Cell(entry.text("species") ?? BestiaryText.NONE)] + parameters.map { cell(key, $0) }
      }
      return DataTable(columns, rows, selected: chosen.flatMap { keys.firstIndex(of: $0) }, select: { [self] in
         choose(keys[$0])
      }, commit: { [self] row, column, text in
         commit(keys[row], column, text, shown: rows[row][column].text)
      })
   }

   private func cell(_ key: String, _ parameter: JsonObject) -> DataTable.Cell
   {
      let text = (try? bestiary.shown_value(key, parameter["name"].words)) ?? ""

      guard parameter.text("storage") == BestiaryFormat.SAVE else
      {
         let names_none = text.isEmpty && ["species", "area"].contains(parameter.text("kind"))
         let is_default = bestiary.values(key)[parameter["name"].words].is_null
         return DataTable.Cell(names_none ? BestiaryText.NONE : text, is_default ? .muted : .normal)
      }

      var cell = DataTable.Cell("(save) \(text)".trimmed, .muted)
      cell.tip = BestiaryEntriesPanel.SAVE_TIP
      return cell
   }

   private func commit(_ key: String, _ column: Int, _ text: String, shown: String)
   {
      guard text != shown else
      {
         return
      }

      switch column
      {
         case BestiaryEntriesPanel.KEY:
            rename(key, to: text)

         case BestiaryEntriesPanel.SPECIES:
            attempt("Entry species") { try bestiary.set_species(key, text == BestiaryText.NONE ? nil : text) }

         default:
            let parameter = bestiary.parameters[column - BestiaryEntriesPanel.FIXED_COLUMNS]

            if options(parameter, []) != nil
            {
               pick(key, parameter, text)
               return
            }

            // A default shown in brackets may be edited inside them.
            let is_bracketed = shown.hasPrefix("(") && text.hasPrefix("(") && text.hasSuffix(")")
            type(key, parameter, is_bracketed ? String(text.dropFirst().dropLast()) : text)
      }
   }

   private func pick(_ key: String, _ parameter: JsonObject, _ name: String)
   {
      let is_none = name == BestiaryText.NONE && parameter.text("kind") != "choice"
      set(key, parameter, is_none ? .null : .string(name))
   }

   // -- the chosen entry ---------------------------------------------------------------------------------------------

   private var form: Node
   {
      guard let chosen else
      {
         return .column(.label("Choose an entry to set its values with a field for each.", .muted))
      }

      let species = (try? bestiary.species_names()) ?? []
      let compiled = bestiary.result.value?.parameters ?? []
      let values = bestiary.values(chosen)
      let fields = bestiary.parameters.map { parameter -> Node in
         let name = parameter["name"].words
         let is_saved = parameter.text("storage") == BestiaryFormat.SAVE
         let field = is_saved ? Node.label("\(name): \(cell(chosen, parameter).text)", .muted)
            .with(tip: BestiaryEntriesPanel.SAVE_TIP)
            : field(chosen, parameter, values[name], compiled.first { $0.name == name }, species)
         return .row(field.with(fills: true),
                     is_saved ? nil : button("Use default", "\(name) takes the parameter's default",
                                             enabled: !values[name].is_null) { [self] in
                        set(chosen, parameter, .null)
                     }.with(key: "default \(name)")).with(key: "\(chosen) \(name)")
      }
      return .column(.label("Values of \(chosen)", .heading), .scroll(.column(fields)).with(fills: true))
   }

   private func field(_ key: String, _ parameter: JsonObject, _ given: Json, _ compiled: BestiaryParameter?,
                      _ species: [String]) -> Node
   {
      let name = parameter["name"].words
      let value = given.is_null ? parameter["default"] : given

      if let options = options(parameter, species)
      {
         let shown = value.is_null && parameter.text("kind") != "choice" ? BestiaryText.NONE : value.words
         return .choice(name, options, value.is_null && parameter.text("kind") == "choice" ? nil : shown) { [self] in
            pick(key, parameter, $0)
         }
      }

      switch parameter.text("kind")
      {
         case "number":
            let lowest = compiled?.lowest ?? parameter.integer("min") ?? Int(Int32.min)
            let highest = max(lowest, compiled?.highest ?? parameter.integer("max") ?? Int(Int32.max))
            return .number(name, value.integer ?? max(lowest, min(0, highest)), lowest...highest) { [self] in
               set(key, parameter, .int($0))
            }

         case "flags":
            let ticked = value.array?.texts ?? []
            let flags = parameter.array("flags")?.items.map(\.words) ?? []
            return .row([.label(name)] + flags.map { flag in
               Node.check(flag, ticked.contains(flag)) { [self] on in
                  set(key, parameter, .strings(flags.filter { $0 == flag ? on : ticked.contains($0) }))
               }.with(key: "\(name) \(flag)")
            })

         case "text":
            let most = compiled?.most ?? parameter.integer("max") ?? BestiaryEntriesPanel.TEXT_CAP
            return Node.text(name, BestiaryText.format(parameter, value)) { [self] in type(key, parameter, $0) }
               .with(tip: "At most \(most) characters")

         default:
            return Node.text(name, BestiaryText.format(parameter, value)) { [self] in type(key, parameter, $0) }
               .with(tip: BestiaryEntriesPanel.LIST_TIP)
      }
   }
}
