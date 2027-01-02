import Foundation

/// What a build folder says about a game: which parts of the engine it uses.
struct BuildUsage
{
   private static let SCHEMA = "capsule.usage-report/1"
   private static let FOLDER = "usage"
   private static let SCRIPT_CATEGORY = "script.op"

   /// How grave a remark of the last check is.
   enum Level: String, CaseIterable
   {
      case error, warning, note
   }

   /// One engine module.
   struct ModuleRow
   {
      let name: String

      /// What uses it.
      let users: [String]

      /// Whether a game can leave it out, and whether the build offers to.
      let is_optional: Bool
      let is_suggested: Bool

      /// Whether only the game's own code calls it.
      let is_called: Bool
      let is_excluded: Bool

      /// Bytes in the GBA program, or nil without a listing.
      let bytes: Int?
   }

   /// An operation of the script machine, or a part of the effect machine.
   struct PartRow
   {
      /// The manifest's list it is in.
      let list: String
      let name: String
      let uses: Int
      let is_suggested: Bool
      let is_excluded: Bool

      /// Whether nearly every effect program needs it.
      let is_core: Bool

      func has(_ state: PartState) -> Bool
      {
         switch state
         {
            case .used:
               return uses > 0 && !is_excluded

            case .unused:
               return uses == 0 && !is_excluded

            case .excluded:
               return is_excluded

            case .suggested:
               return is_suggested && uses == 0 && !is_excluded
         }
      }
   }

   /// What a list of parts can be narrowed to.
   enum PartState: String, CaseIterable
   {
      case used = "Used", unused = "Not used", excluded = "Excluded", suggested = "Can be excluded"
   }

   let game: String
   let report: JsonObject

   /// What the build says the game can leave out, or nil.
   let suggestion: Exclusion?

   /// The remarks of the last check of the game's own manifest.
   let remarks: [(level: Level, text: String)]

   /// The listing of the GBA program, and the bytes of each module in it.
   let listing: String?
   private let bytes: [String: Int]
   private let engine: String

   /// The game a project builds: its name.
   static func game(_ project: Document) throws -> String
   {
      guard let name = project.data.text("name"), !name.isEmpty else
      {
         throw DocumentError("the project has no \"name\" (the build names its usage report after it)")
      }

      return name
   }

   /// Reads what a build folder says about a game.
   init(_ folder: String, _ game: String, engine: String) throws
   {
      let usage = Files.join(folder, BuildUsage.FOLDER)
      let path = Files.join(usage, "\(game).json")

      guard Files.is_file(path) else
      {
         throw DocumentError("no usage report at \(path) (build the game: its target capsule_\(game)_usage)")
      }

      let report = try JsonText.load(path)

      guard report.text("schema") == BuildUsage.SCHEMA else
      {
         throw DocumentError("\(path): schema must be \(BuildUsage.SCHEMA)")
      }

      self.game = game
      self.report = report
      self.engine = engine

      let suggested = Files.join(usage, "\(game).exclude.json")
      suggestion = Files.is_file(suggested) ? try Exclusion.load(suggested) : nil

      let checked = Files.join(usage, "\(game).exclude-check.txt")
      remarks = Files.is_file(checked) ? BuildUsage.remarks(try Files.text(checked)) : []

      let name = "capsule_\(game).nm"
      listing = BuildUsage.find(name, in: folder)
      bytes = try listing.map { LinkedBytes(engine: engine).count(try Files.text($0)) } ?? [:]
   }

   /// The first file of a name in a folder or below it.
   private static func find(_ name: String, in folder: String) -> String?
   {
      let own = Files.join(folder, name)
      return Files.is_file(own) ? own : Files.folders(in: folder).lazy.compactMap { find(name, in: $0) }.first
   }

   static func remarks(_ text: String) -> [(level: Level, text: String)]
   {
      return text.python_lines.compactMap { line in
         Level.allCases.first { line.hasPrefix("\($0.rawValue): ") }.map {
            ($0, String(line.dropFirst($0.rawValue.count + ": ".count)))
         }
      }
   }

   private func uses(_ category: String, _ name: String) -> Int
   {
      return report.child("used")?.child(category)?[name].whole ?? 0
   }

   /// The modules, by name.
   func modules(_ manifest: Exclusion?) -> [ModuleRow]
   {
      let suggested = suggestion?.names(Exclusion.MODULES) ?? []
      let excluded = manifest?.names(Exclusion.MODULES) ?? []
      let modules = report.child("modules") ?? JsonObject()

      return modules.keys.sorted().map { name in
         let entry = modules.child(name) ?? JsonObject()
         let is_optional = Exclusion.MODULE_NAMES.contains(name)
         let is_suggested = suggested.contains(name)

         return ModuleRow(name: name, users: entry.texts("by"), is_optional: is_optional, is_suggested: is_suggested,
                          is_called: is_optional && !entry["used"].is_truthy && suggestion != nil && !is_suggested,
                          is_excluded: excluded.contains(name), bytes: listing == nil ? nil : bytes[name] ?? 0)
      }
   }

   private func part(_ list: String, _ category: String, _ name: String, _ manifest: Exclusion?) -> PartRow
   {
      return PartRow(list: list, name: name, uses: uses(category, name),
                     is_suggested: suggestion?.names(list).contains(name) ?? false,
                     is_excluded: manifest?.names(list).contains(name) ?? false,
                     is_core: Exclusion.is_core(list, name))
   }

   /// The operations of the script machine, by their numbers.
   func script_ops(_ manifest: Exclusion?) throws -> [PartRow]
   {
      return try Exclusion.script_ops(engine).map {
         part(Exclusion.SCRIPT_OPS, BuildUsage.SCRIPT_CATEGORY, $0, manifest)
      }
   }

   /// The parts of the effect machine that can be left out.
   func effect_parts(_ manifest: Exclusion?) -> [PartRow]
   {
      return Exclusion.effect_parts(engine).map { part($0.list.key, $0.list.category, $0.name, manifest) }
   }
}
