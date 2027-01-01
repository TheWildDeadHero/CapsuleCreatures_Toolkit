import Foundation

/// The names a bestiary gives the game's code and scripts.
enum BestiaryNames
{
   private static let CODE_SPACE = "BESTIARY_"

   /// What scripts may name, from the manifest alone.
   static func read(_ path: String, _ sources: ManifestSources) throws -> ScriptBestiary
   {
      let data = try BestiaryOutline.load(path, sources)
      let outline = BestiaryOutline(file: Files.name(of: path))
      let entries = try outline.entries(data["entries"])
      let parameters = try BestiaryParameter.read(data["parameters"], outline.file)
      let functions = try outline.functions(data["functions"])
      let dexes = try outline.dexes(data["dexes"], entries)
      let areas = try outline.areas(data["areas"], world_maps: nil)

      var found = ScriptBestiary()
      found.entries = numbered(entries.map(\.key), from: 1)
      found.parameters = numbered(parameters.map(\.name))
      found.functions = numbered(functions.map(\.name), from: BestiaryFormat.FUNCTION_SUBJECT)
      found.areas = numbered(areas.map(\.name))
      found.dexes = numbered(dexes.map(\.name))
      found.saved_parameters = parameters.filter(\.is_saved).map(\.name)
      found.constants = try constants(outline.file, found, parameters, functions)
      return found
   }

   private static func numbered(_ names: [String], from first: Int = 0) -> ScriptBestiary.Names
   {
      return names.enumerated().map { ($1, first + $0) }
   }

   /// The constants of the header the build writes; two names that give one constant are refused.
   private static func constants(_ file: String, _ names: ScriptBestiary, _ parameters: [BestiaryParameter],
                                 _ functions: [CompiledBestiary.Function]) throws -> [String: Int]
   {
      var found: [String: Int] = [:]
      var givers: [String: String] = [:]

      func put(_ name: String, _ value: Int, _ what: String) throws
      {
         let name = CODE_SPACE + name

         if let other = givers.updateValue(what, forKey: name)
         {
            throw ManifestError("\(file): \(what) and \(other) both give the identifier \(name)")
         }

         found[name] = value
      }

      func put_all(_ names: ScriptBestiary.Names, _ group: String, _ what: String) throws
      {
         for (name, id) in names
         {
            try put("\(group)_\(identifier(name))", id, "\(what) \(JsonText.repr(name))")
         }
      }

      func count(_ group: String, _ value: Int) { found["NUM_\(CODE_SPACE)\(group)"] = value }

      try put_all(names.parameters, "PARAM", "parameter")
      count("PARAMS", parameters.count)

      for parameter in parameters
      {
         for (group, word, listed) in [("CHOICE", "choice", parameter.choices), ("FLAG", "flag", parameter.flags)]
         {
            for (i, name) in listed.enumerated()
            {
               try put("\(group)_\(identifier(parameter.name))_\(identifier(name))", i,
                       "\(word) \(parameter.name).\(name)")
            }
         }
      }

      try put_all(names.dexes, "DEX", "dex")
      count("DEXES", names.dexes.count)
      try put_all(names.areas, "AREA", "area")
      count("AREAS", names.areas.count)
      try put_all(names.entries, "ENTRY", "entry")
      count("ENTRIES", names.entries.count)
      try put_all(names.functions, "FUNCTION", "function")
      let habitat = functions.first { $0.kind == .habitat }

      for (i, tier) in (habitat?.tiers ?? []).enumerated()
      {
         let owner = habitat?.name ?? ""
         try put("TIER_\(identifier(owner))_\(identifier(tier.name))", i, "tier \(owner).\(tier.name)")
      }

      count("TIERS", habitat?.tiers.count ?? 0)
      let research = functions.first { $0.kind == .research }?.source
      let tasks = (research?.objects("tasks") ?? []).map { $0["name"].words }
      try put_all(numbered(tasks), "TASK", "task")
      count("TASKS", tasks.count)
      count("RESEARCH_LEVELS", research?.array("levels")?.count ?? 0)
      return found
   }

   /// A name as the end of a C++ identifier.
   private static func identifier(_ name: String) -> String
   {
      let words = name.unicodeScalars.split { !$0.isASCII || !CharacterSet.alphanumerics.contains($0) }
      let joined = words.map { String(String.UnicodeScalarView($0)) }.joined(separator: "_").uppercased()
      return joined.first.map { !$0.isNumber } == true ? joined : "N" + joined
   }
}
