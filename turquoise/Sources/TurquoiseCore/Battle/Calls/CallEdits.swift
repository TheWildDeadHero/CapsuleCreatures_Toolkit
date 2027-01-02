/// The contacts a creature can call (Structure > Calls): the lists of contacts, the ways to call them and the scripts
/// the events start. Changes run inside `BattleProject.edit`; the engine's words refuse one that leaves the battle data
/// broken.
public enum CallEdits
{
   private static let SECTION_KEY = CallNames.CALLS_KEY
   static let NAME_KEY = "name"
   private static let LIST_KEY = "list"
   private static let RENAME_LABEL = "Rename call"

   /// The capacity of a new list.
   public static let NEW_CAPACITY = 20

   public static let MAX_CAPACITY = BattleCalls.MAX_CAPACITY
   public static let MAX_LABEL_CHARS = CallNames.MAX_LABEL_CHARS
   public static let DEFAULT_OUT_OF = BattleCalls.DEFAULT_OUT_OF

   /// A method's directions, its own first; the one a contact calls in; the moments that may change a contact; and the
   /// events that start a script.
   public static let DIRECTIONS = CallNames.DIRECTIONS
   public static let INCOMING = CallNames.INCOMING
   public static let MOMENTS = CallNames.MOMENTS
   public static let EVENTS = CallNames.EVENTS

   /// What the expressions call the contact and the caller, and what else they read of a call.
   public static let RECORD_WORDS = BattleCalls.RECORDS
   public static let CALL_WORDS = BattleCalls.CALL_PARTS

   /// The two kinds of entries.
   public enum Kind: String, CaseIterable
   {
      case lists
      case methods

      /// What one of them is called.
      public var word: String { self == .lists ? "contact list" : "call method" }

      /// The name of a new one.
      var new_name: String { self == .lists ? "contacts" : "call" }

      /// The words of the script statements that name one.
      var statement: GameScripts.Statement
      {
         let kinds = self == .lists
            ? ["pick", "count", "add", "meet", "drop", "waiting", "take", "species", "calls", "role"]
            : ["status", "odds", "fee", "call", "ringing", "answer", "ignore"]
         return GameScripts.Statement(word: "contact", kinds: kinds)
      }
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The most lists or methods some platforms take; every platform without a wish.
   public static func most(_ kind: Kind, targets: [String]? = nil) throws -> Int
   {
      let limits = try StatEdits.chosen(targets).map(RecordEdits.limits)
      return limits.map { kind == .lists ? $0.max_call_lists : $0.max_call_methods }.min() ?? 0
   }

   private static func entries(_ project: BattleProject, _ kind: Kind) -> [JsonObject]
   {
      return project.section(SECTION_KEY)?.objects(kind.rawValue) ?? []
   }

   public static func names(_ project: BattleProject, _ kind: Kind) -> [String]
   {
      return entries(project, kind).map { $0[NAME_KEY].words }
   }

   static func entry(_ project: BattleProject, _ kind: Kind, _ name: String) throws -> JsonObject
   {
      guard let found = entries(project, kind).first(where: { $0.text(NAME_KEY) == name }) else
      {
         throw DocumentError("no \(kind.word) \(JsonText.repr(name))")
      }

      return found
   }

   /// A name no entry has yet.
   public static func new_name(_ project: BattleProject, _ kind: Kind) -> String
   {
      let taken = names(project, kind)
      let numbered = (2...).lazy.map { "\(kind.new_name)_\($0)" }
      return taken.contains(kind.new_name) ? numbered.first { !taken.contains($0) }! : kind.new_name
   }

   /// The script an event starts; empty for none.
   public static func script(_ project: BattleProject, of event: String) -> String
   {
      let given = project.section(SECTION_KEY)?.child(CallNames.SCRIPTS_KEY)?[event] ?? .null
      return given.is_truthy ? given.words : ""
   }

   /// The roles a change may write.
   public static func role_choices(_ project: BattleProject) -> [String] { EggEdits.role_choices(project) }

   /// The step effects the check of an incoming call may name.
   public static func step_choices(_ project: BattleProject) -> [String] { StepEffectEdits.names(project) }

   /// The game's scripts an event may start.
   public static func script_choices(_ project: BattleProject) -> [String] { StepEffectEdits.script_choices(project) }

   /// The game's scripts that name an entry.
   public static func script_users(_ project: BattleProject, _ kind: Kind, _ name: String) throws -> [String]
   {
      return try GameScripts.users(project, kind.statement, name, skips_comments: true)
   }

   // -- checking what is given ---------------------------------------------------------------------------------------

   private static func check_name(_ project: BattleProject, _ kind: Kind, _ name: String,
                                  current: String? = nil) throws
   {
      let most = CallNames.MAX_NAME_CHARS

      guard name.unicodeScalars.count <= most, BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a \(kind.word)'s name: 1 to \(most) lower-case letters, digits and _ (a letter first)")
      }

      guard name == current || !names(project, kind).contains(name) else
      {
         throw DocumentError("there is already a \(kind.word) \(JsonText.repr(name))")
      }
   }

   static func whole(_ value: Json, _ what: String) throws -> Int
   {
      guard let number = value.integer, number >= 1 else
      {
         throw DocumentError("\(what): a whole number 1 or more (got \(JsonText.repr(value)))")
      }

      return number
   }

   static func check_choice(_ value: String, _ choices: [String], _ what: String) throws
   {
      guard choices.contains(value) else
      {
         let known = choices.isEmpty ? "none there yet" : BattleChecks.listed(choices)
         throw DocumentError("\(what): one of \(known) (got \(JsonText.repr(value)))")
      }
   }

   // -- the entries --------------------------------------------------------------------------------------------------

   private static func add(_ project: BattleProject, _ kind: Kind, _ made: JsonObject) throws
   {
      try check_name(project, kind, made.text(NAME_KEY)!)
      let most = try most(kind)

      guard entries(project, kind).count < most else
      {
         throw DocumentError("at most \(most) \(kind.word)s")
      }

      try project.guarded {
         let data = project.data_of(SECTION_KEY)
         let is_new = !data.has(SECTION_KEY)
         let section = data.child_or_new(SECTION_KEY)

         if is_new
         {
            section[Kind.lists.rawValue] = []
         }

         section.array_or_new(kind.rawValue).items.append(.object(made))
      }
   }

   /// Adds a contact list.
   public static func add_list(_ project: BattleProject, _ name: String, capacity: Int = NEW_CAPACITY) throws
   {
      let capacity = try whole(.int(capacity), "capacity")
      try add(project, .lists, JsonObject([(NAME_KEY, .string(name)), ("capacity", .int(capacity))]))
   }

   /// Adds a way to call the contacts of a list, the first one without a wish: outgoing, always answered and free.
   public static func add_method(_ project: BattleProject, _ name: String, list: String? = nil) throws
   {
      let lists = names(project, .lists)

      guard let first = lists.first else
      {
         throw DocumentError("a call method needs a contact list: add one first")
      }

      let list = list?.isEmpty == false ? list! : first
      try check_choice(list, lists, LIST_KEY)
      try add(project, .methods, JsonObject([(NAME_KEY, .string(name)), (LIST_KEY, .string(list))]))
   }

   /// Removes an entry no method or script names. The section goes with its last list.
   public static func remove(_ project: BattleProject, _ kind: Kind, _ name: String) throws
   {
      let removed = try entry(project, kind, name)
      let callers = kind == .lists ? entries(project, .methods).filter { $0.text(LIST_KEY) == name } : []
      let users = callers.map { "call method \(JsonText.repr($0[NAME_KEY]))" } + (try script_users(project, kind, name))

      guard users.isEmpty else
      {
         throw DocumentError("\(kind.word) \(JsonText.repr(name)) is used by \(BattleChecks.listed(users))")
      }

      try project.guarded {
         let data = project.data_of(SECTION_KEY)
         let section = data.child(SECTION_KEY)
         section?.array(kind.rawValue)?.items.removeAll { $0.object === removed }

         guard section?.array(kind.rawValue)?.count == 0 else
         {
            return
         }

         if kind == .lists
         {
            data.remove(SECTION_KEY)
         }
         else
         {
            section?.remove(kind.rawValue)
         }
      }
   }

   /// Renames an entry; the methods of a list and the game's scripts follow. A save finds both by their names, so the
   /// contacts an older save has in a renamed list move to free places.
   /// - Returns: the scripts that followed.
   public static func rename(_ project: BattleProject, _ kind: Kind, _ old: String, to new: String) throws -> [String]
   {
      let renamed = try entry(project, kind, old)
      try check_name(project, kind, new, current: old)

      try project.guarded {
         renamed[NAME_KEY] = .string(new)

         for method in entries(project, .methods) where kind == .lists && method.text(LIST_KEY) == old
         {
            method[LIST_KEY] = .string(new)
         }
      }

      return try GameScripts.follow(project, kind.statement, old, to: new, label: RENAME_LABEL)
   }

   /// Moves an entry up or down; the engine's numbers follow the order.
   public static func move(_ project: BattleProject, _ kind: Kind, _ name: String, by delta: Int) throws
   {
      let moved = try entry(project, kind, name)
      let entries = entries(project, kind)
      let index = entries.firstIndex { $0 === moved }! + delta

      guard entries.indices.contains(index) else
      {
         return
      }

      try project.guarded { project.section(SECTION_KEY)?.array(kind.rawValue)?.swap(moved, entries[index]) }
   }

   /// Writes the script an event starts; without one it starts none.
   public static func set_script(_ project: BattleProject, of event: String, _ script: String?) throws
   {
      try check_choice(event, EVENTS, "event")

      guard !entries(project, .lists).isEmpty, let section = project.section(SECTION_KEY) else
      {
         throw DocumentError("the structure has no contact lists: add one first")
      }

      let script = script?.isEmpty == false ? script : nil
      try script.map { try check_choice($0, script_choices(project), "script") }

      try project.guarded {
         let scripts = section.child(CallNames.SCRIPTS_KEY)?.shallow_copy() ?? JsonObject()
         scripts.set(event, script.map(Json.string))
         let ordered = JsonObject(EVENTS.filter { scripts[$0].is_truthy }.map { ($0, scripts[$0]) })
         section.set(CallNames.SCRIPTS_KEY, ordered.count == 0 ? .none : .some(.object(ordered)))
      }
   }
}
