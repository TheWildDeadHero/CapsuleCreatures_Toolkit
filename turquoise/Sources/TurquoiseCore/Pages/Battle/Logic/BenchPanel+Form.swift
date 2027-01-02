// The picked scenario's form. Every change is one undo step of the scenario's own file.
extension BenchPanel
{
   private static let DEFAULT_TEXT = "(default)"
   private static let NO_WEATHER = "(none)"

   /// What a cell says for "none", which differs from an empty one: then the battle data decides.
   private static let NONE = "-"
   private static let TEXT_HEIGHT = 70.0
   private static let TABLE_HEIGHT = 130.0
   private static let NUMBER_WIDTH = 60.0
   private static let TEXTS_LABEL = "Choices and answers"
   private static let CHOICES_HINT = "one turn per line: first | run | move 2 | move Strike @1 | switch 1\n" +
                                     "(several on a line, joined by |, are one per field position)"
   private static let ANSWERS_HINT = "in order: learn_move 0 | switch_target 1 | choice 2"
   private static let OWNER_TEXTS_TIP = "The transcript shows the texts of the effect logic (text, volatile and side " +
                                        "condition events); off: the engine's default transcript"

   /// The lists of names the columns are picked from.
   private static let LISTS = ["species": "species", "item": "items", "trait": "traits", "status": "statuses",
                               "data": "parties"]

   /// The columns that may say "none".
   private static let MAY_BE_NONE: Set = ["item", "status", "trait"]
   private static let HEADINGS = ["data": "Party of the data", "hp": "HP", "status_counter": "Status turns",
                                  "status_aux": "Status value"]

   // -- what it shows ------------------------------------------------------------------------------------------------

   func form_view(_ path: String) -> Node
   {
      let document: Document

      do
      {
         document = try project.scenario(path)
      }
      catch
      {
         return .column(.label("\(Files.name(of: path)): \(TurquoiseCore.words(for: error))", .error)
                           .with(key: Key.PROBLEM))
      }

      let form = draft?.form ?? BenchForm(document.data, party: party, project)
      let problem = draft?.problem ?? BenchScenario.problems(.object(document.data), project).joined(separator: "\n")

      return .scroll(.column([
         general_view(form), parties_view(document.data, form), pokes_view(form), texts_view(form), stop_view(form),
         .label(problem, .error).with(key: Key.PROBLEM)]))
   }

   private func general_view(_ form: BenchForm) -> Node
   {
      let formats = [BenchPanel.DEFAULT_TEXT] + BenchPanel.with(form.format, project.names_of("formats"))
      let weathers = [BenchPanel.NO_WEATHER] + BenchPanel.with(form.weather, project.names_of("weathers"))

      return .column(
         .text("Name", form.name, placeholder: "scenario") { [weak self] name in
            self?.edit("Scenario name") { $0.name = name }
         },
         .text("Description", form.description) { [weak self] text in
            self?.edit("Scenario description") { $0.description = text }
         },
         .choice("Format", formats, form.format ?? BenchPanel.DEFAULT_TEXT) { [weak self] name in
            self?.edit("Scenario format") { $0.format = name == BenchPanel.DEFAULT_TEXT ? nil : name }
         },
         .row(.number("Seed", form.seed, BenchForm.SEEDS) { [weak self] seed in
                 self?.edit("Scenario seed") { $0.seed = seed }
              },
              .check("No escape", form.is_escape_forbidden) { [weak self] is_on in
                 self?.edit("No escape") { $0.is_escape_forbidden = is_on }
              }),
         .check("Owner texts (the effect logic's texts, volatile and side events)", form.shows_owner_texts)
         { [weak self] is_on in
            self?.edit("Owner texts") { $0.shows_owner_texts = is_on }
         }.with(tip: BenchPanel.OWNER_TEXTS_TIP),
         .row(.choice("Weather", weathers, form.weather ?? BenchPanel.NO_WEATHER) { [weak self] name in
                 self?.edit("Field weather") { $0.weather = name == BenchPanel.NO_WEATHER ? nil : name }
              },
              .number("Weather turns", form.weather_turns, BenchForm.WEATHER_TURNS) { [weak self] turns in
                 self?.edit("Weather turns") { $0.weather_turns = turns }
              }.with(tip: "0: the bench's default")))
   }

   private func parties_view(_ scenario: JsonObject, _ form: BenchForm) -> Node
   {
      let party = BenchForm.party(scenario, form.party)
      let is_own = BenchForm.has_own_members(party)
      let about: String

      if let party
      {
         let data = JsonText.repr(party["data"])
         about = "Members of party \(form.party)" +
                 (is_own ? " (their own records)" : ": the data's \(data) (read only; clear \"Party of the data\" to " +
                                                   "give it its own)")
      }
      else
      {
         about = "Members: pick a party"
      }

      return .column(
         .label("Parties (a party of the data, or its own members)", .heading),
         table(.parties, form, "Scenario parties"),
         buttons(.parties, form, tip: "Another party (the foe's side)"),
         .label(about),
         table(.members, form, "Party members", is_fixed: !is_own),
         buttons(.members, form, tip: "A member of the selected party", enabled: is_own))
   }

   private func pokes_view(_ form: BenchForm) -> Node
   {
      return .column(
         .label("State pokes (battler values right after the start; empty: as it is)", .heading),
         table(.pokes, form, "Battler pokes"),
         buttons(.pokes, form, tip: "A value of a battler"))
   }

   private func texts_view(_ form: BenchForm) -> Node
   {
      return .column(
         .label("Scripted choices (the last line repeats; none: the first usable move)", .heading),
         text(Key.CHOICES, form.choices, BenchPanel.CHOICES_HINT) { $0.choices = $1 },
         .label("Answers to effect requests", .heading),
         text(Key.ANSWERS, form.answers, BenchPanel.ANSWERS_HINT) { $0.answers = $1 })
   }

   private func text(_ key: String, _ text: String, _ hint: String,
                     _ set: @escaping (inout BenchForm, String) -> Void) -> Node
   {
      var code = CodeField(text: text, color: { _ in [] }) { [weak self] typed in
         self?.type(typed) { set(&$0, typed) }
      }
      code.placeholder = hint
      return Node(.code(code)).with(key: key, height: BenchPanel.TEXT_HEIGHT)
   }

   private func stop_view(_ form: BenchForm) -> Node
   {
      let kinds = BenchPanel.with(form.stop_kind, BenchLanguage.STOP_KINDS)
      let traces = BenchLanguage.TRACES.map { name in
         Node.check(name, form.traces.contains(name)) { [weak self] is_on in
            self?.edit("Scenario traces")
            {
               if is_on
               {
                  $0.traces.insert(name)
               }
               else
               {
                  $0.traces.remove(name)
               }
            }
         }
      }

      return .column(
         .row(.choice("Stop", kinds, form.stop_kind) { [weak self] kind in
                 self?.edit("Stop condition") { $0.stop_kind = kind }
              },
              .number("after", form.stop_count, BenchForm.STOP_COUNTS) { [weak self] count in
                 self?.edit("Stop condition") { $0.stop_count = count }
              }.with(enabled: form.stop_kind != BenchLanguage.STOP_END)),
         .row([.label("Traces")] + traces))
   }

   // -- tables -------------------------------------------------------------------------------------------------------

   /// Names with one that is used but not among them, so that it still shows.
   private static func with(_ name: String?, _ names: [String]) -> [String]
   {
      return names + [name].compactMap { $0 }.filter { !names.contains($0) }
   }

   /// What a column's cells can be picked from, or nil when they are typed.
   private func names(_ column: BenchText.Column) -> [String]?
   {
      switch column.key
      {
         case "controller":
            return [""] + BenchLanguage.CONTROLLERS

         case "flags":
            return ["", BenchLanguage.PARTY_FLAGS.joined(separator: ", ")] + BenchLanguage.PARTY_FLAGS

         default:
            return BenchPanel.LISTS[column.key].map { list in
               [""] + (BenchPanel.MAY_BE_NONE.contains(column.key) ? [BenchPanel.NONE] : []) + project.names_of(list)
            }
      }
   }

   private func table(_ table: BenchForm.Table, _ form: BenchForm, _ label: String, is_fixed: Bool = false) -> Node
   {
      let cells = form.cells[table] ?? []

      let columns = table.columns.enumerated().map { index, column -> DataTable.Column in
         let words = column.key.replacingOccurrences(of: "_", with: " ")
         let heading = BenchPanel.HEADINGS[column.key] ?? words.prefix(1).uppercased() + words.dropFirst()
         let used = cells.map { $0[index] }
         let input = names(column).map { names in
            DataTable.Input.choice(used.reduce(names) { BenchPanel.with($1, $0) })
         } ?? .text
         let is_number = column.kind == .number
         return DataTable.Column(heading, is_fixed ? .fixed : input, width: is_number ? BenchPanel.NUMBER_WIDTH : nil)
      }

      let node = DataTable(columns, cells.map { $0.map { DataTable.Cell($0) } }, selected: row(table, form),
                           select: { [weak self] in self?.select($0, table) },
                           commit: { [weak self] row, column, text in
                              self?.edit(label) { $0.cells[table]?[row][column] = text }
                           })
      return Node(.table(node)).with(key: table.rawValue, height: BenchPanel.TABLE_HEIGHT)
   }

   private func buttons(_ table: BenchForm.Table, _ form: BenchForm, tip: String, enabled: Bool = true) -> Node
   {
      let name = BenchPanel.row_name(table)

      return .row(.button("Add \(name)") { [weak self] in self?.add_row(table) }.with(tip: tip, enabled: enabled),
                  .button("Remove \(name)") { [weak self] in self?.remove_row(table) }
                     .with(enabled: enabled && row(table, form) != nil))
   }

   private static func row_name(_ table: BenchForm.Table) -> String
   {
      switch table
      {
         case .parties: "party"
         case .members: "member"
         case .pokes: "poke"
      }
   }

   private func row(_ table: BenchForm.Table, _ form: BenchForm) -> Int?
   {
      let count = form.cells[table]?.count ?? 0
      let row = table == .parties ? form.party : rows[table]
      return row.flatMap { $0 < count ? $0 : nil }
   }

   private func select(_ row: Int, _ table: BenchForm.Table)
   {
      guard table == .parties else
      {
         rows[table] = row
         refresh()
         return
      }

      guard row != party else
      {
         return
      }

      // The members in an unread form are another party's.
      typed.finish()
      (party, draft, rows[.members]) = (row, nil, nil)
      refresh()
   }

   private func add_row(_ table: BenchForm.Table)
   {
      typed.finish()

      guard let document = document_of_scenario else
      {
         return
      }

      guard let made = BenchForm.adding(table, to: document.data, party: party, project) else
      {
         say("Pick a party with its own members (not a party of the data) first.")
         return
      }

      if write("Add \(BenchPanel.row_name(table))", made, document)
      {
         if table == .parties
         {
            (party, rows[.members]) = (made.objects("parties").count - 1, nil)
         }
         else
         {
            rows[table] = BenchForm(made, party: party, project).cells[table].map { $0.count - 1 }
         }

         refresh()
      }
   }

   private func remove_row(_ table: BenchForm.Table)
   {
      typed.finish()

      guard let document = document_of_scenario,
            let row = row(table, BenchForm(document.data, party: party, project)),
            let made = BenchForm.removing(row, table, from: document.data, party: party) else
      {
         return
      }

      if table == .parties
      {
         party = max(0, min(party, made.objects("parties").count - 1))
         rows[.members] = nil
      }

      _ = write("Remove \(BenchPanel.row_name(table))", made, document)
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func write(_ label: String, _ scenario: JsonObject, _ document: Document) -> Bool
   {
      draft = nil
      return step(label) { try document.edit(label) { BenchScenario.set(document, scenario) } }
   }

   /// Changes the form and writes the scenario it stands for. A form that can't be read stays as it is, with why.
   private func edit(_ label: String, _ change: (inout BenchForm) -> Void)
   {
      guard let document = document_of_scenario else
      {
         return
      }

      var form = draft?.form ?? BenchForm(document.data, party: party, project)
      change(&form)

      // What is being typed goes along with this change.
      typed.drop()

      do
      {
         let made = try form.scenario(document.data, project)
         draft = nil

         if made == document.data
         {
            refresh()
         }
         else
         {
            _ = write(label, made, document)
         }
      }
      catch
      {
         draft = (form, TurquoiseCore.words(for: error))
         refresh()
      }
   }

   /// Keeps a text being typed in the form and writes it after a pause.
   private func type(_ text: String, _ change: (inout BenchForm) -> Void)
   {
      guard let document = document_of_scenario else
      {
         return
      }

      var form = draft?.form ?? BenchForm(document.data, party: party, project)
      change(&form)
      draft = (form, draft?.problem)
      typed.type(text, host) { [weak self] _ in self?.edit(BenchPanel.TEXTS_LABEL) { _ in } }
   }
}
