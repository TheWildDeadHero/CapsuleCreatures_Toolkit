/// Turns a bestiary manifest's values into numbers: species and areas by name, texts into codes.
struct BestiaryValues
{
   typealias Value = CompiledBestiary.Value

   /// The manifest's file name.
   let file: String

   /// The battle data's species, or nil without battle data.
   let species: Species?
   let area_names: [String]
   private let areas: [String: Int]
   private let page: CodePage

   init(_ file: String, species: Species?, areas: [CompiledBestiary.Area], page: CodePage)
   {
      self.file = file
      self.species = species
      area_names = areas.map(\.name)
      self.areas = Dictionary(uniqueKeysWithValues: areas.enumerated().map { ($1.name, $0) })
      self.page = page
   }

   // -- names --------------------------------------------------------------------------------------------------------

   func species_number(_ name: Json, _ where_: String) throws -> Int
   {
      guard let species else
      {
         throw ManifestError("\(where_): names a species, but the project names no battle manifest (\"battle\")")
      }

      return try species.number(of: name, where_)
   }

   func area(_ name: Json, _ where_: String) throws -> Int
   {
      guard let found = try BestiaryFormat.look_up(name, areas, file) else
      {
         let known = area_names.isEmpty ? "the manifest declares none" : area_names.joined(separator: ", ")
         throw ManifestError("\(where_): unknown area \(JsonText.repr(name)) (\(known))")
      }

      return found
   }

   // -- values -------------------------------------------------------------------------------------------------------

   private func scalar(_ parameter: BestiaryParameter, _ value: Json, _ where_: String) throws -> Int
   {
      switch parameter.kind
      {
         case .number:
            return try BestiaryFormat.integer(value, parameter.lowest, parameter.highest, where_)

         case .choice:
            guard let found = value.text.flatMap(parameter.choices.firstIndex) else
            {
               throw ManifestError("\(where_): unknown choice \(JsonText.repr(value)) " +
                                   "(\(parameter.choices.joined(separator: ", ")))")
            }

            return found

         case .flags:
            return try mask(parameter, value, where_)

         case .species:
            return try species_number(value, where_)

         case .area, .text:
            return try area(value, where_)
      }
   }

   private func mask(_ parameter: BestiaryParameter, _ value: Json, _ where_: String) throws -> Int
   {
      guard let listed = value.array, Set(listed.items.map(\.words)).count == listed.count else
      {
         throw ManifestError("\(where_): a list of flag names, each once")
      }

      return try listed.items.reduce(0) { mask, flag in
         guard let bit = flag.text.flatMap(parameter.flags.firstIndex) else
         {
            throw ManifestError("\(where_): unknown flag \(JsonText.repr(flag)) " +
                                "(\(parameter.flags.joined(separator: ", ")))")
         }

         return mask | 1 << bit
      }
   }

   private func text(_ parameter: BestiaryParameter, _ value: Json, _ where_: String) throws -> Value
   {
      guard value.text != nil else
      {
         throw ManifestError("\(where_): expected a text")
      }

      let codes = try page.encode(value, where_, nil)

      guard codes.count - 1 <= parameter.most else
      {
         throw ManifestError("\(where_): \(codes.count - 1) characters; at most \(parameter.most)")
      }

      return .codes(codes)
   }

   /// A value an entry gives for a parameter.
   func value(_ parameter: BestiaryParameter, _ value: Json, _ where_: String) throws -> Value
   {
      if parameter.is_list
      {
         guard let listed = value.array, listed.count <= parameter.most else
         {
            throw ManifestError("\(where_): a list of up to \(parameter.most) values")
         }

         return .list(try listed.items.enumerated().map { try scalar(parameter, $1, "\(where_)[\($0)]") })
      }

      return parameter.kind == .text ? try text(parameter, value, where_)
                                     : .number(try scalar(parameter, value, where_))
   }

   /// The value of an entry that gives none.
   func default_value(_ parameter: BestiaryParameter) throws -> Value
   {
      let given = parameter.given_default
      let at = "\(file): parameter \(JsonText.repr(parameter.name)) default"

      guard given.is_null else
      {
         return try value(parameter, given, at)
      }

      if parameter.is_list
      {
         return .list([])
      }

      switch parameter.kind
      {
         case .text:
            return try text(parameter, "", at)

         case .species, .area:
            return .number(BestiaryFormat.NO_VALUE)

         case .number:
            return .number(max(parameter.lowest, min(0, parameter.highest)))

         case .choice, .flags:
            return .number(0)
      }
   }

   /// A change of an entry's computed habitat.
   func override(_ value: Json, _ where_: String) throws -> CompiledBestiary.Override
   {
      let given = try BestiaryFormat.check_keys(value, BestiaryFormat.OVERRIDE_KEYS, where_)

      func listed(_ key: String) throws -> [Int]
      {
         guard let names = given.get(key, missing: []).array else
         {
            throw ManifestError("\(where_) \(key): a list of area names")
         }

         return try names.items.map { try area($0, "\(where_) \(key)") }
      }

      let (added, removed) = (try listed("add"), try listed("remove"))

      guard Set(added).isDisjoint(with: removed) else
      {
         throw ManifestError("\(where_): an area is both added and removed")
      }

      guard let is_hidden = given.get("hidden", missing: false).flag else
      {
         throw ManifestError("\(where_) hidden: true or false")
      }

      return CompiledBestiary.Override(add: added, remove: removed, is_hidden: is_hidden)
   }
}
