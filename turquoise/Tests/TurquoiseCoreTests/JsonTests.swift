import XCTest
@testable import TurquoiseCore

final class JsonTests: XCTestCase
{
   func test_decimals_are_written_as_python_writes_them()
   {
      let expected: [(Double, String)] =
      [
         (1.0, "1.0"), (-0.0, "-0.0"), (0.1, "0.1"), (100.0, "100.0"), (1234.5, "1234.5"), (0.0001, "0.0001"),
         (0.00001, "1e-05"), (1.5e-7, "1.5e-07"), (1e15, "1000000000000000.0"), (1e16, "1e+16"),
         (-2.5e22, "-2.5e+22"),
      ]

      for (value, text) in expected
      {
         XCTAssertEqual(JsonText.format(.double(value)), text)
      }
   }

   func test_whole_numbers_keep_their_type_and_size() throws
   {
      let list = try XCTUnwrap(JsonText.parse("[1, 1.0, 123456789012345678901234567890]").array)
      XCTAssertEqual(list[0].integer, 1)
      XCTAssertNil(list[1].integer)
      XCTAssertEqual(JsonText.format(.array(list)), "[1, 1.0, 123456789012345678901234567890]")
   }

   func test_long_lines_break_and_key_order_stays()
   {
      let long_list = JsonArray(repeating: "0123456789", count: 12)
      let text = JsonText.format(.object(JsonObject([("b", .array(long_list)), ("a", 1)])))
      XCTAssertTrue(text.hasPrefix("{\n  \"b\": [\n    \"0123456789\",\n"))
      XCTAssertTrue(text.hasSuffix("\n  ],\n  \"a\": 1\n}"))
   }

   func test_copies_share_nothing_that_changes()
   {
      let original = JsonObject([("list", [1])])
      let copy = original.copy()
      copy.array("list")?.append(2)
      XCTAssertNotEqual(original, copy)
      XCTAssertEqual(original.array("list")?.count, 1)
   }

   func test_a_key_renamed_to_a_later_one_takes_its_place()
   {
      let object = JsonObject([("a", 1), ("b", 2), ("c", 3)])
      object.rename("a", to: "c")
      XCTAssertEqual(object["c"].integer, 1)
      object["b"] = 5
      XCTAssertEqual(object["b"].integer, 5)
      XCTAssertEqual(object.count, 2)
   }
}
