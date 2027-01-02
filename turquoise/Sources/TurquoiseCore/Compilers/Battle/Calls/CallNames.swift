/// The names of a structure's contact lists, call methods and call scripts, which the script compiler reads without the
/// rest of the battle (parts of the engine's tools/battlec/call.py).
public struct CallNames
{
   public static let CALLS_KEY = "calls"
   public static let LISTS_KEY = "lists"
   public static let METHODS_KEY = "methods"
   public static let SCRIPTS_KEY = "scripts"
   public static let MAX_NAME_CHARS = 24
   public static let MAX_LABEL_CHARS = 16

   /// Who calls: the player, or a contact.
   public static let DIRECTIONS = ["outgoing", "incoming"]
   public static let INCOMING = "incoming"

   /// The moments a call may change a contact at.
   public static let MOMENTS = ["answered", "unanswered", "arrived", "lost"]

   /// The events that start a script.
   public static let EVENTS = ["ring", "arrive", "lose"]

   private static let SECTION_KEYS: Set = [LISTS_KEY, METHODS_KEY, SCRIPTS_KEY]
   private static let LIST_KEYS: Set = ["name", "label", "capacity", "accepts"]
   private static let METHOD_KEYS: Set = ["name", "label", "list", "direction", "check", "requires", "odds", "fee",
                                          "arrives", "rest", "changes"]

   /// A call method's name, its list and whether the contact calls.
   public struct Method
   {
      public let name: String
      public let list: Int
      public let incoming: Bool
   }

   public private(set) var lists: [String] = []
   public private(set) var methods: [Method] = []
   public private(set) var scripts = JsonObject()

   /// Every expression of the section.
   public private(set) var texts: [String] = []

   /// The section's entries, their keys, names and labels checked.
   private(set) var list_entries: [JsonObject] = []
   private(set) var method_entries: [JsonObject] = []

   /// Reads the names; without the section there are none.
   init(_ battle: JsonObject, _ structure_where: String = "") throws
   {
      let given = battle[CallNames.CALLS_KEY]

      guard !given.is_null else
      {
         return
      }

      let place = "\(structure_where): \(CallNames.CALLS_KEY)"
      let section = try BattleChecks.keys(given, CallNames.SECTION_KEYS, place)
      list_entries = try CallNames.named(section, CallNames.LISTS_KEY, CallNames.LIST_KEYS, place)
      lists = list_entries.map { $0.text("name")! }

      guard !lists.isEmpty else
      {
         throw ManifestError("\(place).\(CallNames.LISTS_KEY): a list of one or more contact lists")
      }

      method_entries = try CallNames.named(section, CallNames.METHODS_KEY, CallNames.METHOD_KEYS, place)
      methods = try method_entries.enumerated().map { [lists] in
         try CallNames.method($1, lists, "\(place).\(CallNames.METHODS_KEY)[\($0)]")
      }
      scripts = try CallNames.scripts(section, "\(place).\(CallNames.SCRIPTS_KEY)")
      texts = CallNames.expression_texts(battle)
   }

   private static func method(_ entry: JsonObject, _ lists: [String], _ where_: String) throws -> Method
   {
      guard let list = entry.text("list").flatMap(lists.firstIndex) else
      {
         throw ManifestError("\(where_).list: \(JsonText.repr(entry["list"])) is not a contact list " +
                             "(\(BattleChecks.listed(lists)))")
      }

      guard let direction = entry.get("direction", missing: .string(DIRECTIONS[0])).text,
            DIRECTIONS.contains(direction) else
      {
         throw ManifestError("\(where_).direction: one of \(BattleChecks.listed(DIRECTIONS))")
      }

      return Method(name: entry.text("name")!, list: list, incoming: direction == INCOMING)
   }

   private static func scripts(_ section: JsonObject, _ where_: String) throws -> JsonObject
   {
      let found = try BattleChecks.keys(section.get(SCRIPTS_KEY, missing: .object(JsonObject())), Set(EVENTS), where_)

      for (event, script) in found.entries where script.text?.isEmpty != false
      {
         throw ManifestError("\(where_).\(event): a script name (or leave it out)")
      }

      return found
   }

   private static func named(_ section: JsonObject, _ key: String, _ keys: Set<String>,
                             _ where_: String) throws -> [JsonObject]
   {
      guard let entries = section.get(key, missing: []).array else
      {
         throw ManifestError("\(where_).\(key): a list")
      }

      var names: Set<String> = []

      return try entries.items.enumerated().map { index, value in
         let place = "\(where_).\(key)[\(index)]"
         let entry = try BattleChecks.keys(value, keys, place)

         guard let name = entry.text("name"), name.utf8.count <= MAX_NAME_CHARS, BattleChecks.is_lower_name(name) else
         {
            throw ManifestError("\(place).name: 1 to \(MAX_NAME_CHARS) lower-case letters, digits and _ (a letter " +
                                "first)")
         }

         guard names.insert(name).inserted else
         {
            throw ManifestError("\(place).name: \(JsonText.repr(name)) is there twice")
         }

         guard label(of: entry) != nil else
         {
            throw ManifestError("\(place).label: 1 to \(MAX_LABEL_CHARS) letters")
         }

         return entry
      }
   }

   /// The label of a list or method: its own, or its name's first letters.
   static func label(of entry: JsonObject) -> String?
   {
      return entry.short_text("label", missing: .string(String(entry.text("name")!.prefix(MAX_LABEL_CHARS))),
                              MAX_LABEL_CHARS)
   }

   /// Every expression of the calls, in a fixed order; a malformed part is passed over.
   static func expression_texts(_ battle: JsonObject) -> [String]
   {
      guard let section = battle.child(CALLS_KEY) else
      {
         return []
      }

      var found = (section.array(LISTS_KEY)?.items ?? []).map { $0.object?["accepts"] ?? nil }

      for value in section.array(METHODS_KEY)?.items ?? []
      {
         guard let method = value.object else
         {
            continue
         }

         let arrives = method.child("arrives")
         found += [method["requires"], method.child("odds")?["value"] ?? nil, method.child("fee")?["value"] ?? nil,
                   arrives?["after"] ?? nil, arrives?.child("odds")?["value"] ?? nil, method["rest"]]

         for moment in MOMENTS
         {
            let changes = method.child("changes")?.array(moment)?.items ?? []
            found += changes.map { $0.object?["value"] ?? nil }
         }
      }

      return found.compactMap(\.text)
   }
}
