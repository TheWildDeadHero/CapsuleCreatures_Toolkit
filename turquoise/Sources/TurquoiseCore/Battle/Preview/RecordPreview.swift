/// What a record's derived roles become for typed-in values (Structure > Record: Preview).
public enum RecordPreview
{
   private static let SPECIES_ROLE = "species_key"

   /// How a derived role is read.
   public enum State: String
   {
      case stored
      case unstored
      case not_held = "not held"
   }

   /// A derived role's value.
   public struct Row
   {
      /// Its place among the entries that fill a new record.
      public let index: Int
      public let role: String
      public let expr: String
      public let state: String

      /// What the engine reads for a record with the values.
      public let value: Json

      /// What the engine writes when the role follows the others again; null for a role that is not stored.
      public let rederived: Json
   }

   static func compiled(_ project: BattleProject) throws -> CompiledBattle
   {
      do
      {
         return try project.compiled()
      }
      catch
      {
         throw DocumentError("the battle data does not compile: \(words(for: error))")
      }
   }

   /// The stored roles the derived expressions read, in record order: what a preview needs typed in.
   public static func input_roles(_ project: BattleProject) -> [String]
   {
      guard let compiled = try? project.compiled() else
      {
         return []
      }

      let used = Set(compiled.generation.flatMap { $0.formula?.used ?? [] })
      return BattleProgression.derived_inputs(compiled.layout).filter { used.contains($0.name) }.map(\.role).distinct()
         .filter { $0 != SPECIES_ROLE }
   }

   /// The highest value of a role.
   public static func role_max(_ project: BattleProject, _ role: String) throws -> Int
   {
      return try compiled(project).layout.role_max_value(role)
   }

   /// A record with typed-in values, of a species.
   static func record(_ compiled: CompiledBattle, _ species: String?, _ values: [(String, Json)]) throws -> JsonObject
   {
      let record = JsonObject(values)

      if let species
      {
         guard let key = compiled.species.first(where: { $0.name == species })?.key else
         {
            throw DocumentError("no species \(JsonText.repr(species))")
         }

         record[SPECIES_ROLE] = .int(key)
      }

      return record
   }

   private static func state(_ layout: RecordLayout, _ role: String) -> State
   {
      if layout.role_info(role) != nil
      {
         return .stored
      }

      return layout.unstored_info(role) != nil ? .unstored : .not_held
   }

   /// Every derived role's value for a record.
   public static func derived_rows(_ project: BattleProject, _ species: String?,
                                   _ values: [(String, Json)]) throws -> [Row]
   {
      let compiled = try compiled(project)
      let creature = CreaturePreview(compiled, try record(compiled, species, values))
      let (read, written): (OrderedMap<String, Json>, JsonObject)

      do
      {
         (read, written) = (try creature.derived_values(), try creature.rederived())
      }
      catch
      {
         throw DocumentError(words(for: error))
      }

      return compiled.generation.enumerated().compactMap { index, entry in
         entry.formula.map { formula in
            let state = state(compiled.layout, entry.role)
            return Row(index: index, role: entry.role, expr: formula.expr, state: state.rawValue,
                       value: read[entry.role] ?? .null, rederived: state == .stored ? written[entry.role] : .null)
         }
      }
   }

   /// A record's value as shown.
   public static func text(of value: Json) -> String
   {
      if let values = value.object
      {
         return values.entries.map { "\($0) \($1.words)" }.joined(separator: " ")
      }

      return value.array.map { $0.items.map(\.words).joined(separator: " ") } ?? (value.is_null ? "" : value.words)
   }
}
