/// Changes of the points an entry changes: in the entry itself, or as `point` members of its effect code for the lists
/// that have them only there.
extension HolderEdits
{
   /// The code of a new handler, which changes nothing: x1.
   public static let NEW_CODE = "{ modify by 1; }"

   private static let LABEL = "Point handler"

   /// What errors call the text of a single handler.
   private static let TEXT_NAME = "manifest"

   private static func reference(_ list: String, _ name: String) throws -> String
   {
      return "\(try check_list(list)):\(name)"
   }

   /// A handler's code as a member of effect code.
   private static func member(_ list: String, _ name: String, _ point: String, _ code: String) throws -> JsonObject?
   {
      let kind = try check_list(list)
      let text = "\(kind) \(JsonText.format_flat(.string(name))) {\n   point \(point) \(code)\n}\n"
      return try EffectParser.parse(text, TEXT_NAME).tree.objects("owners").first?.objects(HANDLERS_KEY).first
   }

   /// What the effect language says about a handler's code; compiling checks its names and ranges.
   public static func code_problem(_ list: String, _ name: String, _ point: String, _ code: String) throws -> String?
   {
      _ = try check_list(list)

      do
      {
         _ = try member(list, name, point, code)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// Refuses a handler that can't be read, or whose point isn't among the choices; without choices compiling tells.
   private static func check(_ list: String, _ name: String, _ point: Json, _ code: Json,
                             _ choices: [String]?) throws -> (point: String, code: String)
   {
      guard let point = point.text, !point.isEmpty else
      {
         throw DocumentError("a point handler names a point")
      }

      if let choices, !choices.contains(point)
      {
         let known = choices.isEmpty ? "none" : BattleChecks.listed(choices)
         throw DocumentError("\(JsonText.repr(point)) is not a point a \(try check_list(list)) handles " +
                             "(points: \(known))")
      }

      guard let code = code.text, !code.trimmed.isEmpty else
      {
         throw DocumentError("a point handler has code ({ ... } after the point)")
      }

      if let problem = try code_problem(list, name, point, code)
      {
         throw DocumentError(problem)
      }

      return (point, code.trimmed)
   }

   private static func missing(_ name: String, _ index: Int) -> DocumentError
   {
      return DocumentError("\(name) has no point handler \(index)")
   }

   // -- in effect code -----------------------------------------------------------------------------------------------

   /// Changes the members of an entry's code; `work` gets them with the places of the `point` ones. An entry without
   /// code gets an empty block first.
   private static func edit_members(_ project: BattleProject, _ list: String, _ name: String,
                                    _ work: (_ members: JsonArray, _ points: [Int]) throws -> Void) throws
   {
      let kind = try check_list(list)

      guard project.names_of(list).contains(name) else
      {
         throw DocumentError("no \(kind) \(JsonText.repr(name)) in \(list)")
      }

      if try !LogicOwners.rows(project, kind: kind).contains(where: { $0.name == name })
      {
         try LogicOwners.add(project, kind, name, label: LABEL)
      }

      let tree = try LogicOwners.tree(project, reference(list, name))
      let members = tree.array_or_new(HANDLERS_KEY)
      try work(members, members.items.indices.filter { members.items[$0].object?.has(POINT_KEY) == true })
      try LogicOwners.set_tree(project, reference(list, name), tree, label: LABEL)
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   /// The entry's own handlers for a change; an empty list is left out afterwards.
   private static func edit_list<Value>(_ project: BattleProject, _ list: String, _ name: String,
                                        _ work: (JsonArray) throws -> Value) throws -> Value
   {
      _ = try check_list(list)
      let entry = try BattleEntries.entry(project, list, name)
      let handlers = entry.array_or_new(HANDLERS_KEY)

      defer
      {
         if handlers.items.isEmpty
         {
            entry.remove(HANDLERS_KEY)
         }
      }

      return try work(handlers)
   }

   /// Adds a handler for a point, at a place or the end, and says where.
   @discardableResult
   public static func add_handler(_ project: BattleProject, _ list: String, _ name: String, _ point: String,
                                  code: String = NEW_CODE, choices: [String]? = nil, at index: Int? = nil) throws -> Int
   {
      let made = try check(list, name, .string(point), .string(code), choices)
      var at = 0

      if CODE_LISTS.contains(list)
      {
         try edit_members(project, list, name) { members, points in
            at = index.map { min(max($0, 0), points.count) } ?? points.count
            let node = try member(list, name, made.point, made.code).map(Json.object) ?? .null
            members.items.insert(node, at: at < points.count ? points[at] : members.count)
         }

         return at
      }

      return try edit_list(project, list, name) { handlers in
         at = index.map { min(max($0, 0), handlers.count) } ?? handlers.count
         handlers.items.insert([POINT_KEY: .string(made.point), CODE_KEY: .string(made.code)], at: at)
         return at
      }
   }

   /// Changes a handler's point or its code; what isn't given stays.
   public static func set_handler(_ project: BattleProject, _ list: String, _ name: String, _ index: Int,
                                  point: String? = nil, code: String? = nil, choices: [String]? = nil) throws
   {
      let checked = point == nil ? nil : choices

      guard CODE_LISTS.contains(list) else
      {
         return try edit_list(project, list, name) { handlers in
            guard handlers.items.indices.contains(index), let handler = handlers[index].object else
            {
               throw missing(name, index)
            }

            let made = try check(list, name, point.map(Json.string) ?? handler[POINT_KEY],
                                 code.map(Json.string) ?? handler[CODE_KEY], checked)
            handler[POINT_KEY] = .string(made.point)
            handler[CODE_KEY] = .string(made.code)
         }
      }

      let current = try handlers(project, list, name)

      guard current.indices.contains(index) else
      {
         throw missing(name, index)
      }

      let made = try check(list, name, point.map(Json.string) ?? current[index].point,
                           code.map(Json.string) ?? current[index].code, checked)

      try edit_members(project, list, name) { members, points in
         members[points[index]] = try member(list, name, made.point, made.code).map(Json.object) ?? .null
      }
   }

   /// Removes a handler; effect code keeps its other members.
   public static func remove_handler(_ project: BattleProject, _ list: String, _ name: String, _ index: Int) throws
   {
      guard CODE_LISTS.contains(list) else
      {
         return try edit_list(project, list, name) { handlers in
            guard handlers.items.indices.contains(index) else
            {
               throw missing(name, index)
            }

            handlers.items.remove(at: index)
         }
      }

      guard try index >= 0 && handlers(project, list, name).count > index else
      {
         throw missing(name, index)
      }

      try edit_members(project, list, name) { members, points in members.items.remove(at: points[index]) }
   }

   /// Moves a handler up or down, and says whether it did: the handlers of one point run in order.
   @discardableResult
   public static func move_handler(_ project: BattleProject, _ list: String, _ name: String, _ index: Int,
                                   by delta: Int) throws -> Bool
   {
      let other = index + delta

      guard CODE_LISTS.contains(list) else
      {
         return try edit_list(project, list, name) { handlers in
            guard handlers.items.indices.contains(index), handlers.items.indices.contains(other) else
            {
               return false
            }

            handlers.items.swapAt(index, other)
            return true
         }
      }

      let count = try handlers(project, list, name).count

      guard (0..<count).contains(index), (0..<count).contains(other) else
      {
         return false
      }

      try edit_members(project, list, name) { members, points in members.items.swapAt(points[index], points[other]) }
      return true
   }
}
