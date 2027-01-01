/// The moves the result of a combination gets from its inputs. Changes run inside `BattleProject.edit`.
public enum CombineMoveEdits
{
   private static let MOVES_KEY = "moves"
   private static let SOURCES_KEY = "sources"
   private static let LIMIT_KEY = "limit"
   private static let CHOOSER_KEY = "chooser"
   private static let FILL_KEY = "fill"
   private static let PUSH_KEY = "push"
   private static let KIND_KEY = "kind"

   /// Who picks the moves, and where they come from.
   public static let CHOOSERS = CombineMoves.CHOOSERS
   public static let SOURCES = CombineMoves.MOVE_SOURCES

   public static func sources(of method: JsonObject) -> [JsonObject]
   {
      return method.child(MOVES_KEY)?.objects(SOURCES_KEY) ?? []
   }

   /// Changes the section of the moves; an empty one goes.
   private static func change(_ project: BattleProject, _ method: JsonObject,
                              _ change: (JsonObject) throws -> Void) throws
   {
      try project.guarded {
         let moves = method.child_or_new(MOVES_KEY)
         try change(moves)

         if moves.count == 0
         {
            method.remove(MOVES_KEY)
         }
      }
   }

   /// Writes the most moves chosen; 0 is as many as a creature knows.
   public static func set_limit(_ project: BattleProject, _ name: String, _ limit: Int) throws
   {
      try change(project, CombineEdits.method(project, name)) {
         $0.set(LIMIT_KEY, limit == 0 ? .none : .some(.int(limit)))
      }
   }

   public static func set_chooser(_ project: BattleProject, _ name: String, _ chooser: String) throws
   {
      let method = try CombineEdits.method(project, name)
      try CombineEdits.check_choice(chooser, CHOOSERS, "chooser")
      try change(project, method) { $0.set(CHOOSER_KEY, chooser == CHOOSERS[0] ? .none : .some(.string(chooser))) }
   }

   /// Writes whether the result's own moves fill the slots left.
   public static func set_fill(_ project: BattleProject, _ name: String, _ is_on: Bool) throws
   {
      try change(project, CombineEdits.method(project, name)) { $0.set(FILL_KEY, is_on ? .none : .some(false)) }
   }

   /// Writes whether the chosen moves come after the result's own ones and push out its oldest.
   public static func set_push(_ project: BattleProject, _ name: String, _ is_on: Bool) throws
   {
      try change(project, CombineEdits.method(project, name)) { $0.set(PUSH_KEY, is_on ? .some(true) : .none) }
   }

   /// Adds or changes a source of moves.
   /// - Parameters:
   ///   - limit: the most moves it gives; 0 is no limit.
   ///   - takes_all: whether the species' whole list counts, not only what an input knows.
   ///   - role: the slot whose moves it reads; every one without it.
   public static func set_source(_ project: BattleProject, _ name: String, _ kind: String, is_on: Bool = true,
                                 limit: Int = 0, takes_all: Bool = false, role: String? = nil) throws
   {
      try CombineEdits.check_choice(kind, SOURCES, "move source")
      let method = try CombineEdits.method(project, name)
      let roles = CombineEdits.record_roles(of: method)

      if let role
      {
         guard roles.contains(role) else
         {
            throw DocumentError("from \(JsonText.repr(role)): one of \(name)'s slot roles " +
                                "(\(BattleChecks.listed(roles)))")
         }

         guard !takes_all else
         {
            throw DocumentError("a source reading one input does not take the whole list")
         }
      }

      try change(project, method) { moves in
         let sources = moves.array_or_new(SOURCES_KEY)
         let known = sources.objects.first { $0.text(KIND_KEY) == kind }

         guard known != nil || sources.count < CombineMoves.MAX_SOURCES else
         {
            throw DocumentError("at most \(CombineMoves.MAX_SOURCES) move sources")
         }

         let source = known ?? JsonObject([(KIND_KEY, .string(kind))])

         if known == nil
         {
            sources.items.append(.object(source))
         }

         source.set("on", is_on ? .none : .some(false))
         source.set(LIMIT_KEY, limit == 0 ? .none : .some(.int(limit)))
         source.set("all", takes_all ? .some(true) : .none)
         source.set("from", role.map(Json.string))
      }
   }

   public static func remove_source(_ project: BattleProject, _ name: String, _ kind: String) throws
   {
      let method = try CombineEdits.method(project, name)

      guard let removed = sources(of: method).first(where: { $0.text(KIND_KEY) == kind }) else
      {
         throw DocumentError("\(name) has no move source \(JsonText.repr(kind))")
      }

      try change(project, method) { moves in
         let sources = moves.array_or_new(SOURCES_KEY)
         sources.items.removeAll { $0.object === removed }

         if sources.count == 0
         {
            moves.remove(SOURCES_KEY)
         }
      }
   }
}
