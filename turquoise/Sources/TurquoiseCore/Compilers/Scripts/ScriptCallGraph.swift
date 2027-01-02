/// Who calls whom among a game's scripts. A call adds to the depth of the machine's stack; a jump does not.
struct ScriptCallGraph
{
   /// The scripts, in the order of their declaration.
   let scripts: [String]
   let calls: [String: Set<String>]
   let jumps: [String: Set<String>]

   private var next: [String: [String]] = [:]

   init(_ scripts: [String], calls: [String: Set<String>], jumps: [String: Set<String>])
   {
      self.scripts = scripts
      self.calls = calls
      self.jumps = jumps

      for name in scripts
      {
         next[name] = calls[name, default: []].union(jumps[name, default: []]).sorted()
      }
   }

   /// How deep each script calls, and the scripts that call themselves with the way back.
   func check() -> (depth: [String: Int], cycles: [[String]])
   {
      var depth: [String: Int] = [:]
      var cycles: [[String]] = []

      for group in groups()
      {
         let members = Set(group)

         if group.count > 1 || next[group[0]]?.contains(group[0]) == true, let cycle = cycle(in: members)
         {
            cycles.append(cycle)
         }

         var deepest = 1

         for name in group
         {
            for target in calls[name, default: []].subtracting(members)
            {
               deepest = max(deepest, 1 + depth[target, default: 0])
            }

            for target in jumps[name, default: []].subtracting(members)
            {
               deepest = max(deepest, depth[target, default: 0])
            }
         }

         for name in group
         {
            depth[name] = deepest
         }
      }

      return (depth, cycles)
   }

   /// The scripts that reach each other, a group after the groups it reaches (Tarjan's algorithm, without recursion:
   /// a long chain of scripts would exhaust the stack).
   private func groups() -> [[String]]
   {
      var found: [[String]] = []
      var index: [String: Int] = [:]
      var lowest: [String: Int] = [:]
      var path: [String] = []
      var on_path: Set<String> = []

      for root in scripts where index[root] == nil
      {
         var work = [(name: root, at: 0)]

         while let (name, at) = work.popLast()
         {
            if at == 0
            {
               lowest[name] = index.count
               index[name] = index.count
               path.append(name)
               on_path.insert(name)
            }

            let targets = next[name] ?? []

            if at < targets.count
            {
               let target = targets[at]
               work.append((name, at + 1))

               if next[target] != nil && index[target] == nil
               {
                  work.append((target, 0))
               }
               else if on_path.contains(target)
               {
                  lowest[name] = min(lowest[name] ?? 0, index[target] ?? 0)
               }

               continue
            }

            if lowest[name] == index[name], let start = path.lastIndex(of: name)
            {
               found.append(path[start...].reversed())
               on_path.subtract(path[start...])
               path.removeSubrange(start...)
            }

            if let parent = work.last?.name
            {
               lowest[parent] = min(lowest[parent] ?? 0, lowest[name] ?? 0)
            }
         }
      }

      return found
   }

   /// A call inside a group and the shortest way back to where it started, or nil when the group only jumps.
   private func cycle(in members: Set<String>) -> [String]?
   {
      for name in members.sorted()
      {
         guard let first = calls[name, default: []].intersection(members).min() else
         {
            continue
         }

         var before: [String: String?] = [first: nil]
         var queue = [first]

         while !queue.isEmpty && before[name] == nil
         {
            let current = queue.removeFirst()

            for target in next[current] ?? [] where members.contains(target) && before[target] == nil
            {
               before[target] = current
               queue.append(target)
            }
         }

         var way: [String] = []
         var current = before[name] ?? nil

         while let step = current
         {
            way.insert(step, at: 0)
            current = before[step] ?? nil
         }

         return [name] + way + [name]
      }

      return nil
   }
}
