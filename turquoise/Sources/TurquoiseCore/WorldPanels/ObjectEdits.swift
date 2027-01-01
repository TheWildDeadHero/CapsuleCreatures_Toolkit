/// Changes of a map's objects: its people, spotters and pickups, with their event pages and move routes. Scripts name
/// an object by its place in the map's list. Call the changes inside the map's `edit`.
enum ObjectEdits
{
   static let SPEEDS = 1...RouteCompiler.MAX_SPEED
   static let FREQUENCIES = 1...RouteCompiler.MAX_FREQUENCY
   static let RANGES = 0...ObjectCompiler.MAX_RANGE

   /// The movements an object may have: a schedule needs the world clock, which the engine doesn't have yet.
   static let MOVEMENTS = ObjectCompiler.MOVEMENTS.filter { $0 != ObjectCompiler.SCHEDULE }

   /// The movements that keep to a range; 0 on an axis leaves it open.
   static let RANGED: Set = ["wander", "pace_vertical", "pace_horizontal", "roam", "patrol", "circuit", "mirror"]

   /// What an object may do while it walks, with what it does when it says nothing.
   static let OPTIONS = RouteCompiler.OPTIONS.map { ($0.0, RouteCompiler.DEFAULT_OPTIONS & $0.1 != 0) }

   static let STACKED = "stacked_objects"
   static let VIEW = "object_view"

   /// The sides of an object view, in the order they are listed.
   static let VIEW_SIDES = ["left", "right", "up", "down"]

   static let NAME_SPACE = "sprite:"
   static let STANDING = "static"
   static let ACTION = "action"

   /// The route a custom movement starts with.
   static let NEW_STEPS = ["turn random", "wait 60"]

   private static let NEW_SPRITE = NAME_SPACE + "NPC"
   private static let NEW_NAME = "npc"
   private static let OBJECTS = "objects"
   private static let PAGES = "pages"
   private static let SPOTTER = "spotter"
   private static let ARGUMENTS = "movement_args"
   private static let MAX_PAGES = 255

   private static let FIELDS =
      ["elevation", "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options", "script",
       "trigger", "flag", "self_switches", "sight", "until", "kind", "movement_args"]
   private static let SPOTTER_FIELDS = ["sight", "until"]
   private static let PAGE_FIELDS =
      ["sprite", "facing", "movement", "range", "route", "speed", "frequency", "options", "script", "trigger",
       "hidden", "movement_args"]
   private static let WHEN_FIELDS = ["flag", "var", "value", "equal", "self"]
   private static let ROUTE_FIELDS = ["steps", "repeat", "skip"]

   /// The settings of movements that are on or off.
   private static let SWITCHED = ["watch_runner", "clockwise", "keep_facing"]

   /// What fields are when an object leaves them out.
   private static let DEFAULTS: [(String, Json)] =
      [("movement", .string(STANDING)), ("facing", .string(Direction.down.rawValue)), ("elevation", 0),
       ("speed", .int(ObjectCompiler.DEFAULT_SPEED)), ("frequency", .int(ObjectCompiler.DEFAULT_FREQUENCY)),
       ("trigger", .string(ACTION)), ("self_switches", false)]

   /// An object with its place in the map's list.
   typealias Row = (index: Int, object: JsonObject)

   // -- reading ------------------------------------------------------------------------------------------------------

   /// A map's objects; a damaged entry is left out, but it keeps its number.
   static func rows(_ map: JsonObject) -> [Row]
   {
      return (map.array(OBJECTS)?.items ?? []).enumerated().compactMap { index, item in item.object.map { (index, $0) } }
   }

   static func rows(_ map: JsonObject, at cell: Cell) -> [Row]
   {
      return rows(map).filter { EventEdits.cell(of: $0.object) == cell }
   }

   static func pages(_ object: JsonObject) -> [Json] { object.array(PAGES)?.items ?? [] }

   /// A field's value, or what it is when it is left out.
   static func value(_ object: JsonObject, _ key: String) -> Json
   {
      if SPOTTER_FIELDS.contains(key)
      {
         return object.child(SPOTTER)?[key] ?? .null
      }

      return object.get(key, missing: DEFAULTS.first { $0.0 == key }?.1 ?? .null)
   }

   static func is_spotter(_ object: JsonObject) -> Bool { object.child(SPOTTER) != nil }

   static func facing(_ object: JsonObject) -> Direction { Direction(object["facing"]) ?? .down }

   /// The cells a spotter looks at.
   static func sight_cells(_ object: JsonObject) -> [Cell]
   {
      guard let sight = object.child(SPOTTER)?.integer("sight"), sight > 0, let cell = EventEdits.cell(of: object) else
      {
         return []
      }

      let step = facing(object).step
      return (1...sight).map { Cell(cell.x + step.x * $0, cell.y + step.y * $0) }
   }

   private static func object(_ map: JsonObject, _ index: Int) throws -> JsonObject
   {
      guard let object = rows(map).first(where: { $0.index == index })?.object else
      {
         throw DocumentError("no object \(index)")
      }

      return object
   }

   /// An object, or one of its pages.
   private static func target(_ map: JsonObject, _ index: Int, _ page: Int?) throws -> JsonObject
   {
      let object = try object(map, index)

      guard let page else
      {
         return object
      }

      let pages = pages(object)

      guard pages.indices.contains(page), let found = pages[page].object else
      {
         throw DocumentError("object \(index) has no page \(page)")
      }

      return found
   }

   // -- checks -------------------------------------------------------------------------------------------------------

   private static func check(_ value: Json, _ range: ClosedRange<Int>, _ what: String) throws
   {
      guard let number = value.integer, range.contains(number) else
      {
         throw DocumentError("\(what) is \(range.lowerBound)-\(range.upperBound)")
      }
   }

   private static func check(_ value: Json, _ names: [String], _ what: String, _ remark: String = "") throws
   {
      guard let name = value.text, names.contains(name) else
      {
         throw DocumentError("\(what) is one of \(names.joined(separator: ", "))\(remark)")
      }
   }

   private static func check_keys(_ fields: JsonObject, _ known: [String], _ message: String,
                                  listed: String = "known: ") throws
   {
      let unknown = fields.keys.filter { !known.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("\(message) \(unknown.joined(separator: ", "))" +
                             " (\(listed)\(known.joined(separator: ", ")))")
      }
   }

   private static func is_directions(_ value: Json, _ counts: [Int]) -> Bool
   {
      let items = value.array?.items
      return items.map { counts.contains($0.count) && $0.allSatisfy { Direction($0) != nil } } ?? false
   }

   /// Checks one field of an object or page.
   /// - Returns: its value as it is stored.
   private static func checked(_ key: String, _ value: Json) throws -> Json
   {
      switch key
      {
         case "elevation":
            try check(value, 0...EventCompiler.MAX_ELEVATION, "elevation (0: any level)")

         case "sprite":
            guard let name = value.text, name.hasPrefix(NAME_SPACE), name != NAME_SPACE else
            {
               throw DocumentError("sprite is a sprite asset reference, 'sprite:NAME'")
            }

         case "facing":
            try check(value, Direction.allCases.map(\.rawValue), "facing")

         case "movement":
            try check(value, MOVEMENTS, "movement", value.text == ObjectCompiler.SCHEDULE
                                                       ? " (schedule needs the world clock, C-05)" : "")

         case ARGUMENTS:
            try check_arguments(value)

         case "range":
            guard let sides = value.array, sides.count == 2, sides.integers.count == sides.count,
                  sides.integers.allSatisfy(RANGES.contains) else
            {
               throw DocumentError("range is [x, y], each 0-\(ObjectCompiler.MAX_RANGE)")
            }

         case "route":
            return try checked_route(value)

         case "speed":
            try check(value, SPEEDS, "speed")

         case "frequency":
            try check(value, FREQUENCIES, "frequency")

         case "options":
            try check_options(value)

         case "trigger":
            try check(value, ObjectCompiler.TRIGGERS, "trigger")

         case "self_switches", "hidden":
            guard value.flag != nil else
            {
               throw DocumentError("\(key) is true or false")
            }

         case "sight":
            try check(value, 0...ObjectCompiler.MAX_SIGHT, "sight (0: not a spotter)")

         case "script", "flag", "until":
            guard value.text?.isEmpty == false else
            {
               throw DocumentError("\(key) is a name from the scripts manifest")
            }

         case "kind":
            guard value.text?.isEmpty == false else
            {
               throw DocumentError("kind is one of the world's object kinds (core.map_field)")
            }

         default:
            break
      }

      return value
   }

   private static func check_options(_ value: Json) throws
   {
      let names = OPTIONS.map(\.0)

      guard let options = value.object else
      {
         throw DocumentError("options is an object of \(names.joined(separator: ", ")): true / false")
      }

      for (name, value) in options.entries
      {
         try check_option(name)

         guard value.flag != nil else
         {
            throw DocumentError("option \(name) is true or false")
         }
      }
   }

   private static func check_option(_ name: String) throws
   {
      let names = OPTIONS.map(\.0)

      guard names.contains(name) else
      {
         throw DocumentError("no option \(JsonText.repr(name)) (options: \(names.joined(separator: ", ")))")
      }
   }

   /// Checks the settings of a movement; which ones it takes is seen to by `tidy_arguments`.
   private static func check_arguments(_ value: Json) throws
   {
      guard let given = value.object else
      {
         throw DocumentError("movement_args is an object of a movement's settings")
      }

      let known = Set(ObjectCompiler.MOVEMENT_ARGUMENTS.values.joined()).sorted()

      for (key, value) in given.entries
      {
         guard known.contains(key) else
         {
            throw DocumentError("no movement setting \(JsonText.repr(key)) (settings: \(known.joined(separator: ", ")))")
         }

         switch key
         {
            case _ where SWITCHED.contains(key):
               guard value.flag != nil else
               {
                  throw DocumentError("\(key) is true or false")
               }

            case "choices":
               guard is_directions(value, [ObjectCompiler.TWO_CHOICES, ObjectCompiler.LEGS]) else
               {
                  throw DocumentError("choices lists 2 or 4 directions (\(Direction.LISTED))")
               }

            case "legs":
               guard is_directions(value, [ObjectCompiler.LEGS]) else
               {
                  throw DocumentError("legs lists four directions")
               }

            case "facing":
               try check(value, Direction.allCases.map(\.rawValue), key)

            case "delays":
               try check(value, ObjectCompiler.DELAYS, key)

            case "pace":
               try check(value, ObjectCompiler.PACES, key)

            default:
               guard value.text?.isEmpty == false else
               {
                  throw DocumentError("keep_to names a vehicle class of the world")
               }
         }
      }
   }

   // -- move routes --------------------------------------------------------------------------------------------------

   /// The steps of a text, one per line; empty lines and those that start with # are left out.
   static func steps(_ text: String) -> [String]
   {
      return text.split(whereSeparator: \.isNewline).map(single_spaced).filter { !$0.isEmpty && !$0.hasPrefix("#") }
   }

   private static func single_spaced(_ line: some StringProtocol) -> String
   {
      return line.split(whereSeparator: \.isWhitespace).joined(separator: " ")
   }

   /// Why steps are no route, or nil.
   /// - Parameter flags: the flags they may name, or nil when those aren't known.
   static func route_error(_ steps: [String], repeats: Bool, skips: Bool, flags: Set<String>? = nil) -> String?
   {
      guard !steps.isEmpty else
      {
         return "a route needs at least one step"
      }

      let lookup = RouteCompiler.Lookup(
         flag: { name in
            guard flags?.contains(name) != false else
            {
               throw RouteCompiler.RouteError("unknown flag \(JsonText.repr(name))")
            }

            return 0
         },
         sprite: { _ in 0 })

      return Compiled {
         try RouteCompiler.compile(try steps.map { try RouteCompiler.words(.string($0)) }, repeats: repeats,
                                   skips: skips, lookup)
      }.error
   }

   private static func checked_route(_ value: Json) throws -> Json
   {
      guard let given = value.object else
      {
         throw DocumentError("a route is {\"steps\": [...], \"repeat\": true / false, \"skip\": true / false}")
      }

      try check_keys(given, ROUTE_FIELDS, "a route has no field(s)")
      var found: [String] = given.text("steps").map(steps) ?? []

      for step in given.array("steps")?.items ?? []
      {
         guard let line = step.text else
         {
            throw DocumentError("a route step is text, got \(JsonText.repr(step))")
         }

         found += [single_spaced(line)].filter { !$0.isEmpty && !$0.hasPrefix("#") }
      }

      guard let repeats = given.get("repeat", missing: true).flag, let skips = given.get("skip", missing: false).flag else
      {
         throw DocumentError("a route's repeat and skip are true or false")
      }

      if let problem = route_error(found, repeats: repeats, skips: skips)
      {
         throw DocumentError("route: \(problem)")
      }

      let route = JsonObject([("steps", .strings(found))])
      route["repeat"] = repeats ? .null : false
      route["skip"] = skips ? true : .null
      return .object(JsonObject(route.entries.filter { !$1.is_null }))
   }

   private static var new_route: Json { .object(JsonObject([("steps", .strings(NEW_STEPS))])) }

   /// Sets the move route of an object or one of its pages, which makes its movement custom; nil takes it away.
   static func set_route(_ map: JsonObject, _ index: Int, page: Int? = nil, _ steps: [String]?, repeats: Bool? = nil,
                         skips: Bool? = nil) throws
   {
      let changed = try target(map, index, page)

      guard let steps else
      {
         changed.remove("route")

         if changed.text("movement") == ObjectCompiler.CUSTOM
         {
            changed.remove("movement")
         }

         if page == nil
         {
            tidy(changed)
         }

         return
      }

      let old = changed.child("route") ?? JsonObject()
      let route = JsonObject([("steps", .strings(steps)),
                              ("repeat", repeats.map(Json.bool) ?? old.get("repeat", missing: true)),
                              ("skip", skips.map(Json.bool) ?? old.get("skip", missing: false))])
      changed["route"] = try checked("route", .object(route))
      changed["movement"] = .string(ObjectCompiler.CUSTOM)

      if page == nil
      {
         tidy(changed)
      }
      else
      {
         tidy_page(changed)
      }
   }

   /// Sets one movement option of an object or one of its pages; nil takes it away.
   static func set_option(_ map: JsonObject, _ index: Int, page: Int? = nil, _ option: String, _ is_on: Bool?) throws
   {
      try check_option(option)
      let changed = try target(map, index, page)
      let options = changed.child_or_new("options")

      if let is_on
      {
         options[option] = .bool(is_on)
      }
      else
      {
         options.remove(option)
      }

      if page == nil
      {
         tidy(changed)
      }
   }

   // -- keeping records tidy -----------------------------------------------------------------------------------------

   /// Keeps the settings a movement takes. Without a movement, a page's settings belong to the object's.
   private static func tidy_arguments(_ of: JsonObject, _ movement: String?)
   {
      guard let given = of.child(ARGUMENTS) else
      {
         return
      }

      if let movement
      {
         let allowed = ObjectCompiler.MOVEMENT_ARGUMENTS[movement] ?? []
         given.keys.filter { !allowed.contains($0) }.forEach(given.remove)
      }

      if given.count == 0
      {
         of.remove(ARGUMENTS)
      }
   }

   /// Drops what means nothing beside the other fields, and what is the default.
   private static func tidy(_ object: JsonObject)
   {
      let movement = object.get("movement", missing: .string(STANDING)).words

      if !RANGED.contains(movement)
      {
         object.remove("range")
      }

      if movement != ObjectCompiler.CUSTOM
      {
         object.remove("route")
      }

      tidy_arguments(object, movement)
      DEFAULTS.filter { object[$0.0] == $0.1 }.forEach { object.remove($0.0) }

      if let options = object.child("options")
      {
         OPTIONS.filter { options[$0.0].flag == $0.1 }.forEach { options.remove($0.0) }

         if options.count == 0
         {
            object.remove("options")
         }
      }

      if let spotter = object.child(SPOTTER), !spotter["sight"].is_truthy
      {
         object.remove(SPOTTER)
      }
   }

   /// A hidden page holds nothing else, and a page keeps no range or route its own movement doesn't use.
   private static func tidy_page(_ page: JsonObject)
   {
      if page["hidden"].is_truthy
      {
         page.keys.filter { !["when", "hidden"].contains($0) }.forEach(page.remove)
         return
      }

      page.remove("hidden")

      if page.has("movement"), !RANGED.contains(page["movement"].words)
      {
         page.remove("range")
      }

      if page.has("movement"), page.text("movement") != ObjectCompiler.CUSTOM
      {
         page.remove("route")
      }

      tidy_arguments(page, page.text("movement"))

      if page.text("movement") == ObjectCompiler.CUSTOM, !page.has("route")
      {
         page["route"] = new_route
      }
   }

   /// A route given alone makes the movement custom; one taken away alone ends a custom movement.
   private static func follow_route(_ changed: JsonObject, _ fields: JsonObject)
   {
      guard fields.has("route"), !fields.has("movement") else
      {
         return
      }

      if !fields["route"].is_null
      {
         changed["movement"] = .string(ObjectCompiler.CUSTOM)
      }
      else if changed.text("movement") == ObjectCompiler.CUSTOM
      {
         changed.remove("movement")
      }
   }

   // -- objects ------------------------------------------------------------------------------------------------------

   private static func check_name(_ map: JsonObject, _ name: String, except: Int? = nil) throws
   {
      guard StepHook.is_identifier(name), name.unicodeScalars.allSatisfy(\.isASCII) else
      {
         throw DocumentError("\(JsonText.repr(name)) is not an identifier (letters, digits and _, not starting with a " +
                             "digit)")
      }

      guard !rows(map).contains(where: { $0.index != except && $0.object.text("name") == name }) else
      {
         throw DocumentError("another object is named \(JsonText.repr(name))")
      }
   }

   private static func free_name(_ map: JsonObject) -> String
   {
      let taken = Set(rows(map).compactMap { $0.object.text("name") })
      var number = 1

      while taken.contains("\(NEW_NAME)_\(number)")
      {
         number += 1
      }

      return "\(NEW_NAME)_\(number)"
   }

   /// Adds an object.
   /// - Parameter name: its name, or nil for a new one.
   /// - Returns: its place in the list.
   @discardableResult
   static func add(_ map: JsonObject, at cell: Cell, name: String? = nil, _ fields: JsonObject = JsonObject()) throws -> Int
   {
      guard !map.has(OBJECTS) || map.array(OBJECTS) != nil else
      {
         throw DocumentError("\"objects\" must be a list; fix the map file by hand")
      }

      let has_view = !map[VIEW].is_null
      let most = has_view ? ObjectCompiler.MAX_VIEW_OBJECTS : ObjectCompiler.MAX_OBJECTS

      guard map.array(OBJECTS)?.count ?? 0 < most else
      {
         throw DocumentError("this map has at most \(most) objects (sprite slots 1-15; the walker has slot 0)" +
                             (has_view ? "" : "; an object view allows more"))
      }

      let name = name ?? free_name(map)
      try check_name(map, name)
      let list = map.array_or_new(OBJECTS)
      list.append(.object(JsonObject([("name", .string(name)), ("at", .integers([cell.x, cell.y])),
                                      ("sprite", .string(NEW_SPRITE))])))

      if fields.count > 0
      {
         try set(map, list.count - 1, fields)
      }

      return list.count - 1
   }

   /// Changes fields of an object; null takes one away. A sight and the flag that ends it are its spotter's, and an
   /// object without a sight is none.
   static func set(_ map: JsonObject, _ index: Int, _ fields: JsonObject) throws
   {
      let object = try object(map, index)
      try check_keys(fields, FIELDS, "an object has no field(s)")

      for (key, value) in fields.entries
      {
         guard key != "sprite" || !value.is_null else
         {
            throw DocumentError("an object needs a sprite")
         }

         let value = value.is_null ? value : try checked(key, value)

         if SPOTTER_FIELDS.contains(key)
         {
            let spotter = object.child(SPOTTER) ?? JsonObject()
            put(spotter, key, value)
            put(object, SPOTTER, spotter["sight"].is_truthy ? .object(spotter) : .null)
         }
         else
         {
            put(object, key, value)
         }
      }

      follow_route(object, fields)

      if object.text("movement") == ObjectCompiler.CUSTOM, !object.has("route")
      {
         object["route"] = new_route
      }

      tidy(object)
   }

   private static func put(_ into: JsonObject, _ key: String, _ value: Json)
   {
      if value.is_null
      {
         into.remove(key)
      }
      else
      {
         into[key] = value
      }
   }

   static func rename(_ map: JsonObject, _ index: Int, to name: String) throws
   {
      let object = try object(map, index)
      try check_name(map, name, except: index)
      object["name"] = .string(name)
   }

   static func move(_ map: JsonObject, _ index: Int, to cell: Cell) throws
   {
      try object(map, index)["at"] = .integers([cell.x, cell.y])
   }

   /// Removes an object.
   /// - Returns: the names of the ones after it, whose numbers went down by one.
   @discardableResult
   static func remove(_ map: JsonObject, _ index: Int) throws -> [String]
   {
      _ = try object(map, index)
      let shifted = rows(map).filter { $0.index > index }.map { $0.object["name"].words }
      map.array(OBJECTS)?.items.remove(at: index)

      if map.array(OBJECTS)?.count == 0
      {
         map.remove(OBJECTS)
      }

      return shifted
   }

   // -- pages --------------------------------------------------------------------------------------------------------

   /// Changes the conditions of a page; null takes one away.
   private static func set_conditions(_ page: JsonObject, _ given: JsonObject) throws
   {
      let unknown = given.keys.filter { !WHEN_FIELDS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("page conditions have no \(unknown.joined(separator: ", ")) (known: " +
                             "\(WHEN_FIELDS.joined(separator: ", ")))")
      }

      let when = page.child("when")?.shallow_copy() ?? JsonObject()

      for (key, value) in given.entries
      {
         let is_empty = key == "equal" && value == false || key == "self" && (value == [] || value == "")

         if value.is_null || is_empty
         {
            when.remove(key)
            continue
         }

         switch key
         {
            case "flag", "var":
               guard value.text?.isEmpty == false else
               {
                  throw DocumentError("a page's \(key) is a name from the scripts manifest")
               }

               when[key] = value

            case "value":
               try check(value, EventCompiler.VALUES, "a page's value")
               when[key] = value

            case "equal":
               guard value == true else
               {
                  throw DocumentError("a page's equal is true or false")
               }

               when[key] = value

            default:
               when[key] = try checked_switches(value)
         }
      }

      if !when.has("var")
      {
         when.remove("value")
         when.remove("equal")
      }
      else if !when.has("value")
      {
         when["value"] = 1
      }

      guard ["flag", "var", "self"].contains(where: when.has) else
      {
         throw DocumentError("a page needs a condition: a flag, a variable or self switches")
      }

      page["when"] = .object(when)
   }

   /// Self switches as they are stored: one alone, or a list in their own order.
   private static func checked_switches(_ value: Json) throws -> Json
   {
      let given = value.text.map { [Json.string($0)] } ?? value.array?.items
      let names = given?.compactMap(\.text).filter(ObjectCompiler.SELF_SWITCHES.contains) ?? []

      guard let given, names.count == given.count else
      {
         throw DocumentError("a page's self switches are A, B, C or D (or a list of them)")
      }

      let sorted = ObjectCompiler.SELF_SWITCHES.filter(names.contains)
      return sorted.count == 1 ? .string(sorted[0]) : .strings(sorted)
   }

   private static func set_page_fields(_ page: JsonObject, _ fields: JsonObject) throws
   {
      try check_keys(fields, PAGE_FIELDS, "a page has no field(s)")

      for (key, value) in fields.entries
      {
         if value.is_null || key == "hidden" && value == false
         {
            page.remove(key)
            continue
         }

         page[key] = try checked(key, value)

         // A page that replaces something shows the object.
         if key != "hidden"
         {
            page.remove("hidden")
         }
      }

      follow_route(page, fields)
      tidy_page(page)
   }

   /// Adds a page after the object's others.
   /// - Returns: its place in the list.
   @discardableResult
   static func add_page(_ map: JsonObject, _ index: Int, when: JsonObject, _ fields: JsonObject) throws -> Int
   {
      let object = try object(map, index)

      guard pages(object).count < MAX_PAGES else
      {
         throw DocumentError("an object has at most \(MAX_PAGES) pages")
      }

      let page = JsonObject()
      try set_conditions(page, when)
      try set_page_fields(page, fields)
      let list = object.array_or_new(PAGES)
      list.append(.object(page))
      return list.count - 1
   }

   /// Changes conditions and fields of a page; null takes one away.
   static func set_page(_ map: JsonObject, _ index: Int, _ page: Int, when: JsonObject? = nil,
                        _ fields: JsonObject = JsonObject()) throws
   {
      let page = try target(map, index, page)

      if let when
      {
         try set_conditions(page, when)
      }

      try set_page_fields(page, fields)
   }

   /// Moves a page in the list; the later ones win.
   static func move_page(_ map: JsonObject, _ index: Int, _ page: Int, to place: Int) throws
   {
      let list = try page_list(map, index, page)

      guard list.items.indices.contains(place) else
      {
         throw DocumentError("a page index is 0-\(list.count - 1)")
      }

      list.items.insert(list.items.remove(at: page), at: place)
   }

   static func remove_page(_ map: JsonObject, _ index: Int, _ page: Int) throws
   {
      let list = try page_list(map, index, page)
      list.items.remove(at: page)

      if list.count == 0
      {
         try object(map, index).remove(PAGES)
      }
   }

   /// An object's list of pages, which has the page asked for.
   private static func page_list(_ map: JsonObject, _ index: Int, _ page: Int) throws -> JsonArray
   {
      guard let list = try object(map, index).array(PAGES), list.items.indices.contains(page) else
      {
         throw DocumentError("object \(index) has no page \(page)")
      }

      return list
   }

   // -- the map ------------------------------------------------------------------------------------------------------

   /// Sets how many cells left, right, up and down of the player objects appear in; nil: they are all there at once.
   static func set_view(_ map: JsonObject, _ view: [Int]?) throws
   {
      guard let view else
      {
         let count = map.array(OBJECTS)?.count ?? 0

         guard count <= ObjectCompiler.MAX_OBJECTS else
         {
            throw DocumentError("the map lists \(count) objects; without an object view at most " +
                                "\(ObjectCompiler.MAX_OBJECTS) (remove some first)")
         }

         map.remove(VIEW)
         return
      }

      let cells = 0...MapCompiler.MAX_VIEW_CELLS

      guard view.count == VIEW_SIDES.count, view.allSatisfy(cells.contains), view.contains(where: { $0 > 0 }) else
      {
         throw DocumentError("an object view is [left, right, up, down], each 0-\(cells.upperBound), one at least above 0")
      }

      map[VIEW] = .integers(view)
   }

   /// Lets the map's objects share cells, for data whose flags keep one of them there at a time.
   static func set_stacked(_ map: JsonObject, _ is_allowed: Bool)
   {
      put(map, STACKED, is_allowed ? true : .null)
   }
}
