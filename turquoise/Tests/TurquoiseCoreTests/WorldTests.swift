import XCTest
@testable import TurquoiseCore

/// The world's compilers. Tests/parity/compare_compilers.py holds them against the engine's own.
final class WorldTests: XCTestCase
{
   private let names: WorldNames = {
      var names = WorldNames()
      names.scripts = ["talk": 3]
      names.flags = ["seen": 7]
      names.variables = ["steps": WorldNames.Variable(id: 1, range: 0...9)]
      names.source = "scripts.json"
      return names
   }()

   /// A map with one painted chunk.
   private func map(_ more: String) throws -> JsonObject
   {
      let row = Array(repeating: "0", count: MapFormat.CHUNK).joined(separator: ",")
      let rows = Array(repeating: "[\(row)]", count: MapFormat.CHUNK).joined(separator: ",")
      let text = "{\"chunks\": [{\"at\": [0, 0], \"cells\": [\(rows)]}], \(more)}"
      return try XCTUnwrap(try JsonText.parse(text).object)
   }

   private func object(_ text: String) throws -> JsonObject
   {
      return try XCTUnwrap(try JsonText.parse(text).object)
   }

   private func message(_ work: () throws -> Void) -> String?
   {
      do
      {
         try work()
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   func test_a_warp_leads_to_the_cell_of_the_warp_it_names() throws
   {
      let maps = [("a", try map("\"events\": {\"warps\": [{\"at\": [1, 2], \"to\": \"b\", \"warp\": 0}]}")),
                  ("b", try map("\"events\": {\"warps\": [{\"at\": [5, 6], \"to\": \"a\", \"warp\": 0}]}"))]
      let events = try EventCompiler.compile(maps.map { (name: $0.0, map: $0.1) }, names)
      XCTAssertEqual(events["a"]?.warps.first?.cell, Cell(5, 6))
      XCTAssertEqual(events["a"]?.warps.first?.map, 1)
      XCTAssertEqual(events["b"]?.warps.first?.cell, Cell(1, 2))
   }

   func test_a_trigger_that_never_fires_is_refused() throws
   {
      let source = try map("\"events\": {\"triggers\": [{\"at\": [0, 0], \"script\": \"talk\", \"var\": \"steps\", " +
                           "\"value\": 10}]}")
      XCTAssertEqual(message { _ = try EventCompiler.compile([(name: "a", map: source)], names) },
                     "map 'a' trigger 0: 10 is outside steps's range 0..9; it would never fire")
   }

   func test_equal_routes_are_kept_once() throws
   {
      let walker = { (name: String, x: Int) -> String in
         "{\"name\": \"\(name)\", \"at\": [\(x), 0], \"sprite\": \"sprite:x\", \"movement\": \"custom\", " +
         "\"route\": {\"steps\": [\"up 2\", \"wait 16\"]}}"
      }
      let source = try map("\"objects\": [\(walker("one", 0)), \(walker("two", 1))]")
      let world = try WorldEvents(world: JsonObject(), maps: [(name: "a", map: source)], names: names)
      XCTAssertEqual(world.objects["a"]?.routes, [[1, 1, 1, 2, 8, 16, 0, 0]])
      XCTAssertEqual(world.objects["a"]?.objects.map(\.movement.route), [0, 0])
   }

   func test_fractions_are_reduced_and_limited()
   {
      XCTAssertEqual(Fraction("12.5%"), Fraction(1, 8))
      XCTAssertEqual(Fraction(" 6 / 8 "), Fraction(3, 4))
      XCTAssertNil(Fraction("1/0"))
      XCTAssertEqual(Fraction(0.1, limit: 100), Fraction(1, 10))
      XCTAssertEqual(Fraction(0.333333, limit: 1000), Fraction(1, 3))
      XCTAssertEqual(Fraction(-0.5, limit: 10), Fraction(-1, 2))
   }

   func test_multipliers_round_to_the_nearest() throws
   {
      XCTAssertEqual(try EncounterCompiler.multiplier(1.5, "x"), 384)
      XCTAssertEqual(try EncounterCompiler.multiplier("1/3", "x"), 85)
      XCTAssertEqual(message { _ = try EncounterCompiler.multiplier(128, "x") }, "x: multiplier 128 is above 128.00")
   }

   func test_durations_take_a_unit() throws
   {
      XCTAssertEqual(try WorldClock.seconds("30m", "x"), 1800)
      XCTAssertEqual(try WorldClock.seconds(45, "x"), 45)
      XCTAssertNotNil(message { _ = try WorldClock.seconds("m", "x") })
      XCTAssertEqual(message { _ = try WorldClock.seconds("99999999999999999d", "x") }, "x: at most 4294967295 seconds")
   }

   func test_a_world_without_levels_has_the_usual_ones() throws
   {
      let levels = try Elevation.read(JsonObject())
      XCTAssertEqual(levels.count, Elevation.COUNT)
      XCTAssertEqual(levels[1].meets, 1 << 1)
      XCTAssertTrue(levels[15].keeps)
   }

   func test_a_class_enters_only_the_ground_it_lists() throws
   {
      let world = try object("""
         {"vehicle_classes": ["foot", {"name": "bike", "passable": ["normal"]}],
          "behaviors": [{"name": "normal"}, {"name": "ice", "slide": true}]}
         """)
      let behaviors = try Behavior.read(world, VehicleClass.read(world))
      XCTAssertEqual(behaviors.map(\.classes), [3, 1])
   }

   func test_a_map_is_in_one_group_at_most() throws
   {
      let world = try object("""
         {"map_groups": [{"name": "x", "maps": ["a"]}, {"name": "y", "maps": ["a"]}]}
         """)
      XCTAssertEqual(message { try MapGroups.check(world, ["a"]) },
                     "world map_groups 'y': map 'a' is already in group 'x'")
   }

   func test_a_code_page_writes_and_reads_text() throws
   {
      let page = try CodePage(object("""
         {"schema": "capsule.codepage/1", "id": "en", "map": {"0x01": "A", "0x02": "b"},
          "ranges": [{"first": "0x20", "chars": " "}, {"first": "0x30", "chars": "0123456789"}]}
         """), "page")
      let codes = try page.encode("Ab", "text")
      XCTAssertEqual(codes, [1, 2, 0xFF])
      XCTAssertEqual(page.decode(codes), "Ab")
   }

   func test_numbers_are_read_as_python_does()
   {
      XCTAssertEqual(PythonNumber.parse(" 0x1F "), 31)
      XCTAssertEqual(PythonNumber.parse("-1_000"), -1000)
      XCTAssertNil(PythonNumber.parse("012"))
      XCTAssertNil(PythonNumber.parse("1__0"))
   }
}
