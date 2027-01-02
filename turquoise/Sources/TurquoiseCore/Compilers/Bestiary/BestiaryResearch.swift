/// The research function: tasks whose counters events raise, with points for their steps, and levels.
struct BestiaryResearch
{
   private typealias Task = CompiledBestiary.Task

   private let file: String
   private let parameters: [BestiaryParameter]
   private let entries: [CompiledBestiary.Entry]
   private let entry_places: [String: Int]

   /// The battle data's moves, by number; nil: there is no battle data.
   private let moves: [String]?

   static func compile(_ function: CompiledBestiary.Function, _ compiled: CompiledBestiary,
                       moves: [String]?) throws -> CompiledBestiary.Research
   {
      let places = Dictionary(uniqueKeysWithValues: compiled.entries.enumerated().map { ($1.key, $0) })
      let reader = BestiaryResearch(file: compiled.file, parameters: compiled.parameters, entries: compiled.entries,
                                    entry_places: places, moves: moves)
      return try reader.research(function)
   }

   private func research(_ function: CompiledBestiary.Function) throws -> CompiledBestiary.Research
   {
      let where_ = "\(file): function \(JsonText.repr(function.name))"
      let given = function.source["tasks"]

      guard let listed = (given.is_null ? [] : given).array, listed.count <= BestiaryFormat.MAX_TASKS else
      {
         throw ManifestError("\(where_): tasks lists up to \(BestiaryFormat.MAX_TASKS) tasks, each {\"name\", " +
                             "\"event\", \"counter\", \"steps\", \"points\"}")
      }

      var names: Set<String> = []
      let tasks = try listed.items.enumerated().map { try task($1, "\(where_) tasks[\($0)]", where_, &names) }
      try check_counters(tasks, where_)
      let (steps, chosen) = tasks.reduce((0, 0)) { ($0.0 + $1.steps.count, $0.1 + ($1.entries?.count ?? 0)) }

      guard max(steps, chosen) <= BestiaryFormat.MAX_RECORDS else
      {
         throw ManifestError("\(where_): too many steps or task entries " +
                             "(at most \(BestiaryFormat.MAX_RECORDS) of each)")
      }

      return CompiledBestiary.Research(tasks: tasks, levels: try levels(function.source["levels"], where_))
   }

   private func levels(_ value: Json, _ where_: String) throws -> [Int]
   {
      guard let listed = (value.is_null ? [] : value).array, listed.count <= BestiaryFormat.MAX_LEVELS else
      {
         throw ManifestError("\(where_): levels lists the points of each research level (up to " +
                             "\(BestiaryFormat.MAX_LEVELS)), rising")
      }

      let levels = try listed.items.enumerated().map {
         try BestiaryFormat.integer($1, 1, BestiaryFormat.MAX_LEVEL_POINTS, "\(where_) levels[\($0)]")
      }

      guard BestiaryFormat.rises(levels) else
      {
         throw ManifestError("\(where_): levels must rise (each needs more points than the one before)")
      }

      return levels
   }

   private func task(_ value: Json, _ place: String, _ where_: String,
                     _ names: inout Set<String>) throws -> CompiledBestiary.Task
   {
      let given = try BestiaryFormat.check_keys(value, BestiaryFormat.TASK_KEYS, place)
      let name = try BestiaryFormat.name(given, "name", place, &names)
      let at = "\(where_) task \(JsonText.repr(name))"

      guard let event = given.text("event").flatMap(BestiaryFormat.TASK_EVENTS.firstIndex) else
      {
         throw ManifestError("\(at): event is one of \(BestiaryFormat.TASK_EVENTS.joined(separator: ", ")), got " +
                             JsonText.repr(given["event"]))
      }

      let counters = parameters.filter { $0.is_saved && $0.kind == .number && !$0.is_list }.map(\.name)

      guard let counter_name = given.text("counter"), counters.contains(counter_name),
            let counter = parameters.firstIndex(where: { $0.name == counter_name }) else
      {
         let known = counters.isEmpty ? "the manifest declares none" : counters.joined(separator: ", ")
         throw ManifestError("\(at): counter names a save number parameter of the entry (\(known)), got " +
                             JsonText.repr(given["counter"]))
      }

      let move = try move(given["move"], event, at)
      let steps = try steps(given["steps"], parameters[counter], at)
      let points = try points(given["points"], steps.count, at)
      return CompiledBestiary.Task(name: name, event: event, move: move, move_name: given.text("move"),
                                   counter: counter, counter_name: counter_name,
                                   steps: zip(steps, points).map { ($0, $1) },
                                   entries: try chosen(given["entries"], at))
   }

   private func move(_ value: Json, _ event: Int, _ where_: String) throws -> Int?
   {
      guard !value.is_null else
      {
         return nil
      }

      guard BestiaryFormat.TASK_EVENTS[event] == BestiaryFormat.MOVE_EVENT else
      {
         throw ManifestError("\(where_): move filters a \(BestiaryFormat.MOVE_EVENT) task only")
      }

      guard let moves else
      {
         throw ManifestError("\(where_): move names a move of the battle manifest, but the project names " +
                             "none (\"battle\")")
      }

      guard let move = value.text.flatMap(moves.firstIndex) else
      {
         throw ManifestError("\(where_): unknown move \(JsonText.repr(value)) (not in the battle manifest)")
      }

      return move
   }

   private func steps(_ value: Json, _ counter: BestiaryParameter, _ where_: String) throws -> [Int]
   {
      guard let listed = value.array, (1...BestiaryFormat.MAX_STEPS).contains(listed.count) else
      {
         throw ManifestError("\(where_): steps lists 1 to \(BestiaryFormat.MAX_STEPS) counter values, rising")
      }

      let steps = try listed.items.enumerated().map {
         try BestiaryFormat.integer($1, 1, counter.highest, "\(where_) steps[\($0)] (counter " +
                                    "\(JsonText.repr(counter.name)) reaches \(counter.highest))")
      }

      guard BestiaryFormat.rises(steps) else
      {
         throw ManifestError("\(where_): steps must rise (each above the one before)")
      }

      return steps
   }

   /// The points of each step: one number for all, or one each.
   private func points(_ value: Json, _ count: Int, _ where_: String) throws -> [Int]
   {
      guard let listed = value.array else
      {
         let points = try BestiaryFormat.integer(value, 0, BestiaryFormat.MAX_STEP_POINTS, "\(where_) points")
         return Array(repeating: points, count: count)
      }

      guard listed.count == count else
      {
         throw ManifestError("\(where_): points is a number or one number per step (\(count))")
      }

      return try listed.items.enumerated().map {
         try BestiaryFormat.integer($1, 0, BestiaryFormat.MAX_STEP_POINTS, "\(where_) points[\($0)]")
      }
   }

   private func chosen(_ value: Json, _ where_: String) throws -> [Int]?
   {
      guard !value.is_null else
      {
         return nil
      }

      guard let keys = value.array, keys.count > 0, Set(keys.items.map(\.words)).count == keys.count else
      {
         throw ManifestError("\(where_): entries lists entry keys, each once (leave it out for every entry)")
      }

      return try keys.items.map { key in
         guard let entry = try BestiaryFormat.look_up(key, entry_places, file) else
         {
            throw ManifestError("\(where_): unknown entry \(JsonText.repr(key))")
         }

         return entry
      }.sorted()
   }

   /// Refuses two tasks of one entry with the same counter: one event would raise it twice.
   private func check_counters(_ tasks: [Task], _ where_: String) throws
   {
      for (i, task) in tasks.enumerated()
      {
         for other in tasks.dropFirst(i + 1) where other.counter == task.counter
         {
            let all = Set(entries.indices)
            let both = (task.entries.map(Set.init) ?? all).intersection(other.entries.map(Set.init) ?? all)

            if let first = both.min()
            {
               throw ManifestError("\(where_): tasks \(JsonText.repr(task.name)) and \(JsonText.repr(other.name)) " +
                                   "share the counter \(JsonText.repr(task.counter_name)) on entry " +
                                   "\(JsonText.repr(entries[first].key)); give each task its own counter")
            }
         }
      }
   }
}

extension CompiledBestiary.Research
{
   /// The steps of a task an entry has reached; 0 when it is none of the entry's.
   func steps(_ task: Int, entry: Int, _ counters: [Int: Int]) -> Int
   {
      let task = tasks[task]

      guard task.entries?.contains(entry) != false else
      {
         return 0
      }

      let value = counters[task.counter] ?? 0
      return task.steps.prefix { value >= $0.least }.count
   }

   /// The points of every step of its tasks an entry has reached.
   func points(entry: Int, _ counters: [Int: Int]) -> Int
   {
      return tasks.indices.reduce(0) { sum, task in
         tasks[task].steps.prefix(steps(task, entry: entry, counters)).reduce(sum) { $0 + $1.points }
      }
   }

   /// The level some points reach.
   func level(_ points: Int) -> Int { levels.filter { points >= $0 }.count }
}
