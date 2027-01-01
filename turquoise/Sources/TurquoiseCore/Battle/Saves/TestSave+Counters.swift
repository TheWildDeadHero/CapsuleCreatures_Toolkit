/// The step counters of a test save. Changes run inside `change`.
extension TestSave
{
   private static let COUNTERS_KEY = "step_counters"

   /// A step effect and what the save has counted.
   public struct Counter
   {
      public let name: String
      public let counted: Int

      /// The steps between two runs.
      public let every: Int
   }

   /// The counters the save states.
   var counted: [(name: String, steps: Int)]
   {
      return TestSave.members(of: data.child(TestSave.COUNTERS_KEY)).compactMap { name, steps in
         steps.integer.map { (name, $0) }
      }
   }

   /// Every step effect with its counter, 0 when the save states none.
   public func counters() throws -> [Counter]
   {
      let given = Dictionary(counted.map { ($0.name, $0.steps) }, uniquingKeysWith: { $1 })
      return try StepEffectEdits.rows(project).map { Counter(name: $0.name, counted: given[$0.name] ?? 0,
                                                             every: $0.every) }
   }

   /// Sets how many steps a step effect has counted.
   public func set_counter(_ name: String, _ steps: Int) throws
   {
      guard let row = try StepEffectEdits.rows(project).first(where: { $0.name == name }) else
      {
         let known = BattleEditing.listed(StepEffectEdits.names(project))
         throw DocumentError("no step effect \(JsonText.repr(name)) (step effects: \(known))")
      }

      guard (0..<max(row.every, 1)).contains(steps) else
      {
         throw DocumentError("\(name) counts 0 to \(max(row.every, 1) - 1) steps (got \(steps))")
      }

      let counters = data.child_or_new(TestSave.COUNTERS_KEY)
      counters.set(name, steps == 0 ? .none : .some(.int(steps)))

      if counters.count == 0
      {
         data.remove(TestSave.COUNTERS_KEY)
      }
   }

   func counter_problems() throws -> [String]
   {
      let every = Dictionary(try StepEffectEdits.rows(project).map { ($0.name, max($0.every, 1)) },
                             uniquingKeysWith: { $1 })

      return counted.compactMap { name, steps in
         guard let every = every[name] else
         {
            return "step counter of an unknown step effect \(JsonText.repr(name))"
         }

         return (0..<every).contains(steps) ? nil : "step counter \(name): \(steps) (0-\(every - 1))"
      }
   }
}
