/// The language's own statements: flow, variables, messages, objects and the camera.
extension ScriptParser
{
   private static let CHANNELS = 3
   private static let DEFAULT_SCROLL_SPEED = 2
   private static let ROUTE_FLAGS: Set = ["repeat", "skip", "nowait"]

   /// Statements in braces.
   mutating func block() throws -> Json
   {
      try expect("{")
      let statements = JsonArray()

      while !accept("}")
      {
         guard next.kind != .end else
         {
            throw error("missing '}'")
         }

         statements.append(.object(try statement()))
      }

      return .array(statements)
   }

   private mutating func statement() throws -> ScriptNode
   {
      let start = next

      if start.kind == .name, ahead(1).text == ":", !language.keywords.contains(start.text)
      {
         take()
         take()
         return node("label", start, ["name": .string(start.text)])
      }

      let found = try flow_statement(start) ?? variable_statement(start) ?? message_statement(start) ??
                  object_statement(start) ?? place_statement(start) ?? effect_statement(start) ??
                  game_statement(start) ?? port_statement(start)

      guard let found else
      {
         throw error("expected a statement, found \(shown(start))")
      }

      return found
   }

   /// Ends a statement.
   mutating func ended(_ kind: String, _ start: ScriptToken,
                       _ fields: KeyValuePairs<String, Json> = [:]) throws -> ScriptNode
   {
      try expect(";")
      return node(kind, start, fields)
   }

   // -- flow ---------------------------------------------------------------------------------------------------------

   private mutating func flow_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      if is_at("when")
      {
         return try when(start) { try $0.block() }
      }

      guard is_at_name(["goto", "call", "return", "end", "if", "while", "switch", "delay", "native"]) else
      {
         return nil
      }

      take()

      switch start.text
      {
         case "goto":
            let label = try name("a label")
            return try ended("goto", start, ["label": .string(label)])

         case "call":
            return try call(start)

         case "if":
            let condition = try condition()
            let then = try block()
            var other = Json.null

            if accept("else")
            {
               other = is_at("if") ? [.object(try statement())] : try block()
            }

            return node("if", start, ["cond": .object(condition), "then": then, "other": other])

         case "while":
            let condition = try condition()
            return node("while", start, ["cond": .object(condition), "body": try block()])

         case "switch":
            return try switch_statement(start)

         case "delay":
            let frames = try operand()
            return try ended("delay", start, ["frames": .object(frames)])

         case "native":
            let name = try name("a native name")
            try expect("(")
            let arguments = is_at(")") ? [] : try list { Json.object(try $0.operand()) }
            try expect(")")
            let result = try optional_result()
            return try ended("native", start, ["name": .string(name), "args": .array(JsonArray(arguments)),
                                               "result": result])

         default:
            return try ended(start.text, start)
      }
   }

   private mutating func call(_ start: ScriptToken) throws -> ScriptNode
   {
      let selector = next

      if is_at("var") && ahead(1).text == "("
      {
         let chosen = node("varop", selector, ["name": .string(try variable_name())])
         try expect("of")
         try expect("[")
         let targets = try list { try $0.name("a script name") }
         try expect("]")
         return try ended("calltable", start, ["sel": .object(chosen), "targets": .strings(targets)])
      }

      let script = try name("a script name")

      // A loose call may call its own script again.
      let is_loose = accept("loose")
      return try ended("call", start, ["script": .string(script), "loose": .bool(is_loose)])
   }

   private mutating func switch_statement(_ start: ScriptToken) throws -> ScriptNode
   {
      let value = try operand()
      try expect("{")
      let cases = JsonArray()
      var other = Json.null

      while !accept("}")
      {
         let part = next

         if accept("case")
         {
            let values = try list { Json.object(try $0.operand()) }
            cases.append(.object(node("case", part, ["values": .array(JsonArray(values)), "body": try block()])))
         }
         else if accept("default")
         {
            guard other.is_null else
            {
               throw error("a switch has one default")
            }

            other = try block()
         }
         else
         {
            throw error("expected 'case' or 'default'")
         }
      }

      return node("switch", start, ["value": .object(value), "cases": .array(cases), "default": other])
   }

   // -- variables ----------------------------------------------------------------------------------------------------

   private mutating func variable_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      if is_at("set") || is_at("clear")
      {
         let is_on = take().text == "set"

         if is_at("self")
         {
            let letter = try self_switch()
            return try ended("setself", start, ["letter": .string(letter), "on": .bool(is_on)])
         }

         let flag = try flag_name()
         return try ended("setflag", start, ["name": .string(flag), "on": .bool(is_on)])
      }

      guard is_at("var"), ahead(1).text == "(" else
      {
         return nil
      }

      let name = try variable_name()

      guard ScriptLanguage.ASSIGNMENTS.contains(next.text) else
      {
         throw error("expected =, +=, -=, *=, /=, %=, |= or &=")
      }

      let operation = take().text

      if operation == "=" && accept("random")
      {
         try expect("(")
         let bound = try operand()
         try expect(")")
         return try ended("random", start, ["name": .string(name), "bound": .object(bound)])
      }

      let value = try operand()
      return try ended("assign", start, ["name": .string(name), "op": .string(operation), "value": .object(value)])
   }

   // -- messages -----------------------------------------------------------------------------------------------------

   private mutating func message_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      guard is_at_name(["msg", "msgbox", "wait_button", "close_msg", "yesno", "choice", "input_number", "wait_key",
                        "msg_pos"]) else
      {
         return nil
      }

      take()

      switch start.text
      {
         case "msg", "msgbox":
            return try message(start)

         case "yesno", "wait_key":
            let result = try result()
            return try ended(start.text, start, ["name": result])

         case "choice":
            try expect("[")
            let options = try list { Json.object(try $0.text()) }
            try expect("]")
            let cancel = accept("cancel") ? Json.int(try number()) : .null
            let result = try result()
            return try ended("choice", start, ["options": .array(JsonArray(options)), "cancel": cancel, "name": result])

         case "input_number":
            let digits = try number()
            let result = try result()
            return try ended("input_number", start, ["digits": .int(digits), "name": result])

         case "msg_pos":
            let position = try word(ScriptLanguage.MESSAGE_POSITIONS)
            return try ended("msg_pos", start, ["pos": .string(position)])

         default:
            return try ended(start.text, start)
      }
   }

   private mutating func message(_ start: ScriptToken) throws -> ScriptNode
   {
      let is_box = start.text == "msgbox"
      var kind = Json.null

      if is_box, ScriptLanguage.MESSAGE_BOXES.contains(next.text), is_text(ahead: 1)
      {
         kind = .string(take().text)
      }

      let text = try text()
      let flags = is_box ? 0 : message_flags()
      let result = kind.text == "yesno" ? try result("msgbox yesno", start) : .null
      return try ended("msg", start, ["text": .object(text), "box": .bool(is_box), "kind": kind, "flags": .int(flags),
                                      "result": result])
   }

   /// Takes the words that change how a message shows, as bits.
   mutating func message_flags() -> Int
   {
      var flags = 0

      while next.kind == .name, let flag = language.message_flags[next.text]
      {
         take()
         flags |= flag
      }

      return flags
   }

   // -- objects ------------------------------------------------------------------------------------------------------

   private mutating func object_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      guard is_at_name(["move", "face", "hide", "show", "route", "wait_moves"]) else
      {
         return nil
      }

      take()

      if start.text == "wait_moves"
      {
         // One object, or the last one that got a route.
         let object = is_at(";") ? Json.null : .object(try object_operand())
         return try ended("wait_moves", start, ["obj": object])
      }

      let object = Json.object(try object_operand())

      switch start.text
      {
         case "move":
            let direction = try word(ScriptLanguage.DIRECTIONS)
            let has_steps = !is_at(";") && !is_at("checked")
            let steps = has_steps ? try operand() : node("num", next, ["value": 1])

            // A checked walk follows the field's rules or does not start.
            let is_checked = accept("checked")
            let result = is_checked ? try optional_result() : .null
            return try ended("move", start, ["obj": object, "dir": .string(direction), "steps": .object(steps),
                                             "checked": .bool(is_checked), "result": result])

         case "face":
            let direction = try word(ScriptLanguage.DIRECTIONS + ScriptLanguage.FACES)
            return try ended("face", start, ["obj": object, "dir": .string(direction)])

         case "route":
            return try route(start, object)

         default:
            return try ended("showobj", start, ["obj": object, "on": .bool(start.text == "show")])
      }
   }

   private mutating func route(_ start: ScriptToken, _ object: Json) throws -> ScriptNode
   {
      var flags = route_flags()
      var movement = Json.null
      var steps: Json = []

      if next.kind == .name
      {
         movement = .string(try name("a movement name"))
         flags.formUnion(route_flags())
         try expect(";")
      }
      else
      {
         steps = try route_steps()
         _ = accept(";")
      }

      let repeats = flags.contains("repeat")
      return node("route", start, ["obj": object, "steps": steps, "movement": movement, "repeat": .bool(repeats),
                                   "skip": .bool(flags.contains("skip")),
                                   "nowait": .bool(repeats || flags.contains("nowait"))])
   }

   private mutating func route_flags() -> Set<String>
   {
      var flags: Set<String> = []

      while ScriptParser.ROUTE_FLAGS.contains(next.text)
      {
         flags.insert(take().text)
      }

      return flags
   }

   // -- places -------------------------------------------------------------------------------------------------------

   private mutating func place_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      if accept("warp")
      {
         return try warp(start)
      }

      if accept("place")
      {
         let object = try object_operand()
         let cell = try operands(2)
         let facing = Json.optional(optional_word(ScriptLanguage.DIRECTIONS))
         return try ended("place", start, ["obj": .object(object), "x": cell[0], "y": cell[1], "facing": facing])
      }

      guard accept("scroll") else
      {
         return nil
      }

      let direction = try word(ScriptLanguage.DIRECTIONS + ["back"])
      let cells = direction == "back" ? node("num", start, ["value": 0]) : try operand()
      var speed = ScriptParser.DEFAULT_SCROLL_SPEED

      if optional_word(["speed"]) != nil
      {
         speed = try number()
      }

      return try ended("scroll", start, ["dir": .string(direction), "cells": .object(cells), "speed": .int(speed)])
   }

   private mutating func warp(_ start: ScriptToken) throws -> ScriptNode
   {
      if is_at("to") && language.warp_slots.contains(ahead(1).text)
      {
         take()
         let slot = try word(language.warp_slots)
         let transition = transition()
         return try ended("warp_to", start, ["kind": .string(slot), "transition": transition])
      }

      let map = try name("a map name")
      let cell = try operands(2)
      let facing = Json.optional(optional_word(ScriptLanguage.DIRECTIONS))
      let transition = transition()

      // The script may go on while the warp starts.
      let goes_on = accept("nowait")
      return try ended("warp", start, ["map": .string(map), "x": cell[0], "y": cell[1], "facing": facing,
                                       "transition": transition, "nowait": .bool(goes_on)])
   }

   /// Takes a warp transition, or gives the default one.
   mutating func transition() -> Json
   {
      return .string(optional_word(language.transitions) ?? ScriptLanguage.DEFAULT_TRANSITION)
   }

   // -- effects ------------------------------------------------------------------------------------------------------

   private mutating func effect_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      guard is_at_name(["tint", "flash", "shake", "timer", "encounters"]) else
      {
         return nil
      }

      take()

      switch start.text
      {
         case "tint":
            let is_off = optional_word(["off"]) != nil
            let color = is_off ? [Int](repeating: 0, count: ScriptParser.CHANNELS) : try numbers(ScriptParser.CHANNELS)
            let strength = is_off ? 0 : try number()
            let frames = next.kind == .number ? try number() : 0
            return try ended("tint", start, ["rgb": .integers(color), "strength": .int(strength), "frames": .int(frames)])

         case "flash":
            let color = try numbers(ScriptParser.CHANNELS)
            let frames = try number()
            return try ended("flash", start, ["rgb": .integers(color), "frames": .int(frames)])

         case "shake":
            let values = try numbers(2)
            return try ended("shake", start, ["power": .int(values[0]), "frames": .int(values[1])])

         case "timer":
            let starts = try word(["start", "stop"]) == "start"
            let seconds = starts ? Json.object(try operand()) : .null
            return try ended("timer", start, ["start": .bool(starts), "seconds": seconds])

         default:
            if accept("roll")
            {
               let method = try operand()
               let result = try result()
               return try ended("encounters", start, ["on": false, "method": .object(method), "result": result])
            }

            let is_on = try word(["on", "off"]) == "on"
            return try ended("encounters", start, ["on": .bool(is_on), "method": nil, "result": nil])
      }
   }

   private mutating func numbers(_ count: Int) throws -> [Int]
   {
      return try (0..<count).map { _ in try number() }
   }
}
