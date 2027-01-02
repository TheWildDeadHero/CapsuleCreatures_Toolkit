/// Changes of the world's locations, their name banners and previews, and the default warp transition. The functions
/// that take the world's data are called inside the world document's `edit`; those that take the world make their own
/// undo step, across the maps that follow.
enum LocationEdits
{
   static let DEFAULT_TRANSITION = "fade"
   static let TRANSITION = "transition"
   static let STYLES = "banner_styles"
   static let LOCATIONS = "locations"
   static let COLORS = ["ink", "shadow", "fill", "border"]
   static let ALWAYS = "always"
   static let SHOWS = [ALWAYS, "first"]
   static let MAX_NAME = 28
   static let FRAMES = 1...65535
   static let SLIDE = 1...64

   /// What a style without a key uses.
   static let STYLE_DEFAULTS = JsonObject([("ink", "#f8f8f8"), ("shadow", "#303030"), ("fill", "#284878"),
                                           ("border", "#f8f8f8"), ("frames", 120), ("slide", 8)])

   private static let STYLE_FIELDS = ["frame", "ink", "shadow", "fill", "border", "frames", "slide"]
   static let MAX_LOCATIONS = 255
   private static let MAX_STYLES = 254
   private static let MAX_SEQUENCES = 8
   private static let COLOR_DIGITS = 6
   private static let RENAME = "Rename location"
   private static let REMOVE = "Remove location"

   /// The rules of the worlds tree that name a location.
   private static let RULE = ["location"]

   // -- reading ------------------------------------------------------------------------------------------------------

   static func transition(_ world: JsonObject) -> String { world.text(TRANSITION) ?? DEFAULT_TRANSITION }

   static func styles(_ world: JsonObject) -> JsonObject { world.child(STYLES) ?? JsonObject() }

   static func locations(_ world: JsonObject) -> JsonObject { world.child(LOCATIONS) ?? JsonObject() }

   /// The names of a section's entries, for a message.
   private static func listed(_ section: JsonObject) -> String
   {
      return section.keys.isEmpty ? "none" : section.keys.joined(separator: ", ")
   }

   static func location(_ world: JsonObject, _ key: String) throws -> JsonObject
   {
      guard let found = locations(world).child(key) else
      {
         throw DocumentError("no location \(JsonText.repr(key)) (locations: \(listed(locations(world))))")
      }

      return found
   }

   /// A location's preview entries.
   static func sequences(_ world: JsonObject, _ key: String) -> JsonArray?
   {
      return locations(world).child(key)?.child("preview")?.array("sequences")
   }

   /// The maps of a location. A map that cannot be read is in none.
   static func maps(_ world: World, of key: String) -> [String]
   {
      return world.map_names.filter { location(of: $0, world) == key }
   }

   static func location(of map: String, _ world: World) -> String? { (try? world.map(map))?.data.text("location") }

   /// The names a condition list holds: a list, or one name.
   static func conditions(_ value: Json) -> [String] { value.text.map { [$0] } ?? value.array?.texts ?? [] }

   static func describe(style: Json) -> String
   {
      guard let style = style.object else
      {
         return "?"
      }

      func shown(_ key: String) -> String { style.get(key, missing: STYLE_DEFAULTS[key]).words }

      let look = style.has("frame") ? "frame \(style["frame"].words)" : "plain box"
      return "\(look); ink \(shown("ink")), fill \(shown("fill")); \(shown("frames")) frames, slide \(shown("slide"))"
   }

   static func describe(entry: Json) -> String
   {
      let when = conditions(entry.object?["when"] ?? .null)
      let file = entry.object?.get("sequence", missing: "?").words ?? "?"
      return file + (when.isEmpty ? "" : " when \(when.joined(separator: " and "))")
   }

   static func describe(location: Json) -> String
   {
      guard let location = location.object else
      {
         return "?"
      }

      var parts = [JsonText.repr(location.get("name", missing: "?")),
                   location.has("banner") ? "banner \(location["banner"].words)" : "no banner"]

      if let preview = location.child("preview")
      {
         parts.append("preview (\(preview.get("show", missing: .string(ALWAYS)).words), " +
                      "\(preview.array("sequences")?.items.count ?? 0) sequence(s))")
      }

      return parts.joined(separator: "; ")
   }

   // -- checks -------------------------------------------------------------------------------------------------------

   private static func check_key(_ key: String, _ what: String) throws
   {
      guard !key.trimmed.isEmpty else
      {
         throw DocumentError("a \(what) needs a key")
      }
   }

   private static func checked(name: String) throws -> Json
   {
      guard !name.trimmed.isEmpty else
      {
         throw DocumentError("a location needs a name (the banner's text)")
      }

      let length = name.unicodeScalars.count

      guard length <= MAX_NAME else
      {
         throw DocumentError("\(JsonText.repr(name)) is \(length) characters; a banner fits \(MAX_NAME)")
      }

      return .string(name)
   }

   private static func checked(banner: String, _ world: JsonObject) throws -> Json
   {
      guard styles(world).has(banner) else
      {
         throw DocumentError("no banner style \(JsonText.repr(banner)) (styles: \(listed(styles(world))))")
      }

      return .string(banner)
   }

   /// The names the world knows as encounter conditions.
   private static func checked(when: [String], _ world: JsonObject) throws -> Json
   {
      let known = (world.array("encounter_conditions")?.items ?? []).compactMap { $0.text ?? $0.object?.text("name") }

      if let bad = when.first(where: { !known.contains($0) })
      {
         throw DocumentError("no encounter condition \(JsonText.repr(bad)) (the world's: " +
                             "\(known.isEmpty ? "none" : known.joined(separator: ", ")))")
      }

      return .strings(when)
   }

   private static func drop_empty(_ world: JsonObject, _ key: String)
   {
      if world.child(key)?.keys.isEmpty == true
      {
         world.remove(key)
      }
   }

   // -- the world's transition ---------------------------------------------------------------------------------------

   /// Sets the transition of warps that name none; nil: the default.
   static func set_transition(_ world: JsonObject, _ name: String?) throws
   {
      guard let name else
      {
         world.remove(TRANSITION)
         return
      }

      guard WorldTree.TRANSITIONS.contains(name) else
      {
         throw DocumentError("transition is one of \(WorldTree.TRANSITIONS.joined(separator: ", "))")
      }

      world[TRANSITION] = .string(name)
   }

   // -- banner styles ------------------------------------------------------------------------------------------------

   private static func checked(_ field: String, _ value: Json) throws -> Json
   {
      func number(_ range: ClosedRange<Int>, _ what: String) throws -> Json
      {
         guard let number = value.integer, range.contains(number) else
         {
            throw DocumentError("\(field) (\(what)) is \(range.lowerBound)-\(range.upperBound)")
         }

         return value
      }

      switch field
      {
         case "frames":
            return try number(FRAMES, "how long the banner stays")

         case "slide":
            return try number(SLIDE, "frames to slide in")

         case "frame":
            guard value.text?.isEmpty == false else
            {
               throw DocumentError("frame is a 24x24 PNG")
            }

            return value

         default:
            guard let color = value.text, color.first == "#", color.unicodeScalars.count == COLOR_DIGITS + 1,
                  color.unicodeScalars.dropFirst().allSatisfy({ $0.isASCII && $0.properties.isASCIIHexDigit }) else
            {
               throw DocumentError("\(field) is a #rrggbb color, got \(JsonText.repr(value))")
            }

            return .string(color.lowercased())
      }
   }

   /// Sets fields of a style; null takes one away, so its default applies.
   private static func set(_ style: JsonObject, _ fields: [(String, Json)]) throws
   {
      let unknown = fields.map(\.0).filter { !STYLE_FIELDS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("a banner style has no field(s) \(unknown.joined(separator: ", ")) (known: " +
                             "\(STYLE_FIELDS.joined(separator: ", ")))")
      }

      for (field, value) in fields
      {
         if value.is_null
         {
            style.remove(field)
         }
         else
         {
            style[field] = try checked(field, value)
         }
      }
   }

   static func add_style(_ world: JsonObject, _ name: String, _ fields: [(String, Json)] = []) throws
   {
      try check_key(name, "banner style")

      guard !styles(world).has(name) else
      {
         throw DocumentError("there is a banner style \(JsonText.repr(name)) already")
      }

      guard styles(world).count < MAX_STYLES else
      {
         throw DocumentError("a world has up to \(MAX_STYLES) banner styles")
      }

      let style = JsonObject()
      try set(style, fields)
      world.child_or_new(STYLES)[name] = .object(style)
   }

   static func set_style(_ world: JsonObject, _ name: String, _ fields: [(String, Json)]) throws
   {
      guard let style = styles(world).child(name) else
      {
         throw DocumentError("no banner style \(JsonText.repr(name))")
      }

      try set(style, fields)
   }

   /// Renames a style; the locations with it follow.
   static func rename_style(_ world: JsonObject, _ old: String, to new: String) throws
   {
      let all = styles(world)

      guard all.has(old) else
      {
         throw DocumentError("no banner style \(JsonText.repr(old))")
      }

      try check_key(new, "banner style")

      guard !all.has(new) else
      {
         throw DocumentError("there is a banner style \(JsonText.repr(new)) already")
      }

      all.rename(old, to: new)
      users(world, of: old).forEach { $0.location["banner"] = .string(new) }
   }

   private static func users(_ world: JsonObject, of style: String) -> [(key: String, location: JsonObject)]
   {
      return locations(world).entries.compactMap { key, value in
         value.object.flatMap { $0.text("banner") == style ? (key, $0) : nil }
      }
   }

   static func remove_style(_ world: JsonObject, _ name: String) throws
   {
      guard styles(world).has(name) else
      {
         throw DocumentError("no banner style \(JsonText.repr(name))")
      }

      let users = users(world, of: name).map(\.key)

      guard users.isEmpty else
      {
         throw DocumentError("banner style \(JsonText.repr(name)) is used by \(users.joined(separator: ", ")); give " +
                             "them another first")
      }

      styles(world).remove(name)
      drop_empty(world, STYLES)
   }

   // -- locations ----------------------------------------------------------------------------------------------------

   static func add(_ world: JsonObject, _ key: String, name: String, banner: String?) throws
   {
      try check_key(key, "location")

      guard !locations(world).has(key) else
      {
         throw DocumentError("there is a location \(JsonText.repr(key)) already")
      }

      guard locations(world).count < MAX_LOCATIONS else
      {
         throw DocumentError("a world has up to \(MAX_LOCATIONS) locations")
      }

      let location = JsonObject([("name", try checked(name: name))])

      if let banner
      {
         location["banner"] = try checked(banner: banner, world)
      }

      world.child_or_new(LOCATIONS)[key] = .object(location)
   }

   static func set_name(_ world: JsonObject, _ key: String, _ name: String) throws
   {
      try location(world, key)["name"] = checked(name: name)
   }

   /// Gives a location a banner style, or none.
   static func set_banner(_ world: JsonObject, _ key: String, _ banner: String?) throws
   {
      let location = try location(world, key)

      if let banner
      {
         location["banner"] = try checked(banner: banner, world)
      }
      else
      {
         location.remove("banner")
      }
   }

   /// Renames a location; the maps in it and the levels of the worlds tree that name it follow, in the same undo step.
   static func rename(_ world: World, _ old: String, to new: String) throws
   {
      let all = locations(world.file.data)

      guard all.has(old) else
      {
         throw DocumentError("no location \(JsonText.repr(old))")
      }

      try check_key(new, "location")

      guard !all.has(new) else
      {
         throw DocumentError("there is a location \(JsonText.repr(new)) already")
      }

      let users = maps(world, of: old)

      try EditGroup.run(RENAME)
      {
         try world.file.edit(RENAME)
         {
            all.rename(old, to: new)
            RegionEdits.rename_in_rules(world.file.data, RULE, old, to: new)
         }

         for name in users
         {
            let map = try world.map(name)
            try map.edit(RENAME) { map.data["location"] = .string(new) }
         }
      }
   }

   /// Removes a location; the maps in it are in none afterwards, in the same undo step.
   static func remove(_ world: World, _ key: String) throws
   {
      _ = try location(world.file.data, key)
      let levels = RegionEdits.users(world.file.data, RULE, key)

      guard levels.isEmpty else
      {
         throw DocumentError("location \(JsonText.repr(key)) is named by \(levels.joined(separator: ", ")): clear " +
                             "those rules first")
      }

      let users = maps(world, of: key)

      try EditGroup.run(REMOVE)
      {
         try world.file.edit(REMOVE)
         {
            locations(world.file.data).remove(key)
            drop_empty(world.file.data, LOCATIONS)
         }

         for name in users
         {
            let map = try world.map(name)
            try map.edit(REMOVE) { map.data.remove("location") }
         }
      }
   }

   /// Puts a map in a location, or in none.
   static func set_location(_ world: JsonObject, of map: JsonObject, _ key: String?) throws
   {
      guard let key else
      {
         map.remove("location")
         return
      }

      _ = try location(world, key)
      map["location"] = .string(key)
   }

   // -- previews -----------------------------------------------------------------------------------------------------

   /// Sets when a location's preview shows, or takes the preview away.
   static func set_preview(_ world: JsonObject, _ key: String, _ show: String?) throws
   {
      let location = try location(world, key)

      guard let show else
      {
         location.remove("preview")
         return
      }

      guard SHOWS.contains(show) else
      {
         throw DocumentError("a preview shows \(SHOWS.joined(separator: " or "))")
      }

      let preview = location.child("preview") ?? JsonObject([("sequences", [])])

      // The default isn't written.
      if show == ALWAYS
      {
         preview.remove("show")
      }
      else
      {
         preview["show"] = .string(show)
      }

      location["preview"] = .object(preview)
   }

   /// Adds a preview sequence; the location gets a preview when it had none.
   static func add_sequence(_ world: JsonObject, _ key: String, _ file: String, when: [String] = []) throws
   {
      let location = try location(world, key)
      let preview = location.child("preview") ?? JsonObject()
      let sequences = preview.array("sequences") ?? JsonArray()

      guard sequences.items.count < MAX_SEQUENCES else
      {
         throw DocumentError("a preview has up to \(MAX_SEQUENCES) sequences")
      }

      guard !file.isEmpty else
      {
         throw DocumentError("a preview entry needs a sequence file")
      }

      let entry = JsonObject()

      if !when.isEmpty
      {
         entry["when"] = try checked(when: when, world)
      }

      entry["sequence"] = .string(file)
      sequences.append(.object(entry))
      preview["sequences"] = .array(sequences)
      location["preview"] = .object(preview)
   }

   private static func entries(_ world: JsonObject, _ key: String, _ index: Int) throws -> JsonArray
   {
      _ = try location(world, key)

      guard let entries = sequences(world, key), entries.items.indices.contains(index) else
      {
         throw DocumentError("location \(JsonText.repr(key)) has no preview entry \(index)")
      }

      return entries
   }

   /// Changes a preview entry's file, its conditions, or both; nil keeps one.
   static func set_sequence(_ world: JsonObject, _ key: String, _ index: Int, file: String? = nil,
                            when: [String]? = nil) throws
   {
      guard let entry = try entries(world, key, index).items[index].object else
      {
         throw DocumentError("preview entry \(index) is damaged")
      }

      if let file
      {
         entry["sequence"] = .string(file)
      }

      if let when
      {
         if when.isEmpty
         {
            entry.remove("when")
         }
         else
         {
            entry["when"] = try checked(when: when, world)
         }
      }
   }

   /// Removes a preview entry; the preview goes with its last one.
   static func remove_sequence(_ world: JsonObject, _ key: String, _ index: Int) throws
   {
      let entries = try entries(world, key, index)
      entries.items.remove(at: index)

      if entries.items.isEmpty
      {
         try location(world, key).remove("preview")
      }
   }

   // -- problems -----------------------------------------------------------------------------------------------------

   /// What the build would refuse, locations without maps, and maps in none.
   /// - Parameter page: gives the game's code page; it fails when the engine isn't found.
   static func problems(_ world: World, _ page: () throws -> CodePage) -> [String]
   {
      let data = world.file.data
      let tree = try? world.tree()

      // A level of the worlds tree may give its maps a location.
      let places = world.map_names.map { name in
         (name: name, location: location(of: name, world) ?? tree?.location(of: name))
      }
      var found: [String] = []

      do
      {
         let maps = places.map { (name: $0.name, map: JsonObject($0.location.map { [("location", .string($0))] } ?? [])) }
         let conditions = (data.array("encounter_conditions")?.items ?? []).compactMap { $0.text ?? $0.object?.text("name") }
         _ = try LocationCompiler(Manifests.strip(data), folder: Files.folder(of: world.file.path), maps: maps,
                                  conditions: conditions, page: page(), field: nil, ManifestSources())
      }
      catch
      {
         found.append("error: \(words(for: error))")
      }

      let used = Set(places.compactMap(\.location))
      let all = locations(data).keys
      found += all.filter { !used.contains($0) }.map { "info: location \(JsonText.repr($0)) has no maps" }

      if !all.isEmpty
      {
         found += places.filter { $0.location == nil }.map {
            "info: map \($0.name): in no location (no banner or preview on entering it)"
         }
      }

      return found
   }
}
