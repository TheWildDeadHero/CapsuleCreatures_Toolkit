/// What all transformations share, the values their rules may read, and the training values defeated foes give.
final class TransformationPanel: BattlePanel
{
   /// The words of the page's controls, and the keys of those without a word of their own.
   enum Label
   {
      static let BLOCKED = "Blocked while"
      static let LEARN = "A transformed creature learns its new species' moves of its level"
      static let FORM_ROLE = "Form role"
      static let ADD = "Add…"
      static let REMOVE = "Remove"
      static let TRAINING = "Training values"
      static let GAIN = "Gain per foe"
      static let FORMULA = "Formula…"
      static let STAT_CAP = "Most of one stat"
      static let TOTAL_CAP = "Most in all"
      static let POINT = "Gain point"

      /// The tables.
      static let CONTEXTS = "context values"
      static let YIELDS = "yields"
      static let RULES = "rules"
   }

   static let NONE = "(none)"

   /// Columns of the context values that are typed.
   static let VALUES_COLUMN = 2
   static let DEFAULT_COLUMN = 3

   private static let CONTEXTS_HEIGHT = 200.0
   private static let YIELDS_HEIGHT = 170.0
   private static let RULES_HEIGHT = 200.0
   private static let SEPARATOR = ","

   /// The page that shows formulas.
   private static let RULES_PAGE = "rules"

   /// The picked context value's name.
   private var context: String?

   override var id: String { "growth_training" }
   override var title: String { "Growth & training" }
   override var group: BattleGroup { .structure }

   override func pick(_ entry: String) -> Bool
   {
      guard TransformationEdits.context_names(project).contains(entry) else
      {
         return false
      }

      context = entry
      return true
   }

   override func view() -> Node
   {
      let note = "A species' rules (Content > Species: Transformations, Forms) are expressions over the record, its " +
                 "stats (stat.NAME), its species' fields (species.NAME), the trigger, the item and the context " +
                 "values below. Training values are gained for each defeated foe by everyone sharing its experience."

      return .column(
         .label(note, .muted),
         .scroll(.column(.group("Transformation", transformation),
                         .row(.group("Context values", contexts).with(fills: true),
                              .group("Training", training).with(fills: true)),
                         .label("Rules"),
                         rules)).with(fills: true),
         compile_line)
   }

   // -- transformation -----------------------------------------------------------------------------------------------

   private var transformation: Node
   {
      let section = TransformationEdits.section(project)
      let stopped = section.array(TransformationEdits.CANCEL_KEY)?.texts ?? []
      let blocked = section.text(TransformationEdits.BLOCKED_KEY) ?? ""
      let role = section.text(TransformationEdits.FORM_ROLE_KEY) ?? TransformationPanel.NONE
      let roles = TransformationEdits.form_role_choices(project)

      let boxes = TransformationEdits.CANCELLABLE.map { trigger in
         Node.check(trigger, stopped.contains(trigger)) { [weak self] is_on in
            let chosen = TransformationEdits.CANCELLABLE.filter { $0 == trigger ? is_on : stopped.contains($0) }
            self?.set(TransformationEdits.CANCEL_KEY, chosen.isEmpty ? .null : .strings(chosen))
         }
      }

      return .column(
         .row([.label("Player may stop")] + boxes),
         .text(Label.BLOCKED, blocked, placeholder: "none (e.g. held_item == still_stone && trigger != item_use)")
         { [weak self] text in
            if text.trimmed != blocked
            {
               self?.set(TransformationEdits.BLOCKED_KEY, text.is_blank ? .null : .string(text.trimmed))
            }
         },
         .check(Label.LEARN, section[TransformationEdits.LEARN_KEY].flag ?? false)
         { [weak self] is_on in
            self?.set(TransformationEdits.LEARN_KEY, .bool(is_on))
         },
         .choice(Label.FORM_ROLE, TransformationPanel.choices(roles, role), role)
         { [weak self] picked in
            if picked != role
            {
               self?.set(TransformationEdits.FORM_ROLE_KEY, TransformationPanel.value(picked))
            }
         })
   }

   /// The choices with "none" first, and with the one in use when it is none of them.
   private static func choices(_ names: [String], _ used: String) -> [String]
   {
      return [NONE] + names + (used == NONE || names.contains(used) ? [] : [used])
   }

   private static func value(_ picked: String) -> Json { picked == NONE ? .null : .string(picked) }

   private func set(_ field: String, _ value: Json)
   {
      change("Set transformation") { try TransformationEdits.set(project, field, value) }
   }

   // -- context values -----------------------------------------------------------------------------------------------

   private var contexts: Node
   {
      let rows = TransformationEdits.contexts(project)
      context = BattlePanel.kept(context, in: rows.map(\.name))

      let cells = rows.map { row in
         [String(row.index), row.name, TransformationPanel.values(row), TransformationPanel.default_value(row),
          row.source, row.readers.isEmpty ? "-" : row.readers.joined(separator: ", ")].map { DataTable.Cell($0) }
      }
      let columns = [DataTable.Column("#", width: 30), DataTable.Column("Name", width: 110),
                     DataTable.Column("Values (or range lo,hi)", .text, width: 170),
                     DataTable.Column("Default", .text, width: 70), DataTable.Column("From", width: 70),
                     DataTable.Column("Read by")]
      let table = DataTable(columns, cells, selected: rows.firstIndex { $0.name == context },
                            select: { [weak self] in
                               self?.context = rows[$0].name
                               self?.refresh()
                            },
                            commit: { [weak self] in self?.type(rows[$0], $1, $2) })

      return .column(
         Node(.table(table)).with(key: Label.CONTEXTS, height: TransformationPanel.CONTEXTS_HEIGHT),
         .row(.button(Label.ADD) { [weak self] in self?.add_context() }.with(tip: "Add a context value"),
              .button(Label.REMOVE) { [weak self] in self?.remove_context() }
                 .with(tip: "Remove the selected value (no rule reads it)", enabled: context != nil)))
   }

   private static func values(_ row: TransformationEdits.Context) -> String
   {
      return row.values.isEmpty ? "\(row.range.lo)\(SEPARATOR)\(row.range.hi)" : row.values.joined(separator: ", ")
   }

   private static func default_value(_ row: TransformationEdits.Context) -> String
   {
      return row.values.indices.contains(row.default) ? row.values[row.default] : String(row.default)
   }

   private static func parts(_ text: String) -> [String]
   {
      return text.split(separator: SEPARATOR).map { String($0).trimmed }.filter { !$0.isEmpty }
   }

   private func add_context()
   {
      let title = "Add context value"

      guard let name = ask(title, "Name (a lower-case identifier):"),
            let values = host.ask_text(title, "Value names, comma separated (empty: a number):", start: "") else
      {
         return
      }

      let names = TransformationPanel.parts(values)
      change(title)
      {
         _ = try TransformationEdits.add_context(project, name, values: names.isEmpty ? nil : names)
         context = name
      }
   }

   private func remove_context()
   {
      if let context
      {
         change("Remove context value") { try TransformationEdits.remove_context(project, context) }
      }
   }

   private func type(_ row: TransformationEdits.Context, _ column: Int, _ text: String)
   {
      if column == TransformationPanel.DEFAULT_COLUMN
      {
         let typed = text.trimmed
         let value = Int(typed).map(Json.int) ?? (typed.isEmpty ? .null : .string(typed))
         set(row.name, TransformationEdits.DEFAULT_KEY, value)
         return
      }

      let parts = TransformationPanel.parts(text)
      let numbers = parts.compactMap { Int($0) }

      if !parts.isEmpty, numbers.count == parts.count
      {
         set(row.name, TransformationEdits.RANGE_KEY, .integers(numbers))
      }
      else if may_order(row.name, parts)
      {
         set(row.name, TransformationEdits.VALUES_KEY, parts.isEmpty ? .null : .strings(parts))
      }
      else
      {
         refresh()
      }
   }

   /// The values are numbered by their place, so the user is asked before one moves or goes.
   private func may_order(_ name: String, _ values: [String]) -> Bool
   {
      guard let warning = TransformationEdits.order_warning(project, name, values) else
      {
         return true
      }

      return host.confirm("Context values", "\(warning)\n\nChange them anyway?", action: "Change")
   }

   private func set(_ name: String, _ field: String, _ value: Json)
   {
      change("Set context value") { try TransformationEdits.set_context(project, name, field, value) }
   }

   // -- training -----------------------------------------------------------------------------------------------------

   private var training: Node
   {
      let section = TrainingEdits.section(project)
      let is_on = section != nil
      let gain = section?.text(TrainingEdits.GAIN_KEY)
      let formulas = TrainingEdits.gain_formulas(project)
      let point = section?.text(TrainingEdits.POINT_KEY) ?? TransformationPanel.NONE
      let most = TrainingEdits.stat_cap_max(project)

      return .column(
         .check(Label.TRAINING, is_on) { [weak self] in self?.switch_training($0) },
         .row(.choice(Label.GAIN, formulas + (gain.map { formulas.contains($0) ? [] : [$0] } ?? []), gain)
              { [weak self] picked in
                 self?.set_training(TrainingEdits.GAIN_KEY, .string(picked), from: Json.optional(gain))
              }.with(enabled: is_on),
              .label("(\(TrainingEdits.GAIN_ARGUMENTS.joined(separator: ", ")))", .muted),
              .button(Label.FORMULA) { [weak self] in self?.open_formula(gain) }
                 .with(tip: "Show the formula on Logic > Rules", enabled: gain != nil)),
         cap(Label.STAT_CAP, TrainingEdits.STAT_CAP_KEY, section, most),
         cap(Label.TOTAL_CAP, TrainingEdits.TOTAL_CAP_KEY, section, most * project.stat_names.count),
         .choice(Label.POINT, TransformationPanel.choices(TrainingEdits.points(project), point), point)
         { [weak self] picked in
            self?.set_training(TrainingEdits.POINT_KEY, TransformationPanel.value(picked),
                               from: TransformationPanel.value(point))
         }.with(enabled: is_on),
         .label("Yields"),
         yields(section))
   }

   private func cap(_ label: String, _ key: String, _ section: JsonObject?, _ most: Int) -> Node
   {
      let value = section?.integer(key) ?? 0
      return .number(label, value, 0...max(most, value)) { [weak self] typed in
         self?.set_training(key, .int(typed), from: .int(value))
      }.with(enabled: section != nil)
   }

   private func yields(_ section: JsonObject?) -> Node
   {
      let given = section?.child(TrainingEdits.YIELDS_KEY) ?? JsonObject()
      let stats = project.stat_names
      let choices = [TransformationPanel.NONE] + SpeciesFieldEdits.names(project)

      let rows = stats.map { [DataTable.Cell($0), DataTable.Cell(given.text($0) ?? TransformationPanel.NONE)] }
      let columns = [DataTable.Column("Stat"),
                     DataTable.Column("Yield field", section == nil ? .fixed : .choice(choices))]
      let table = DataTable(columns, rows, commit: { [weak self] row, _, picked in
         self?.change("Training yield")
         {
            try self.map
            {
               try TrainingEdits.set_yield($0.project, stats[row], TransformationPanel.value(picked).text)
            }
         }
      })

      return Node(.table(table)).with(key: Label.YIELDS, height: TransformationPanel.YIELDS_HEIGHT)
   }

   private func switch_training(_ is_on: Bool)
   {
      guard is_on else
      {
         change("Training off") { try TrainingEdits.disable(project) }
         return
      }

      guard let gain = TrainingEdits.gain_formulas(project).first else
      {
         say("The ruleset has no formula taking (\(TrainingEdits.GAIN_ARGUMENTS.joined(separator: ", "))): add one " +
             "on Logic > Rules")
         refresh()
         return
      }

      change("Training on") { try TrainingEdits.enable(project, gain: gain) }
   }

   private func set_training(_ field: String, _ value: Json, from old: Json)
   {
      if value != old
      {
         change("Set training") { try TrainingEdits.set(project, field, value) }
      }
   }

   private func open_formula(_ name: String?)
   {
      if !on_show(TransformationPanel.RULES_PAGE, name)
      {
         say("The Rules page does not show the formula \(name ?? "")")
      }
   }

   // -- rules --------------------------------------------------------------------------------------------------------

   private var rules: Node
   {
      let rows = TransformationEdits.rules(project).map { row in
         [String(row.id), row.owner, row.when, row.on.joined(separator: ", "), row.reads.joined(separator: ", ")]
            .map { DataTable.Cell($0) }
      }
      let columns = [DataTable.Column("#", width: 30), DataTable.Column("Rule", width: 200),
                     DataTable.Column("When", width: 260), DataTable.Column("Looked at on", width: 160),
                     DataTable.Column("Reads")]
      return Node(.table(DataTable(columns, rows)))
         .with(key: Label.RULES, height: TransformationPanel.RULES_HEIGHT)
   }
}
