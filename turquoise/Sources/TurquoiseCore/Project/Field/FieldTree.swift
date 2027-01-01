/// The items of a profile's frame, or of one of its parts, as a tree: a choice has branches and a branch has items. A
/// path names a node: the item's place, then, inside a choice, the branch's place, then the item's in it, and so on.
enum FieldTree
{
   /// What a node is.
   enum Kind: String
   {
      case stage, hook, part, end, choice, branch
      case otherwise = "else"
   }

   struct Row
   {
      let path: [Int]
      let depth: Int
      let kind: Kind
      let label: String
   }

   /// Places of a path for each choice it goes through.
   private static let LEVEL = 2

   /// Whether a path names a branch, not an item.
   static func is_branch(_ path: [Int]) -> Bool { path.count % LEVEL == 0 }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func describe(_ item: Json) -> (Kind, String)
   {
      guard let text = item.text else
      {
         return item.object == nil ? (.stage, item.words) : (.choice, "first of")
      }

      if text == FieldFormat.END
      {
         return (.end, "end the frame")
      }

      if text.hasPrefix(FieldFormat.HOOK)
      {
         return (.hook, "hook \(text.dropFirst(FieldFormat.HOOK.count))")
      }

      if text.hasPrefix(FieldFormat.PART)
      {
         return (.part, "part \(text.dropFirst(FieldFormat.PART.count))")
      }

      return (.stage, text)
   }

   private static func items(of branch: JsonObject) -> JsonArray?
   {
      return branch[branch.has(FieldFormat.ELSE) ? FieldFormat.ELSE : FieldFormat.DO].array
   }

   /// Every node in order.
   /// - Parameter part: the part shown, or nil: the frame.
   static func rows(_ data: JsonObject, part: String? = nil) -> [Row]
   {
      let list = part.map { data.child(FieldFormat.PARTS)?[$0].array } ?? data[FieldFormat.FRAME].array
      return list.map { rows($0, [], 0) } ?? []
   }

   private static func rows(_ items: JsonArray, _ above: [Int], _ depth: Int) -> [Row]
   {
      return items.items.enumerated().flatMap { index, item -> [Row] in
         let path = above + [index]
         let (kind, label) = describe(item)
         var found = [Row(path: path, depth: depth, kind: kind, label: label)]

         for (place, branch) in (item.object?.objects(FieldFormat.FIRST) ?? []).enumerated()
         {
            let is_else = branch.has(FieldFormat.ELSE)
            let when = branch.has(FieldFormat.WHEN) ? branch[FieldFormat.WHEN].words : "?"
            found.append(Row(path: path + [place], depth: depth + 1, kind: is_else ? .otherwise : .branch,
                             label: is_else ? "else" : "when \(when)"))
            found += self.items(of: branch).map { rows($0, path + [place], depth + LEVEL) } ?? []
         }

         return found
      }
   }

   /// The list of the frame or a part, to change.
   private static func root(_ data: JsonObject, _ part: String?) throws -> JsonArray
   {
      guard let part else
      {
         return data.array_or_new(FieldFormat.FRAME)
      }

      guard let list = data.child(FieldFormat.PARTS)?[part].array else
      {
         throw DocumentError("the profile has no part \(JsonText.repr(part))")
      }

      return list
   }

   /// The list a node is in and the node itself.
   private static func find(_ data: JsonObject, _ path: [Int], _ part: String?) throws -> (list: JsonArray, node: Json)
   {
      var list = try root(data, part)
      var node = Json.null

      for (depth, index) in path.enumerated()
      {
         let next = depth == 0 ? list
                    : is_branch(Array(path.prefix(depth))) ? node.object.flatMap(items)
                       : node.object?[FieldFormat.FIRST].array

         guard let next, next.items.indices.contains(index) else
         {
            throw DocumentError("no node at \(JsonText.repr(.integers(path)))")
         }

         (list, node) = (next, next.items[index])
      }

      return (list, node)
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   /// Adds an item after an item, at the end of a branch, or at the end of the list.
   /// - Returns: its path.
   static func insert(_ data: JsonObject, _ item: Json, at path: [Int], part: String? = nil) throws -> [Int]
   {
      let branch = is_branch(path) ? path : path.dropLast()
      let list = try branch.isEmpty ? root(data, part) : find(data, branch, part).node.object.flatMap(items)

      guard let list else
      {
         throw DocumentError("no node at \(JsonText.repr(.integers(branch)))")
      }

      let place = is_branch(path) ? list.count : path[path.count - 1] + 1
      list.items.insert(item, at: min(place, list.count))
      return branch + [place]
   }

   /// A choice with one branch.
   static func new_choice(_ condition: String) -> Json
   {
      return .object(JsonObject([(FieldFormat.FIRST, [["when": .string(condition), "do": []]])]))
   }

   /// Adds a branch to the choice a path names or is a branch of: before an "else" one, or, without a condition, the
   /// "else" branch.
   static func add_branch(_ data: JsonObject, _ condition: String?, at path: [Int], part: String? = nil) throws -> [Int]
   {
      let choice = is_branch(path) ? Array(path.dropLast()) : path

      guard !choice.isEmpty, let branches = try find(data, choice, part).node.object?[FieldFormat.FIRST].array else
      {
         throw DocumentError("select a choice or one of its branches")
      }

      let has_else = branches.items.last?.object?.has(FieldFormat.ELSE) == true

      guard let condition else
      {
         guard !has_else else
         {
            throw DocumentError("the choice has an else branch already")
         }

         branches.append(["else": []])
         return choice + [branches.count - 1]
      }

      let place = branches.count - (has_else ? 1 : 0)
      branches.items.insert(["when": .string(condition), "do": []], at: place)
      return choice + [place]
   }

   static func set_condition(_ data: JsonObject, _ condition: String, at path: [Int], part: String? = nil) throws
   {
      guard !path.isEmpty, is_branch(path), let branch = try find(data, path, part).node.object,
            branch.has(FieldFormat.WHEN) else
      {
         throw DocumentError("select a when branch")
      }

      branch[FieldFormat.WHEN] = .string(condition)
   }

   /// Removes an item or a branch with what is in it.
   static func remove(_ data: JsonObject, at path: [Int], part: String? = nil) throws
   {
      guard let place = path.last else
      {
         throw DocumentError("select an item or a branch")
      }

      try find(data, path, part).list.items.remove(at: place)
   }

   /// Moves an item or a branch among its siblings; an "else" branch stays last.
   /// - Returns: its path afterwards.
   static func move(_ data: JsonObject, by step: Int, at path: [Int], part: String? = nil) throws -> [Int]
   {
      guard let place = path.last else
      {
         return path
      }

      let list = try find(data, path, part).list
      let other = place + step
      let is_else = { (index: Int) in list.items[index].object?.has(FieldFormat.ELSE) == true }

      guard list.items.indices.contains(other), !is_branch(path) || !(is_else(place) || is_else(other)) else
      {
         return path
      }

      list.items.swapAt(place, other)
      return path.dropLast() + [other]
   }

   // -- parts --------------------------------------------------------------------------------------------------------

   static func parts(_ data: JsonObject) -> [String]
   {
      return data.child(FieldFormat.PARTS)?.entries.filter { $1.array != nil }.map(\.0) ?? []
   }

   private static func runs(_ items: JsonArray?, _ part: String) -> Bool
   {
      return items?.items.contains { item in
         item.text == FieldFormat.PART + part ||
         item.object?.objects(FieldFormat.FIRST).contains { runs(self.items(of: $0), part) } == true
      } ?? false
   }

   static func add_part(_ data: JsonObject, _ given: String) throws
   {
      let name = given.trimmed

      guard FieldFormat.is_name(name) else
      {
         throw DocumentError("\(JsonText.repr(given)): a part is named by a lower-case identifier")
      }

      let parts = data.child_or_new(FieldFormat.PARTS)

      guard !parts.has(name) else
      {
         throw DocumentError("the profile has a part \(JsonText.repr(name)) already")
      }

      parts[name] = []
   }

   static func remove_part(_ data: JsonObject, _ name: String) throws
   {
      _ = try root(data, name)

      guard !runs(data[FieldFormat.FRAME].array, name) else
      {
         throw DocumentError("the frame runs the part \(JsonText.repr(name)): remove its \"part:\(name)\" first")
      }

      data.child(FieldFormat.PARTS)?.remove(name)

      if data.child(FieldFormat.PARTS)?.count == 0
      {
         data.remove(FieldFormat.PARTS)
      }
   }
}
