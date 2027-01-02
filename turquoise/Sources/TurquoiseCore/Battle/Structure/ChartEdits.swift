/// The type chart of the structure: its tiers, its settings and the tier of each attacking type on each defending one.
/// Changes run inside `BattleProject.edit`.
public enum ChartEdits
{
   static let CHART_KEY = "chart"
   private static let TIERS_KEY = "tiers"
   private static let MATCHUPS_KEY = "matchups"
   private static let MESSAGES_KEY = "messages"
   private static let DEFAULT_KEY = "default"
   private static let COMBINE_KEY = "combine"
   private static let EDITOR_KEY = "editor"
   private static let SHADE_KEY = "shade"

   /// The settings `set_option` changes.
   public static let OPTIONS = ["combine", "default", "types_per_species", "added_types", "above", "below"]
   private static let COUNT_OPTIONS = ["types_per_species", "added_types"]
   private static let MESSAGE_OPTIONS = ["above", "below"]

   /// The properties `set_tier` changes.
   public static let TIER_PROPERTIES = ["q8", "decisive", "message", "shade"]

   /// The kind of a tier that multiplies damage; the others are decisive.
   public static let SCALE = TypeChart.TIER_KINDS[0]

   private static let ZERO = TypeChart.TIER_KINDS[1]
   private static let Q8_ONE = RulesetLanguage.Q8_ONE
   private static let Q8_MAX = BattleChecks.U16_MAX
   private static let DEFAULT_TYPES_PER_SPECIES = 1
   private static let SHADE_DIGITS = 6

   /// A tier with what the panel shows.
   public struct TierRow
   {
      public let index: Int
      public let name: String?
      public let kind: String

      /// The factor in 256ths and as a number, and its power of two; nil for a decisive tier.
      public let q8: Json
      public let factor: Double?
      public let exponent: Int?

      public let message: String?

      /// How many cells name it.
      public let uses: Int
      public let is_default: Bool

      /// Its color in the panel, #rrggbb.
      public let shade: String?
   }

   /// The settings as the engine takes them.
   public struct Options
   {
      public let combine: String
      public let default_tier: String?
      public let is_default_given: Bool
      public let types_per_species: Json
      public let added_types: Json
      public let above: String?
      public let below: String?
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func chart(_ project: BattleProject) -> JsonObject?
   {
      return project.structure.data.child(CHART_KEY)
   }

   private static func made_chart(_ project: BattleProject) -> JsonObject
   {
      return project.structure.data.child_or_new(CHART_KEY)
   }

   private static func rows(_ data: JsonObject) -> JsonObject? { data.child(CHART_KEY)?.child(MATCHUPS_KEY) }

   private static func tiers(_ project: BattleProject) -> [JsonObject] { chart(project)?.objects(TIERS_KEY) ?? [] }

   /// The engine messages a tier or the settings may name: those the battle gives.
   public static func message_keys(_ project: BattleProject) -> [String]
   {
      return BattleMessages.declared_messages(project.section("messages") ?? JsonObject()).compactMap { $0 }
   }

   public static func tier_names(_ project: BattleProject) -> [String]
   {
      return tiers(project).compactMap { $0.text("name") }
   }

   private static func tier(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let found = tiers(project).first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no tier \(JsonText.repr(name)) (tiers: \(BattleEditing.listed(tier_names(project))))")
      }

      return found
   }

   static func kind(of tier: JsonObject) -> String { tier.text("decisive") ?? SCALE }

   /// The tier of the cells that name none: the chart's default, else the first with factor 1.
   public static func default_tier(_ project: BattleProject) -> String?
   {
      return chart(project)?.text(DEFAULT_KEY) ??
             tiers(project).first { kind(of: $0) == SCALE && $0["q8"].whole == Q8_ONE }?.text("name")
   }

   public static func options(_ project: BattleProject) -> Options
   {
      let chart = chart(project)
      let messages = chart?.child(MESSAGES_KEY)

      return Options(combine: chart?.get(COMBINE_KEY, missing: .string(TypeChart.DEFAULT_COMBINE)).words ??
                              TypeChart.DEFAULT_COMBINE,
                     default_tier: default_tier(project), is_default_given: chart?.has(DEFAULT_KEY) == true,
                     types_per_species: chart?.get(COUNT_OPTIONS[0], missing: .int(DEFAULT_TYPES_PER_SPECIES)) ??
                                        .int(DEFAULT_TYPES_PER_SPECIES),
                     added_types: chart?.get(COUNT_OPTIONS[1], missing: 0) ?? 0,
                     above: messages?.text(MESSAGE_OPTIONS[0]), below: messages?.text(MESSAGE_OPTIONS[1]))
   }

   /// Most types a species has.
   public static func types_per_species(_ project: BattleProject) -> Int
   {
      return options(project).types_per_species.integer ?? DEFAULT_TYPES_PER_SPECIES
   }

   /// The tier a cell's value means: a name, or a multiplier exactly one scaling tier has (0: the zero tier).
   static func tier_of(_ project: BattleProject, _ value: Json) -> String?
   {
      if let name = value.text
      {
         return tier_names(project).contains(name) ? name : nil
      }

      let number: Double

      switch value
      {
         case .int(let given):
            number = Double(given)

         case .double(let given):
            number = given

         default:
            return nil
      }

      let found = tiers(project).filter { tier in
         number == 0 ? kind(of: tier) == ZERO
                     : kind(of: tier) == SCALE && tier["q8"].whole.map { Double($0) == number * Double(Q8_ONE) } == true
      }

      return found.count == 1 ? found[0].text("name") : nil
   }

   /// A cell: its tier's name, or what it holds when no tier is meant.
   public static func matchup(_ project: BattleProject, _ attacker: String, _ defender: String) -> Json
   {
      guard let row = rows(project.structure.data)?.child(attacker), row.has(defender) else
      {
         return .optional(default_tier(project))
      }

      return tier_of(project, row[defender]).map(Json.string) ?? row[defender]
   }

   private static func cells(_ project: BattleProject) -> [(row: JsonObject, type: String)]
   {
      let rows = rows(project.structure.data)
      return (rows?.keys ?? []).compactMap { rows?.child($0) }.flatMap { row in row.keys.map { (row, $0) } }
   }

   /// How many written cells name a tier.
   public static func uses(_ project: BattleProject, of tier: String) -> Int
   {
      return cells(project).filter { tier_of(project, $0.row[$0.type]) == tier }.count
   }

   public static func tier_rows(_ project: BattleProject) -> [TierRow]
   {
      let default_tier = default_tier(project)

      return tiers(project).enumerated().map { index, tier in
         let kind = kind(of: tier)
         let q8 = kind == SCALE ? tier["q8"].integer : nil
         let name = tier.text("name")

         return TierRow(index: index, name: name, kind: kind, q8: kind == SCALE ? tier["q8"] : nil,
                        factor: q8.map { Double($0) / Double(Q8_ONE) }, exponent: q8.flatMap(TypeChart.exponent_of),
                        message: tier.text("message"), uses: name.map { uses(project, of: $0) } ?? 0,
                        is_default: name == default_tier, shade: tier.child(EDITOR_KEY)?.text(SHADE_KEY))
      }
   }

   public static func type_names(_ project: BattleProject) -> [String] { BattleEntries.names(project, "types") }

   /// The whole chart: a row for each attacking type with a cell for each defending one.
   public static func grid(_ project: BattleProject) -> [[Json]]
   {
      let names = type_names(project)
      return names.map { attacker in names.map { matchup(project, attacker, $0) } }
   }

   // -- the tiers ----------------------------------------------------------------------------------------------------

   private static func check_name(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = try BattleEditing.name(given, "a tier name can't be empty")

      guard name == current || !tier_names(project).contains(name) else
      {
         throw DocumentError("there is already a tier \(JsonText.repr(name))")
      }

      return name
   }

   private static func check_q8(_ value: Json) throws -> Json
   {
      guard let q8 = value.integer, (0...Q8_MAX).contains(q8) else
      {
         throw DocumentError("a tier's q8 is its Q8 factor from 0 to \(Q8_MAX) (\(Q8_ONE) = x1; got " +
                             "\(JsonText.repr(value)))")
      }

      return value
   }

   private static func check_message(_ project: BattleProject, _ value: Json) throws
   {
      guard value.is_null || value.text.map(message_keys(project).contains) == true else
      {
         throw DocumentError("no engine message \(JsonText.repr(value)) (an optional message needs its text in the " +
                             "battle's messages first)")
      }
   }

   private static let SCALING_MESSAGE = "only a decisive tier has a message (a scaling result says the above / below " +
                                        "messages)"

   /// Adds a tier and says its place: a scaling one with a factor in 256ths, or a decisive one ("zero" or "ko") with
   /// a message if wished.
   @discardableResult
   public static func add_tier(_ project: BattleProject, _ given: String, q8: Int? = nil, decisive: String? = nil,
                               message: String? = nil, at index: Int? = nil) throws -> Int
   {
      let entry = JsonObject([("name", .string(try check_name(project, given)))])
      let tiers = made_chart(project).array_or_new(TIERS_KEY)

      guard tiers.count < TypeChart.MAX_TIERS else
      {
         throw DocumentError("at most \(TypeChart.MAX_TIERS) tiers")
      }

      if let decisive
      {
         guard TypeChart.DECISIVE.contains(decisive), q8 == nil else
         {
            throw DocumentError("a decisive tier is \(TypeChart.DECISIVE.joined(separator: " or ")), without q8")
         }

         entry["decisive"] = .string(decisive)
         try check_message(project, .optional(message))
         entry.set("message", .optional(message))
      }
      else
      {
         guard message == nil else
         {
            throw DocumentError(SCALING_MESSAGE)
         }

         entry["q8"] = try check_q8(.int(q8 ?? Q8_ONE))
      }

      let place = BattleEditing.place(index, in: tiers.count)
      tiers.items.insert(.object(entry), at: place)
      return place
   }

   /// Rewrites every cell that means a tier, by its name or its multiplier.
   private static func rename_cells(_ project: BattleProject, _ old: String, to new: String)
   {
      let meant = cells(project).filter { tier_of(project, $0.row[$0.type]) == old }
      meant.forEach { $0.row[$0.type] = .string(new) }
   }

   /// Leaves out the cells that name the default tier, and rows left empty.
   private static func drop_default_cells(_ project: BattleProject)
   {
      let default_tier = Json.optional(default_tier(project))
      cells(project).filter { $0.row[$0.type] == default_tier }.forEach { $0.row.remove($0.type) }
      drop_empty_rows(project)
   }

   private static func drop_empty_rows(_ project: BattleProject)
   {
      let rows = rows(project.structure.data)
      rows?.keys.filter { rows?.child($0)?.count == 0 }.forEach { rows?.remove($0) }
   }

   /// Removes a tier and says how many cells named it.
   /// - Parameter replacement: the tier they take instead; without one a tier in use is refused.
   @discardableResult
   public static func remove_tier(_ project: BattleProject, _ name: String, replacement: String? = nil) throws -> Int
   {
      let removed = try tier(project, name)
      let uses = uses(project, of: name)
      let is_default = chart(project)?.text(DEFAULT_KEY) == name

      if let replacement
      {
         guard replacement != name else
         {
            throw DocumentError("a tier can't replace itself")
         }

         _ = try tier(project, replacement)
         rename_cells(project, name, to: replacement)

         if is_default
         {
            chart(project)?[DEFAULT_KEY] = .string(replacement)
         }
      }
      else if uses > 0 || is_default
      {
         throw DocumentError("tier \(JsonText.repr(name)) is used by \(uses) cell(s)" +
                             (is_default ? " and the default" : "") + ": give the tier they take instead")
      }

      let before = RulesetBinding.problem(project)
      chart(project)?.array(TIERS_KEY)?.items.removeAll { $0.object === removed }
      drop_default_cells(project)
      try RulesetBinding.check_kept(project, "tier \(JsonText.repr(name))", before)
      return uses
   }

   /// Renames a tier with the cells and the default that name it, and says how many cells followed.
   @discardableResult
   public static func rename_tier(_ project: BattleProject, _ old: String, to given: String) throws -> Int
   {
      let renamed = try tier(project, old)
      let new = try check_name(project, given, current: old)

      guard new != old else
      {
         return 0
      }

      let count = uses(project, of: old)
      rename_cells(project, old, to: new)

      if chart(project)?.text(DEFAULT_KEY) == old
      {
         chart(project)?[DEFAULT_KEY] = .string(new)
      }

      renamed["name"] = .string(new)
      return count
   }

   /// Moves a tier up or down the list. Says whether there was room.
   @discardableResult
   public static func move_tier(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      let moved = try tier(project, name)

      guard let tiers = chart(project)?.array(TIERS_KEY),
            let index = tiers.items.firstIndex(where: { $0.object === moved }) else
      {
         return false
      }

      return BattleEditing.move(tiers, index, by: delta)
   }

   private static func set_shade(_ tier: JsonObject, _ value: Json) throws
   {
      let digits = value.text.map { $0.dropFirst() }
      let is_shade = value.text?.hasPrefix("#") == true && digits?.count == SHADE_DIGITS &&
                     digits?.allSatisfy(\.isHexDigit) == true

      guard value.is_null || is_shade else
      {
         throw DocumentError("a shade is #rrggbb (got \(JsonText.repr(value)))")
      }

      let own = tier.child(EDITOR_KEY) ?? JsonObject()
      own.set(SHADE_KEY, value)
      tier.set(EDITOR_KEY, own.count > 0 ? .some(.object(own)) : .none)
   }

   /// Changes one property of a tier: its factor, its decisive kind, its message or its color; null takes it away.
   public static func set_tier(_ project: BattleProject, _ name: String, _ key: String, _ value: Json) throws
   {
      let changed = try tier(project, name)

      guard TIER_PROPERTIES.contains(key) else
      {
         throw DocumentError("unknown tier property \(JsonText.repr(key)) (properties: " +
                             "\(BattleChecks.listed(TIER_PROPERTIES)); the name: rename)")
      }

      guard key != SHADE_KEY else
      {
         return try set_shade(changed, value)
      }

      // A cell written as a multiplier would mean another tier once the factor changes.
      rename_cells(project, name, to: name)

      switch key
      {
         case "q8":
            guard kind(of: changed) == SCALE else
            {
               throw DocumentError("\(name) is decisive: make it a scaling tier first (decisive null)")
            }

            changed["q8"] = try check_q8(value)

         case "decisive":
            guard !value.is_null else
            {
               changed.remove("decisive")
               changed.remove("message")
               changed["q8"] = changed.get("q8", missing: .int(Q8_ONE))
               return
            }

            guard let decisive = value.text, TypeChart.DECISIVE.contains(decisive) else
            {
               throw DocumentError("decisive is \(TypeChart.DECISIVE.joined(separator: " or ")), or null for a " +
                                   "scaling tier")
            }

            changed.remove("q8")
            changed["decisive"] = value

         default:
            guard kind(of: changed) != SCALE || value.is_null else
            {
               throw DocumentError(SCALING_MESSAGE)
            }

            try check_message(project, value)
            changed.set("message", value)
      }
   }

   // -- the settings and cells ---------------------------------------------------------------------------------------

   private static func set_message(_ project: BattleProject, _ key: String, _ value: Json) throws
   {
      try check_message(project, value)
      let chart = made_chart(project)
      let messages = chart.child(MESSAGES_KEY) ?? JsonObject()
      messages.set(key, value)
      chart.set(MESSAGES_KEY, messages.count > 0 ? .some(.object(messages)) : .none)
   }

   /// Changes one setting; null puts the engine's default back.
   public static func set_option(_ project: BattleProject, _ key: String, _ value: Json) throws
   {
      let chart = made_chart(project)

      guard OPTIONS.contains(key) else
      {
         throw DocumentError("unknown chart setting \(JsonText.repr(key)) (settings: \(BattleChecks.listed(OPTIONS)))")
      }

      guard !MESSAGE_OPTIONS.contains(key) else
      {
         return try set_message(project, key, value)
      }

      if value.is_null
      {
         chart.remove(key)
      }
      else if key == COMBINE_KEY
      {
         guard value.text.map(TypeChart.COMBINE_MODES.contains) == true else
         {
            throw DocumentError("combine is one of \(BattleChecks.listed(TypeChart.COMBINE_MODES))")
         }

         chart[key] = value
      }
      else if key == DEFAULT_KEY
      {
         guard let name = value.text else
         {
            throw DocumentError("no tier \(JsonText.repr(value)) (tiers: \(BattleEditing.listed(tier_names(project))))")
         }

         _ = try tier(project, name)
         chart[key] = value
      }
      else
      {
         guard value.integer != nil else
         {
            throw DocumentError("\(key): a whole number")
         }

         chart[key] = value
      }

      if COUNT_OPTIONS.contains(key)
      {
         try check_counts(project)
      }

      if key == DEFAULT_KEY
      {
         drop_default_cells(project)
      }
   }

   private static func check_counts(_ project: BattleProject) throws
   {
      let options = options(project)
      let most = TypeChart.MAX_TYPES_PER

      guard let per = options.types_per_species.integer, (1...most).contains(per) else
      {
         throw DocumentError("types_per_species is 1 to \(most)")
      }

      guard let added = options.added_types.integer, (0...(most - per)).contains(added) else
      {
         throw DocumentError("added_types is 0 to \(most - per) (types_per_species + added_types <= \(most))")
      }

      let over = project.rows("species").filter { ($0.array("types")?.count ?? 0) > per }.map { $0["name"].words }

      guard over.isEmpty else
      {
         throw DocumentError("these species have more than \(per) types: " +
                             BattleChecks.listed(over.prefix(BattleEditing.REFERENCES_SHOWN)))
      }
   }

   /// Sets a cell to a tier, by name or by the multiplier of exactly one; the default tier leaves the cell out.
   public static func set_matchup(_ project: BattleProject, _ attacker: String, _ defender: String,
                                  _ value: Json) throws
   {
      if let unknown = [attacker, defender].first(where: { !type_names(project).contains($0) })
      {
         throw DocumentError("no type \(JsonText.repr(unknown))")
      }

      guard let tier = tier_of(project, value) else
      {
         throw DocumentError("a tier (\(BattleChecks.listed(tier_names(project)))) or the multiplier of exactly one " +
                             "tier, got \(JsonText.repr(value))")
      }

      let row = made_chart(project).child_or_new(MATCHUPS_KEY).child_or_new(attacker)
      row.set(defender, tier == default_tier(project) ? nil : .string(tier))
      drop_empty_row(project, attacker)
   }

   private static func drop_empty_row(_ project: BattleProject, _ attacker: String)
   {
      let rows = rows(project.structure.data)

      if rows?.child(attacker)?.count == 0
      {
         rows?.remove(attacker)
      }
   }

   /// The tier a cell steps to: the next or an earlier one of the list, around its end.
   public static func step_tier(_ project: BattleProject, _ attacker: String, _ defender: String,
                                by delta: Int) throws -> String
   {
      let names = tier_names(project)

      guard !names.isEmpty else
      {
         throw DocumentError("the chart has no tiers")
      }

      guard let index = matchup(project, attacker, defender).text.flatMap(names.firstIndex) else
      {
         return names[0]
      }

      let next = (index + delta) % names.count
      return names[next < 0 ? next + names.count : next]
   }

   // -- the types ----------------------------------------------------------------------------------------------------

   /// Finds a type in the cells and, with a new name, renames it. Says whether it is there.
   static func follow_type(_ data: JsonObject, _ old: String, to new: String?) -> Bool
   {
      guard let rows = rows(data) else
      {
         return false
      }

      let holders = ([rows] + rows.keys.compactMap(rows.child)).filter { $0.has(old) }

      if let new
      {
         holders.forEach { holder in
            let value = holder[old]
            holder.remove(old)
            holder[new] = value
         }
      }

      return !holders.isEmpty
   }

   /// Takes a removed type's row and column out.
   static func drop_type(_ project: BattleProject, _ name: String)
   {
      let rows = rows(project.structure.data)
      rows?.remove(name)
      rows?.keys.forEach { rows?.child($0)?.remove(name) }
      drop_empty_rows(project)
   }

   // -- older charts -------------------------------------------------------------------------------------------------

   /// Whether the chart has the form older engines read, {attacker: {defender: multiplier}}.
   public static func needs_migration(_ project: BattleProject) -> Bool
   {
      return chart(project).map { !$0.has(TIERS_KEY) } ?? false
   }

   /// Turns an older chart into tiers and matchups. Says whether it was one.
   @discardableResult
   public static func migrate(_ project: BattleProject) -> Bool
   {
      guard needs_migration(project), let old = chart(project) else
      {
         return false
      }

      let tiers: Json = [
         ["name": "none", "decisive": "zero", "message": "no_effect"], ["name": "quarter", "q8": 64],
         ["name": "half", "q8": 128], ["name": "normal", "q8": 256], ["name": "twice", "q8": 512],
         ["name": "quad", "q8": 1024], ["name": "ko", "decisive": "ko"],
      ]
      let names: [(Json, Json)] = [(0, "none"), (0.25, "quarter"), (0.5, "half"), (2, "twice"), (4, "quad")]
      let rows = JsonObject()

      for (attacker, row) in old.entries
      {
         let cells = (row.object?.entries).map(Array.init) ?? []
         let kept = cells.filter { $0.1.whole != 1 }.map { type, value in
            (type, names.first { $0.0 == value || $0.0.whole != nil && $0.0.whole == value.whole }?.1 ?? value)
         }

         if !kept.isEmpty
         {
            rows[attacker] = .object(JsonObject(kept))
         }
      }

      project.structure.data[CHART_KEY] = [
         "tiers": tiers, "combine": "exponent",
         "messages": ["above": "super_effective", "below": "not_very_effective"],
         "types_per_species": 2, "matchups": .object(rows),
      ]
      return true
   }
}
