import XCTest
@testable import TurquoiseCore

final class ScriptTests: XCTestCase
{
   /// A small part of an engine's script machine.
   private static func machine() throws -> ScriptMachine
   {
      return try ScriptMachine(JsonObject([
         ("ops", .array(JsonArray(ScriptMachineSample.OPERATIONS.enumerated().map { ["id": .int($0), "name": .string($1)] }))),
         ("enums", .array(JsonArray(ScriptMachineSample.KINDS.map { name, words in
            ["name": .string(name), "values": .array(JsonArray(words.map { ["word": .string($0)] }))]
         }))),
         ("constants", [["items": .array(JsonArray(ScriptMachineSample.CONSTANTS.map { ["name": .string($0), "value": .string($1)] }))]])]))
   }

   private func compile(_ source: String, _ settings: [(String, Json)] = []) throws -> ScriptCompiler
   {
      let ranges: Json = [["first": "0x20", "chars": " "], ["first": "0x30", "chars": "0123456789"]]
      let page = try CodePage(JsonObject([("schema", "capsule.codepage/1"), ("id", "en"), ("ranges", ranges)]), "page")
      let manifest = JsonObject([("schema", .string(ScriptSettings.SCHEMA)), ("sources", ["a.cscript"])] + settings)
      return ScriptCompiler(manifest, ScriptLanguage(try ScriptTests.machine()),
                            ScriptCompiler.Inputs(page: page) { _ in source })
   }

   private func messages(_ source: String, _ settings: [(String, Json)] = []) throws -> [String]
   {
      return try compile(source, settings).diagnostics.map(\.message)
   }

   func test_statements_become_the_engines_byte_code() throws
   {
      let made = try compile("var n : u16 permanent;\nscript s { var(n) = 300; end; }")
      XCTAssertEqual(made.diagnostics, [])
      // SetVar, variable 0, a 16-bit constant, End
      XCTAssertEqual(made.bank?.code, [5, 0, 0, 1, 44, 1, 0])
      XCTAssertEqual(made.save_bytes, 2)
   }

   func test_errors_name_their_place() throws
   {
      XCTAssertEqual(try messages("script s {\n   call other;\n}"),
                     ["a.cscript:2:4: error: unknown script 'other'"])
   }

   func test_a_goto_may_leave_for_another_script_but_a_call_may_not_come_back() throws
   {
      XCTAssertEqual(try messages("script a { goto b; }\nscript b { goto a; }"), [])
      XCTAssertEqual(try messages("script a { goto b; }\nscript b { call a; }").count, 1)
   }

   func test_calls_may_not_go_deeper_than_the_stack() throws
   {
      let source = "script a { call b; }\nscript b { call c; }\nscript c { end; }"
      XCTAssertEqual(try messages(source, [("stack_depth", 3)]), [])
      XCTAssertEqual(try messages(source, [("stack_depth", 2)]),
                     ["a.cscript:1:1: error: script a calls 3 deep; the VM stack holds 2 (stack_depth)"])
   }

   func test_equal_scripts_share_their_code() throws
   {
      let bank = try XCTUnwrap(compile("script a { delay 9; }\nscript b { delay 9; }").bank)
      XCTAssertEqual(bank.scripts[0].offset, bank.scripts[1].offset)
      XCTAssertEqual(bank.scripts.map(\.waits), [true, true])
   }

   func test_a_trigger_whose_script_waits_must_not_run_at_once() throws
   {
      let source = "script a { call b; }\nscript b { delay 9; }\nmap_scripts town { on_load -> a; }"
      XCTAssertEqual(try messages(source).count, 1)
      XCTAssertTrue(try messages(source)[0].contains("on_load script a waits"))
   }

   func test_unused_names_are_warned_about_unless_turned_off() throws
   {
      let source = "flag seen : daily;"
      XCTAssertEqual(try messages(source), ["a.cscript:1:1: warning: flag seen is never used"])
      XCTAssertEqual(try messages(source, [("warn_unused", false)]), [])
   }
}

/// A small part of an engine's script machine.
enum ScriptMachineSample
{
   static let OPERATIONS = ["End", "Return", "Goto", "Call", "Jump", "SetVar", "IfFlagClear", "Delay", "SetFlag",
                     "TriggerTrue", "IfCompare"]
   static let CONSTANTS = ["kNoVar": "0xFFFF", "kMaxStack": "32", "kOpConst8": "0", "kOpConst16": "1", "kOpConst32": "2",
                    "kOpVar": "3", "kMaxTriggers": "8", "kMaxTriggerDeps": "8", "kMaxCounters": "4",
                    "kMaxStats": "8", "kMaxGameNameKinds": "4"]
   static let KINDS = ["Lifetime": ["permanent", "daily", "area", "map", "session"],
                "Compare": ["==", "!=", "<", "<=", ">", ">="], "TriggerKind": ["on_load", "on_frame"]]
}
