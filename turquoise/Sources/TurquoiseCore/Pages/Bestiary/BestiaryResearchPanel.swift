/// The research tasks: events the engine counts for an entry and the points their steps give; and the points each
/// research level needs. A preview shows an entry's points and level.
final class BestiaryResearchPanel: BestiaryPanel
{
   static let TASKS = "tasks"

   private static let NUMBER_WIDTH = 44.0
   private static let ANY_MOVE = "(any move)"
   private static let NEW_NAME = "task"
   private static let NEW_STEPS = [1]
   private static let NEW_POINTS = 10

   /// The number a new task's name gets when the plain name is taken.
   private static let SECOND = 2

   /// The chosen task's name, and what was entered for it and not applied yet.
   private(set) var chosen: String?
   private var entered: [String: String] = [:]
   private var levels: String?

   private var entry: String?
   private var counters = ""

   override func view() -> Node
   {
      guard bestiary.function(.research) != nil else
      {
         return .column(.label("The bestiary declares no research function.", .muted),
                        button("Add research function",
                               "Tasks whose counters the engine raises on events, and research levels") { [self] in
                           attempt("Add research function") { try bestiary.add_function("research", kind: "research") }
                        })
      }

      let names = bestiary.task_names
      let settled = BestiaryPanel.settled(chosen, in: names)

      if settled != chosen
      {
         (chosen, entered) = (settled, [:])
      }

      let task = chosen.flatMap { try? bestiary.task($0) }
      return Node.split(is_horizontal: true, tasks_view(names).with(fills: true),
                        .scroll(.column(task.map(task_view), preview)).with(fills: true)).with(fills: true)
   }

   private func choose(_ name: String?)
   {
      (chosen, entered) = (name, [:])
      refresh()
   }

   // -- the tasks ----------------------------------------------------------------------------------------------------

   private func tasks_view(_ names: [String]) -> Node
   {
      let columns = [DataTable.Column("#", width: BestiaryResearchPanel.NUMBER_WIDTH)] +
                    ["Task", "Event", "Counter", "Steps", "Points", "Move", "Entries"].map { DataTable.Column($0) }
      let rows = bestiary.research_tasks.enumerated().map { i, task in
         ["\(i + 1)", task["name"].words, task.text("event") ?? "", task.text("counter") ?? "",
          BestiaryText.format(numbers: task["steps"]), BestiaryText.format(numbers: task["points"]),
          task.text("move") ?? "", BestiaryText.joined(task.array("entries")?.items.map(\.words) ?? [])]
            .map { DataTable.Cell($0) }
      }
      let table = DataTable(columns, rows, selected: chosen.flatMap { names.firstIndex(of: $0) }, select: { [self] in
         choose(names[$0])
      })
      let has_one = chosen != nil
      return .column(
         .label("Tasks (an event raises the entry's counter; each step reached gives its points)", .muted),
         Node(.table(table)).with(key: BestiaryResearchPanel.TASKS, fills: true),
         .row(button("Add task", "A task counting creatures seen, on the first counter without a task")
              { [self] in
                 add()
              },
              button("Remove", "Its counter stays", enabled: has_one) { [self] in
                 chosen.map { name in _ = attempt("Remove task") { try bestiary.remove_task(name) } }
              },
              button("Up", enabled: has_one) { [self] in move(by: -1) },
              button("Down", enabled: has_one) { [self] in move(by: 1) }),
         .row(Node.text("Levels", levels ?? BestiaryText.format(numbers: bestiary.research_levels),
                        placeholder: "points of level 1, 2, ... rising (a, b, c)") { [self] in
                 levels = $0
                 refresh()
              }.with(fills: true),
              button("Apply levels", "Store the points each level needs") { [self] in set_levels() }))
   }

   private func add()
   {
      let used = Set(bestiary.research_tasks.compactMap { $0.text("counter") })
      var made: String?
      attempt("Add task")
      {
         // No two tasks of an entry share a counter.
         guard let counter = bestiary.counters.first(where: { !used.contains($0) }) else
         {
            throw DocumentError("every counter has a task (declare a save number parameter for it: Parameters tab)")
         }

         let taken = bestiary.task_names
         var name = BestiaryResearchPanel.NEW_NAME
         var number = BestiaryResearchPanel.SECOND

         while taken.contains(name)
         {
            name = "\(BestiaryResearchPanel.NEW_NAME)\(number)"
            number += 1
         }

         var task = Bestiary.TaskChange()
         task.event = BestiaryFormat.TASK_EVENTS.last
         task.counter = counter
         task.steps = BestiaryResearchPanel.NEW_STEPS
         task.points = .int(BestiaryResearchPanel.NEW_POINTS)
         try bestiary.add_task(name, task)
         made = name
      }
      made.map { choose($0) }
   }

   private func move(by delta: Int)
   {
      chosen.map { name in _ = attempt("Move task") { try bestiary.move_task(name, by: delta) } }
   }

   private func set_levels()
   {
      let text = levels ?? BestiaryText.format(numbers: bestiary.research_levels)

      if attempt("Research levels", { try bestiary.set_levels(try BestiaryText.numbers(text, "levels")) })
      {
         levels = nil
         refresh()
      }
   }

   // -- the chosen task ----------------------------------------------------------------------------------------------

   private func task_view(_ task: JsonObject) -> Node
   {
      let name = task["name"].words

      func text(_ key: String, _ value: String) -> String { entered[key] ?? value }

      func enter(_ key: String) -> (String) -> Void
      {
         return { [self] in
            entered[key] = $0
            refresh()
         }
      }

      let moves = [BestiaryResearchPanel.ANY_MOVE] + bestiary.move_names
      let values = [text("name", name), text("event", task.text("event") ?? ""),
                    text("counter", task.text("counter") ?? ""),
                    text("steps", BestiaryText.format(numbers: task["steps"])),
                    text("points", BestiaryText.format(numbers: task["points"])),
                    text("move", task.text("move") ?? BestiaryResearchPanel.ANY_MOVE),
                    text("entries", BestiaryText.joined(task.array("entries")?.items.map(\.words) ?? []))]
      return .group("The chosen task", .column(
         .text("Name", values[0], enter("name")),
         .choice("Event", BestiaryFormat.TASK_EVENTS, values[1], enter("event")),
         .choice("Counter", bestiary.counters, values[2], enter("counter")),
         .text("Steps", values[3], placeholder: "the counter's values, rising (a, b)", enter("steps")),
         .text("Points", values[4], placeholder: "a number for every step, or one per step", enter("points")),
         .text("Move", values[5], names: moves, enter("move")),
         .text("Entries", values[6], placeholder: "every entry (or a, b)", enter("entries")),
         .row(button("Apply", "Store the task's settings") { [self] in apply(name, values) })).with(key: name))
   }

   /// Stores what the form holds: a value per field, in its order.
   private func apply(_ name: String, _ values: [String])
   {
      let new_name = values[0].trimmed
      let is_done = attempt("Research task")
      {
         var task = Bestiary.TaskChange()
         task.name = new_name.isEmpty ? nil : new_name
         task.event = values[1].isEmpty ? nil : values[1]
         task.counter = values[2].isEmpty ? nil : values[2]
         task.steps = try BestiaryText.numbers(values[3], "steps")
         task.points = try BestiaryText.points(values[4])
         task.move = values[5] == BestiaryResearchPanel.ANY_MOVE ? "" : values[5].trimmed
         task.entries = BestiaryText.names(values[6])
         try bestiary.set_task(name, task)
      }

      if is_done
      {
         choose(new_name.isEmpty ? name : new_name)
      }
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   private var preview: Node
   {
      let keys = bestiary.entry_keys
      entry = BestiaryPanel.settled(entry, in: keys)
      return .group("Preview", .column(
         .choice("Entry", keys, entry) { [self] in
            entry = $0
            refresh()
         },
         .text("Counters", counters, placeholder: "COUNTER=N, ...") { [self] in
            counters = $0
            refresh()
         },
         .label(progress).with(key: "preview")))
   }

   /// The entry's tasks, points and level.
   private var progress: String
   {
      guard let entry else
      {
         return ""
      }

      do
      {
         guard let view = try bestiary.research(entry, try BestiaryPanel.counters(counters)) else
         {
            return "Not computed: \(bestiary.error ?? "no research function")"
         }

         let tasks = view.tasks.map {
            "\($0.task): \($0.counter) \($0.value), steps \($0.reached) of \($0.steps), \($0.points) points"
         }
         return ((tasks.isEmpty ? ["No task is the entry's."] : tasks) +
                 ["\(view.points) points: level \(view.level) of \(view.levels.count)"]).joined(separator: "\n")
      }
      catch
      {
         return words(for: error)
      }
   }
}
