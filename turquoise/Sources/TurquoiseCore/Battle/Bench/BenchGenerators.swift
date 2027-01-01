import Foundation

/// The random number generators a bench can be built with: the engine's own, and those of the reference rules when
/// they are on this computer.
public enum BenchGenerators
{
   private static let SCHEMA = "capsule.generators/1"
   private static let FILE = "compat/generators.json"
   private static let KEYS: Set = ["schema", "generators"]
   private static let ENTRY_KEYS: Set = ["name", "source", "description"]

   /// Names a checkout of the reference rules; without it they are looked for beside the engine's folders.
   private static let RULES_VARIABLE = "CAPSULE_REFERENCE"
   private static let RULES_REPOSITORY = "CapsuleCreatures_PocketProject"
   private static let RULES_FOLDER = "rules"
   private static let RULES_MARK = "templates"
   private static let COPY_ENDINGS = ["-work", ""]

   /// The folder of the reference rules, or nil when they are not on this computer.
   static func rules_folder(for project: BattleProject) -> String?
   {
      var places = [ProcessInfo.processInfo.environment[RULES_VARIABLE]].compactMap { $0 }.filter { !$0.isEmpty }

      if var folder = try? EngineFolder.find(for: project.battle.path)
      {
         // The engine is on its own beside the rules, or a folder of a repository that is.
         repeat
         {
            folder = Files.folder(of: folder)
            places += COPY_ENDINGS.map { Files.join(folder, "\(RULES_REPOSITORY)\($0)/\(RULES_FOLDER)") }
         }
         while folder != "/"
      }

      return places.first { Files.exists(Files.join($0, RULES_MARK)) }
   }

   /// Reads a manifest of generators: each one's source file by its name.
   static func load(_ path: String) throws -> OrderedMap<String, String>
   {
      let data: Json

      do
      {
         data = try JsonText.parse(String(decoding: try Files.read(path), as: UTF8.self))
      }
      catch
      {
         throw DocumentError("\(path): cannot read (\(TurquoiseCore.words(for: error)))")
      }

      guard let given = data.object, given.text("schema") == SCHEMA, KEYS.isSuperset(of: given.keys) else
      {
         throw DocumentError("\(path): a \(SCHEMA) manifest {schema, generators}")
      }

      var found: OrderedMap<String, String> = OrderedMap()

      for (index, value) in (given.array("generators")?.items ?? []).enumerated()
      {
         let place = "\(Files.name(of: path)): generators[\(index)]"

         guard let entry = value.object, ENTRY_KEYS.isSuperset(of: entry.keys), entry.has("name"),
               entry.has("source") else
         {
            throw DocumentError("\(place): {name, source, description}")
         }

         guard BenchLanguage.is_generator_name(entry["name"]), let name = entry.text("name"),
               name != BenchLanguage.DEFAULT_RNG, !found.contains(name) else
         {
            throw DocumentError("\(place).name: a new lower-case identifier (not " +
                                "\(JsonText.repr(BenchLanguage.DEFAULT_RNG))), got \(JsonText.repr(entry["name"]))")
         }

         let source = Files.join(Files.folder(of: path), entry["source"].words)

         guard Files.exists(source) else
         {
            throw DocumentError("\(place).source: \(entry["source"].words) does not exist")
         }

         found[name] = source
      }

      return found
   }

   private static func others(_ project: BattleProject, _ rules: String?) throws -> OrderedMap<String, String>
   {
      guard let manifest = rules.map({ Files.join($0, FILE) }), Files.exists(manifest) else
      {
         return OrderedMap()
      }

      return try load(manifest)
   }

   /// The names of the generators to choose from. When the reference rules' list is malformed, only the engine's, and
   /// what is wrong with it.
   public static func names(_ project: BattleProject) -> (names: [String], problem: String?)
   {
      do
      {
         return ([BenchLanguage.DEFAULT_RNG] + (try others(project, rules_folder(for: project)).keys), nil)
      }
      catch
      {
         return ([BenchLanguage.DEFAULT_RNG], words(for: error))
      }
   }

   /// The source file of a generator, or nil for the engine's own.
   static func source(_ project: BattleProject, _ name: String) throws -> String?
   {
      guard name != BenchLanguage.DEFAULT_RNG else
      {
         return nil
      }

      let found = try others(project, rules_folder(for: project))

      guard let source = found[name] else
      {
         let known = BattleChecks.listed([BenchLanguage.DEFAULT_RNG] + found.keys)
         throw DocumentError("unknown generator \(JsonText.repr(name)) (available: \(known); the reference repo " +
                             "declares its generators in \(FILE))")
      }

      return source
   }
}
