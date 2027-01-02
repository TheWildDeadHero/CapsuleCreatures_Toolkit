import Foundation

/// The scripts, flags and variables of the world's scripts manifest, which events and objects name.
public struct WorldNames
{
   /// A variable's ID and the values it may hold.
   public struct Variable
   {
      public let id: Int
      public let range: ClosedRange<Int>

      public init(id: Int, range: ClosedRange<Int>)
      {
         self.id = id
         self.range = range
      }
   }

   /// The scripts' IDs, or nil when the world names no scripts manifest.
   public var scripts: [String: Int]?

   /// The flags' IDs.
   public var flags: [String: Int] = [:]

   /// The variables.
   public var variables: [String: Variable] = [:]

   /// The manifest's file name, for messages.
   public var source = ""

   /// Scripts that use self switches, directly or through calls.
   public var self_scripts: Set<String> = []

   /// Scripts that may wait, directly or through calls.
   public var waiting: Set<String> = []

   /// Whether any name counts, for data whose scripts may be written later.
   var takes_any = false

   public init() {}

   private static func any(_ value: Json, _ missing: String, _ where_: String) throws -> Int
   {
      guard value.text?.isEmpty == false else
      {
         throw ManifestError("\(where_): \(missing)")
      }

      return 0
   }

   /// A script's ID.
   func script(_ value: Json, _ where_: String) throws -> Int
   {
      if takes_any
      {
         return try WorldNames.any(value, "a rule names its script", where_)
      }

      return try find(value, in: scripts, "script", "events run scripts; name the scripts manifest in the world " +
                                                    "(\"scripts\")", where_)
   }

   /// A flag's ID.
   func flag(_ value: Json, _ where_: String) throws -> Int
   {
      if takes_any
      {
         return try WorldNames.any(value, "flag names a flag", where_)
      }

      return try find(value, in: scripts == nil ? nil : flags, "flag",
                      "flags come from the scripts manifest; name it in the world (\"scripts\")", where_)
   }

   /// A variable.
   func variable(_ value: Json, _ where_: String) throws -> Variable
   {
      return try find(value, in: scripts == nil ? nil : variables, "variable",
                      "variables come from the scripts manifest; name it in the world (\"scripts\")", where_)
   }

   private func find<Found>(_ value: Json, in table: [String: Found]?, _ kind: String, _ without_scripts: String,
                            _ where_: String) throws -> Found
   {
      guard let table else
      {
         throw ManifestError("\(where_): \(without_scripts)")
      }

      guard let found = value.text.flatMap({ table[$0] }) else
      {
         throw ManifestError("\(where_): unknown \(kind) \(JsonText.repr(value)) (in \(source))")
      }

      return found
   }
}

/// A direction, in the engine's order (capsule::field::Direction).
public enum Direction: String, CaseIterable
{
   case down, up, left, right

   /// The number that stands for none, or any.
   static let ANY = 4

   /// All names, for messages.
   static let LISTED = allCases.map(\.rawValue).joined(separator: ", ")

   /// Its number.
   var number: Int { Direction.allCases.firstIndex(of: self) ?? Direction.ANY }

   /// One cell in the direction.
   var step: Cell
   {
      switch self
      {
         case .down: return Cell(0, 1)
         case .up: return Cell(0, -1)
         case .left: return Cell(-1, 0)
         case .right: return Cell(1, 0)
      }
   }

   /// The direction a value names, or nil.
   init?(_ value: Json)
   {
      guard let name = value.text, let found = Direction(rawValue: name) else
      {
         return nil
      }

      self = found
   }
}

/// Where a map's events and objects may stand, from its manifest alone.
struct EventGround
{
   /// Chunk positions in the compiled directory's order.
   let chunks: [Cell]

   private let rows: [Cell: JsonArray]
   private let lenient: Json

   init(_ map: JsonObject)
   {
      var positions: [Cell] = []
      var rows: [Cell: JsonArray] = [:]

      for chunk in map.objects("chunks")
      {
         guard let at = chunk.array("at"), at.count == 2, at.integers.count == at.count else
         {
            continue
         }

         let position = Cell(at.integers[0], at.integers[1])
         positions.append(position)

         // The first chunk at a position counts.
         rows[position] = rows[position] ?? chunk.array("cells") ?? JsonArray()
      }

      // A blank map has one unpainted chunk.
      chunks = (positions.isEmpty ? [Cell(0, 0)] : positions.distinct()).sorted { ($0.y, $0.x) < ($1.y, $1.x) }
      self.rows = rows
      lenient = map.get("unpainted_events", missing: false)
   }

   /// Whether an event may stand on a cell, or a warp land there: a painted one, or any when the map says so.
   func allows(_ cell: Cell) throws -> Bool
   {
      guard let lenient = lenient.flag else
      {
         throw ManifestError("unpainted_events must be true or false")
      }

      guard !lenient, let cells = rows[MapCells.chunk_of(cell)] else
      {
         return lenient
      }

      let (x, y) = (cell.x & MapFormat.CHUNK_MASK, cell.y & MapFormat.CHUNK_MASK)

      guard y < cells.count, let row = cells[y].array, x < row.count else
      {
         return false
      }

      return !row[x].is_null
   }
}
