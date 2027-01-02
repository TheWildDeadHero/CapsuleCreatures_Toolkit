/// The Pipelines & Points page: the steps the engine computes a hit, odds and rewards with, the points where handlers
/// change a value, and a calculator that shows one hit step by step.
///
/// The steps run from top to bottom, which is also the order of the random draws. A pipeline the ruleset leaves out
/// shows the engine's own steps; the first change starts from them.
final class PipelinesPointsPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let PIPELINE = "Pipeline"
      static let STEPS = "steps"
      static let VARIABLE = "Variable"
      static let EXPRESSION = "step expression"
      static let POINT = "Point"
      static let LOWEST = "Clamp from"
      static let HIGHEST = "to"
      static let CALCULATOR = "calculator"
      static let POINTS = "points"
      static let POINT_TABLE = "point table"
   }

   /// The two ends of a let step's limits, as they are typed.
   private struct Limits
   {
      var lowest: String
      var highest: String
   }

   private static let STEPS_WIDTH = 480.0
   private static let VARIABLE_KEYS = ["let": "let", "point": "on", "roll": "roll"]

   /// What a new step starts with when no step is picked.
   private static let NEW_VARIABLE = "v"
   private static let NEW_EXPRESSION = "0"
   private static let NEW_ROLL = "roll"

   /// A roll of one value: it is drawn, and always 0.
   private static let NEW_SPAN = "1"

   private var pipeline = PipelineEdits.NAMES[0]
   private var step: Int? = 0

   /// An end of the picked step's limits without the other one yet.
   private var limits: Limits?
   private var tab = Key.CALCULATOR
   private let fields = ExpressionFields()
   private let calculator: DamageCalculator

   /// The point picked in the table.
   var point: String?

   required init(_ project: BattleProject)
   {
      calculator = DamageCalculator(project)
      super.init(project)
      fields.on_typed = { [weak self] in self?.refresh() }
      calculator.on_change = { [weak self] in self?.refresh() }
      calculator.word = { [weak self] in self?.word($0) ?? $0 }
   }

   override var id: String { "pipelines" }
   override var title: String { "Pipelines & Points" }
   override var group: BattleGroup { .logic }

   /// Picks a pipeline or a point by name.
   override func pick(_ entry: String) -> Bool
   {
      if PipelineEdits.NAMES.contains(entry)
      {
         show(entry)
         return true
      }

      guard PipelineEdits.point_names(project).contains(entry) else
      {
         return false
      }

      (point, tab) = (entry, Key.POINTS)
      refresh()
      return true
   }

   override func leave() { fields.finish() }

   private func show(_ name: String)
   {
      select(nil)
      (pipeline, step) = (name, 0)
      refresh()
   }

   private func select(_ index: Int?)
   {
      fields.finish()
      fields.clear()
      (step, limits) = (index, nil)
      refresh()
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private var steps: [Json] { (try? PipelineEdits.shown_steps(project, pipeline)) ?? [] }
   private var is_default: Bool { (try? PipelineEdits.is_engine_default(project, pipeline)) == true }

   override func view() -> Node
   {
      let steps = self.steps
      step = step.flatMap { steps.isEmpty ? nil : min($0, steps.count - 1) }

      let tabs = Tabs([Tabs.Tab(Key.CALCULATOR, "Damage calculator"), Tabs.Tab(Key.POINTS, "Points")], selected: tab,
                      content: (tab == Key.CALCULATOR ? calculator.view() : points_view).with(key: tab, fills: true))
      { [weak self] in
         self?.tab = $0
         self?.refresh()
      }

      return .split(is_horizontal: true, steps_view(steps).with(width: PipelinesPointsPanel.STEPS_WIDTH),
                    .column(Node(.tabs(tabs)).with(fills: true), compile_line).with(fills: true))
   }

   private func steps_view(_ steps: [Json]) -> Node
   {
      let report = try? PipelineTrace.report(project, pipeline)

      // Without the ruleset's own analysis there are no rows, and then none fit.
      let rows = report?.rows.count == steps.count ? report?.rows ?? [] : []
      let inputs = ((try? PipelineEdits.inputs(pipeline)) ?? []).joined(separator: ", ")
      let outputs = ((try? PipelineEdits.outputs(pipeline)) ?? []).joined(separator: ", ")
      let is_default = self.is_default
      let note = "\(PipelineEdits.default_note(pipeline)): the ruleset leaves it out; an edit starts from these steps"

      var list = EntryList(steps.enumerated().map { entry($0, $1, rows, is_default) }, selected: step.map(String.init))
      { [weak self] in
         self?.select(Int($0))
      }
      list.drop = { [weak self] dragged, target, place in
         if let from = Int(dragged), let to = Int(target)
         {
            self?.drop(from, at: place == .below ? to + 1 : to)
         }
      }

      let adds = PipelineEdits.STEP_KINDS.map { kind in
         Node.button("Add \(kind)") { [weak self] in self?.add(kind) }
            .with(tip: "Add a \(kind) step after the selected one")
      }
      let has_step = step != nil

      return .column(
         .choice(Key.PIPELINE, PipelineEdits.NAMES, pipeline) { [weak self] in self?.show($0) },
         .label("Inputs: \(inputs). Sets: \(outputs) (the first is the result).", .muted),
         RulesetLanguage.PIPELINES.contains { $0.name == pipeline && $0.default_steps != nil } ? .row(
            .label(is_default ? note : "", .muted).with(fills: true),
            .button("Engine default") { [weak self] in self?.reset() }
               .with(tip: "Leave this pipeline out of the ruleset: the engine runs its default steps",
                     enabled: !is_default)) : nil,
         Node(.list(list)).with(key: Key.STEPS, fills: true),
         report?.problem.map { .label("Not analysed: \($0)", .error) },
         .row(adds + [
            .button("Remove") { [weak self] in self?.remove() }
               .with(tip: "Remove the selected step", enabled: has_step),
            .button("Up") { [weak self] in self?.move(by: -1) }
               .with(tip: "Run the selected step earlier", enabled: has_step),
            .button("Down") { [weak self] in self?.move(by: 1) }
               .with(tip: "Run the selected step later", enabled: has_step)]),
         step.map { .group("Step", editor($0, steps[$0], rows)) })
   }

   private func entry(_ index: Int, _ step: Json, _ rows: [PipelineTrace.Row], _ is_default: Bool) -> ListEntry
   {
      let text: String

      do
      {
         text = try PipelineEdits.text(of: step)
      }
      catch
      {
         text = "(not a step: \(words(for: error)))"
      }

      let row = rows.indices.contains(index) ? rows[index] : nil
      let found = row.map { "-> [\($0.bounds.lo), \($0.bounds.hi)]" + ($0.clamp_active ? "  clamps" : "") }
      return ListEntry(String(index), "\(index)  \(text)", detail: found ?? "", style: is_default ? .muted : .normal)
   }

   // -- the picked step ----------------------------------------------------------------------------------------------

   private func editor(_ index: Int, _ step: Json, _ rows: [PipelineTrace.Row]) -> Node
   {
      guard let kind = try? PipelineEdits.kind(of: step), let values = step.object else
      {
         return .label("This is no step the engine knows.", .error)
      }

      let key = PipelinesPointsPanel.VARIABLE_KEYS[kind]!
      let row = rows.indices.contains(index) ? rows[index] : nil

      return .column(
         .label("Kind: \(kind)"),
         .text(Key.VARIABLE, values[key].words) { [weak self] in self?.set(key, .string($0.trimmed)) },
         content(kind, values, index),
         kind == "let" ? limits_view(values) : nil,
         .label("Analysed: " + (row.map(PipelinesPointsPanel.analysis) ??
                                "(the ruleset does not compile: no analysis)"), .muted),
         row.flatMap(PipelinesPointsPanel.clamping))
   }

   private func content(_ kind: String, _ values: JsonObject, _ index: Int) -> Node
   {
      if kind == "point"
      {
         let names = PipelineEdits.point_names(project)
         let point = values["point"].words
         return .choice(Key.POINT, names.contains(point) ? names : names + [point], point) { [weak self] in
            self?.set("point", .string($0))
         }
      }

      let (label, key) = kind == "let" ? ("Expression", "expr") : ("Span", "span")
      let names = try? ExpressionNames.of_pipeline(project, pipeline, before: index)
      let node = FormulaLook.node(fields, Key.EXPRESSION, values.has(key) ? values[key].words : "", names)
      { [weak self] in
         self?.set(key, .string($0)) ?? false
      }
      return .row(.label(label), node)
   }

   private func limits_view(_ values: JsonObject) -> Node
   {
      let ends = values.array("range")?.items.map(\.words) ?? []
      let shown = limits ?? Limits(lowest: ends.first ?? "", highest: ends.last ?? "")
      let tip = "A whole number or a constant's name; both empty: no clamp"

      return .row(
         .text(Key.LOWEST, shown.lowest)
         { [weak self] in
            self?.set(Limits(lowest: $0.trimmed, highest: shown.highest))
         }.with(tip: tip, fills: true),
         .text(Key.HIGHEST, shown.highest)
         { [weak self] in
            self?.set(Limits(lowest: shown.lowest, highest: $0.trimmed))
         }.with(tip: tip, fills: true))
   }

   private static func analysis(_ row: PipelineTrace.Row) -> String
   {
      let bounds = "[\(row.bounds.lo), \(row.bounds.hi)]"
      return row.analysed.map { "[\($0.lo), \($0.hi)] before the clamp; \(row.variable) is \(bounds) after it" } ??
             "\(row.variable) is \(bounds) after this step"
   }

   private static func clamping(_ row: PipelineTrace.Row) -> Node?
   {
      guard row.range != nil else
      {
         return nil
      }

      return row.clamp_active ? .label("The clamp can engage: some values are cut to the range.", .warning)
             : .label("The clamp never engages (the value always fits).", .muted)
   }

   // -- changes of the steps -----------------------------------------------------------------------------------------

   /// Changes the steps, then picks one; what is being typed is taken first.
   private func change_steps(_ label: String, then next: Int?, _ work: () throws -> Void)
   {
      guard fields.finish() else
      {
         return
      }

      if change_ruleset(label, work)
      {
         select(next)
      }
   }

   private func add(_ kind: String)
   {
      fields.finish()
      let steps = self.steps
      let values = step.flatMap { steps.indices.contains($0) ? steps[$0].object : nil }
      let variable = values.flatMap { values in ["on", "let", "roll"].lazy.compactMap { values.text($0) }.first }
      let (name, text): (String, String)

      switch kind
      {
         case "let":
            let start = variable ?? PipelinesPointsPanel.NEW_VARIABLE
            (name, text) = (start, variable ?? PipelinesPointsPanel.NEW_EXPRESSION)

         case "point":
            guard let first = PipelineEdits.point_names(project).first else
            {
               say("The ruleset has no points: add one first.")
               return
            }

            (name, text) = (variable ?? PipelinesPointsPanel.NEW_VARIABLE, first)

         default:
            (name, text) = (PipelinesPointsPanel.NEW_ROLL, PipelinesPointsPanel.NEW_SPAN)
      }

      let place = step.map { $0 + 1 } ?? steps.count
      change_steps("Add \(kind) step", then: place)
      {
         _ = try PipelineEdits.add_step(project, pipeline, PipelineEdits.new_step(kind, name, text), at: place)
      }
   }

   private func remove()
   {
      if let step
      {
         change_steps("Remove step", then: step) { _ = try PipelineEdits.remove_step(project, pipeline, step) }
      }
   }

   private func move(by delta: Int)
   {
      if let step
      {
         move(step, to: step + delta)
      }
   }

   /// Moves a step one place at a time, as one undo step.
   private func move(_ index: Int, to target: Int)
   {
      guard target != index, steps.indices.contains(target) else
      {
         return
      }

      let delta = target > index ? 1 : -1
      change_steps("Move step", then: target)
      {
         for place in stride(from: index, to: target, by: delta)
         {
            _ = try PipelineEdits.move_step(project, pipeline, place, by: delta)
         }
      }
   }

   /// Lets a dragged step go before another one.
   private func drop(_ index: Int, at place: Int) { move(index, to: place > index ? place - 1 : place) }

   private func reset()
   {
      change_steps("Engine default pipeline", then: 0) { _ = try PipelineEdits.reset(project, pipeline) }
   }

   /// Changes one key of the picked step; says whether it was taken.
   @discardableResult
   private func set(_ key: String, _ value: Json) -> Bool
   {
      guard let step, steps.indices.contains(step), let old = steps[step].object else
      {
         return false
      }

      guard old[key] != value else
      {
         return true
      }

      return change_ruleset("Step \(key)") { try PipelineEdits.set_step(project, pipeline, step, key, value) }
   }

   private func set(_ given: Limits)
   {
      guard given.lowest.isEmpty == given.highest.isEmpty else
      {
         // The other end is still to come.
         limits = given
         refresh()
         return
      }

      limits = nil
      set("range", given.lowest.isEmpty ? nil : .array(JsonArray([given.lowest, given.highest].map(Self.limit))))
      refresh()
   }

   /// An end of a range as typed: a whole number or a constant's name.
   static func limit(_ text: String) -> Json { PythonNumber.parse(text).map(Json.int) ?? .string(text.trimmed) }
}
