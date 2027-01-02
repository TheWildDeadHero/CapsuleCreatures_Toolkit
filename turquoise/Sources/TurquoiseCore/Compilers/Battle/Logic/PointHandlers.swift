/// The handlers of the ruleset's points: which owner changes which value of a hit (the engine's
/// tools/battlec/pipelines.py, PointHandlers).
public struct PointHandlers
{
   /// Hook number of the first point's handlers.
   public static let POINT_BASE = 16

   /// The kind of source each list of owners is for a point.
   static let OWNER_SOURCES = ["passives": "passive", "items": "item", "statuses": "status", "weathers": "weather",
                               "moves": "move", "volatiles": "volatile", "side_conditions": "side"]

   /// The effect language's word for the owners of each list.
   public static let OWNER_KINDS = ["passives": "passive", "items": "item", "statuses": "status",
                                    "weathers": "weather", "moves": "move", "volatiles": "volatile",
                                    "side_conditions": "side_condition"]

   /// The lists whose manifest entries take point handlers; the others have them in their effect files only.
   public static let MANIFEST_HANDLER_LISTS = ["passives", "items", "statuses", "weathers"]

   /// Every list whose entries may have point handlers.
   static let OWNER_LISTS = MANIFEST_HANDLER_LISTS + ["moves", "volatiles", "side_conditions"]

   private static let HANDLER_KEYS: Set = ["point", "code"]
   private static let HANDLERS_KEY = "handlers"

   /// Most handlers of a battle.
   static let MAX_HANDLERS = 0xFFFF

   /// A handler's code.
   public struct Entry
   {
      public let label: String
      public let point: String
      public let node: JsonObject
      public let code: PurePointCode

      /// The list and the name of the owner.
      public let list: String
      public let owner: String
   }

   /// A handler in the table the engine walks.
   public struct Handler: Equatable
   {
      public let hook: Int

      /// The place of its code among the entries.
      public let first: Int
   }

   /// The handlers of one owner in the table.
   public struct Span: Equatable
   {
      public var first = 0
      public var count = 0

      /// The points it has handlers for, one bit each.
      public var points = 0

      var range: Range<Int> { first..<first + count }
   }

   private let points: OrderedMap<String, Ruleset.Point>
   private let catalog: EffectCatalog

   public private(set) var entries: [Entry] = []
   public private(set) var table: [Handler] = []

   init(_ points: OrderedMap<String, Ruleset.Point>, _ catalog: EffectCatalog)
   {
      self.points = points
      self.catalog = catalog
   }

   /// Adds the code of a handler, given as the effect compiler's tree.
   private mutating func add(_ node: JsonObject, _ list: String, _ owner: String, _ where_: String) throws
   {
      let name = node.text("point") ?? ""

      guard let point = points[name] else
      {
         let known = points.is_empty ? "none" : BattleChecks.listed(points.keys)
         throw ManifestError("\(where_): unknown point \(JsonText.repr(name)) (the ruleset's points: \(known))")
      }

      let kind = PointHandlers.OWNER_SOURCES[list]!

      guard point.sources.contains(where: { $0 == kind || $0.hasSuffix(".\(kind)") }) else
      {
         let known = point.sources.isEmpty ? "none" : BattleChecks.listed(point.sources)
         throw ManifestError("\(where_): point \(name) has no \(kind) source (its sources: \(known)), so this " +
                             "handler would never run")
      }

      let code = try PointHandlers.rephrased(where_) { try EffectCompiler.point_code(node, catalog) }
      entries.append(Entry(label: "\(PointHandlers.OWNER_KINDS[list]!) \(owner): point \(name)", point: name,
                           node: node,
                           code: code, list: list, owner: owner))
      table.append(Handler(hook: PointHandlers.POINT_BASE + point.id, first: entries.count - 1))
   }

   /// Runs effect code work, with its errors as the manifest's.
   private static func rephrased<Value>(_ where_: String, _ work: () throws -> Value) throws -> Value
   {
      do
      {
         return try work()
      }
      catch let error as ScriptError
      {
         throw ManifestError("\(where_): \(error.message)")
      }
   }

   /// Adds a handler the manifest gives as a point's name and its code.
   private mutating func add(_ value: Json, _ list: String, _ owner: String, _ where_: String) throws
   {
      guard let given = value.object, given.has("point") else
      {
         throw ManifestError("\(where_): a manifest handler is a point handler {\"point\": name, \"code\": text} " +
                             "(other logic belongs in the owner's .ceffect source)")
      }

      try BattleChecks.keys(value, PointHandlers.HANDLER_KEYS, where_)

      guard let point = given.text("point") else
      {
         throw ManifestError("\(where_): a point handler names its point")
      }

      guard let code = given.text("code") else
      {
         throw ManifestError("\(where_).code must be effect-language text (\"[when EXPR] { modify by 1.5; }\")")
      }

      let kind = PointHandlers.OWNER_KINDS[list]!
      let text = "\(kind) \(ConditionTemplates.quoted(owner)) {\n   point \(point) \(code)\n}\n"

      let node = try PointHandlers.rephrased(where_) {
         try EffectParser.parse(text, where_).tree.objects("owners").first?.objects("handlers").first
      }

      guard let node, node.has("point") else
      {
         throw ManifestError("\(where_): not a point handler: \(JsonText.repr(code))")
      }

      try add(node, list, owner, where_)
   }

   /// Adds an owner's handlers: the manifest's, then those of its effect code.
   /// - Parameters:
   ///   - manifest: the owner's entry, or nil when its list takes no handlers.
   ///   - own: the points of its effect code.
   mutating func add(_ list: String, _ owner: String, manifest: JsonObject?, own: [JsonObject],
                     _ where_: String) throws -> Span
   {
      let first = table.count

      if let manifest
      {
         guard let given = manifest.get(PointHandlers.HANDLERS_KEY, missing: []).array else
         {
            throw ManifestError("\(where_).handlers must be a list")
         }

         for (index, handler) in given.items.enumerated()
         {
            try add(handler, list, owner, "\(where_).handlers[\(index)]")
         }
      }

      for node in own
      {
         try add(node, list, owner, "\(where_): .ceffect point \(node.text("point") ?? "")")
      }

      let mask = table[first...].reduce(0) { $0 | 1 << ($1.hook - PointHandlers.POINT_BASE) }
      return Span(first: first, count: table.count - first, points: mask)
   }
}
