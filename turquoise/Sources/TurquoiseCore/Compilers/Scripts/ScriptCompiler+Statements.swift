/// The language's own statements.
extension ScriptCompiler
{
   private static let MAX_CALL_TABLE = 255
   private static let MAX_RANDOM = 65536
   private static let MAX_KEY = 10
   private static let MAX_DIGITS = 9
   private static let MAX_SCROLL_SPEED = 4
   private static let MAX_CHANNEL = 31
   private static let MAX_TINT = 16
   private static let MAX_SHAKE = 8
   private static let MAX_SECONDS = 5999
   private static let BACK = 4
   private static let DECIMAL = 10
   private static let SIMPLE_ASSIGNMENTS = ["=": "SetVar", "+=": "AddVar", "-=": "SubVar"]
   private static let FACES = ["player": "kFacePlayer", "self": "kFaceSelf", "opposite_player": "kFaceOppositePlayer",
                               "encounter": "kFaceEncounter"]

   /// Writes statements.
   /// - Returns: whether the script can go on after them.
   func write(_ code: ScriptCode, _ statements: [ScriptNode], _ flow: Flow) -> Bool
   {
      var goes_on = true

      for statement in statements
      {
         if !goes_on && statement.text("k") != "label"
         {
            // Once for all that follow.
            warn("unreachable statement", statement)
         }

         goes_on = write(code, statement, flow)
      }

      return goes_on
   }

   private func write(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      let kind = node.text("k") ?? ""

      if let goes_on = write_flow(kind, code, node, flow)
      {
         return goes_on
      }

      if kind == "encounter"
      {
         return write_encounter(code, node, flow)
      }

      let is_known = write_variables(kind, code, node) || write_messages(kind, code, node, flow) ||
                     write_objects(kind, code, node, flow) || write_places(kind, code, node, flow) ||
                     write_effects(kind, code, node) || write_game(kind, code, node, flow) ||
                     write_field(kind, code, node, flow)

      if !is_known
      {
         error("internal: unknown statement \(kind)", node)
      }

      return true
   }

   // -- flow ---------------------------------------------------------------------------------------------------------

   private func write_flow(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool?
   {
      switch kind
      {
         case "label":
            let name = node.text("name") ?? ""

            if code.labels[name] != nil
            {
               error("label \(JsonText.repr(name)) appears twice", node)
            }

            code.place(name)
            return true

         case "goto":
            code.operation("Goto")
            code.target(node.text("label") ?? "", node, is_goto: true)
            return false

         case "return", "end":
            code.operation(kind == "return" ? "Return" : "End")
            return false

         case "if":
            return write_if(code, node, flow)

         case "while":
            let (top, done) = (code.new_label(), code.new_label())
            code.place(top)
            jump(code, operand(node, "cond"), done, when: false)
            _ = write(code, node.objects("body"), flow)
            code.operation("Goto")
            code.target(top, node)
            code.place(done)
            return true

         case "switch":
            write_switch(code, node, flow)
            return true

         case "call":
            let is_loose = node["loose"].is_truthy

            // A loose call becomes a jump when the stack is full, so it never adds to the depth.
            let id = script_id(node.text("script") ?? "", node) {
               _ = is_loose ? flow.jumps.insert($0) : flow.calls.insert($0)
            }
            code.operation(is_loose ? "CallLoose" : "Call")
            code.word(id)
            return true

         case "calltable":
            write_call_table(code, node, flow)
            return true

         case "when":
            return write(code, chosen(node), flow)

         default:
            return nil
      }
   }

   private func write_if(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      let (other, done) = (code.new_label(), code.new_label())
      jump(code, operand(node, "cond"), other, when: false)
      let goes_on = write(code, node.objects("then"), flow)

      guard node.array("other") != nil else
      {
         code.place(other)
         return true
      }

      if goes_on
      {
         code.operation("Goto")
         code.target(done, node)
      }

      code.place(other)
      let other_goes_on = write(code, node.objects("other"), flow)
      code.place(done)
      return goes_on || other_goes_on
   }

   private func write_switch(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow)
   {
      let done = code.new_label()
      let cases = node.objects("cases").map { (node: $0, label: code.new_label()) }
      var seen: Set<Int> = []

      for (part, label) in cases
      {
         for given in part.objects("values")
         {
            guard let value = value(of: given) else
            {
               error("case values are constants", given)
               continue
            }

            if !seen.insert(value).inserted
            {
               error("case \(value) appears twice", given)
            }

            let condition = number(0, at: given)
            condition["k"] = "cmp"
            condition["op"] = "=="
            condition["a"] = node["value"]
            condition["b"] = .object(number(value, at: given))
            jump(code, condition, label, when: true)
         }
      }

      _ = write(code, node.objects("default"), flow)
      code.operation("Goto")
      code.target(done, node)

      for (part, label) in cases
      {
         code.place(label)

         if write(code, part.objects("body"), flow)
         {
            code.operation("Goto")
            code.target(done, part)
         }
      }

      code.place(done)
   }

   private func write_call_table(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow)
   {
      code.operation("CallTable")
      write_operand(code, operand(node, "sel"))
      let targets = node.texts("targets")

      if targets.count > ScriptCompiler.MAX_CALL_TABLE
      {
         error("a call table names at most \(ScriptCompiler.MAX_CALL_TABLE) scripts", node)
      }

      code.byte(targets.count)
      targets.forEach { target in code.word(script_id(target, node) { flow.calls.insert($0) }) }
   }

   // -- variables ----------------------------------------------------------------------------------------------------

   private func write_variables(_ kind: String, _ code: ScriptCode, _ node: ScriptNode) -> Bool
   {
      let name = node.text("name") ?? ""

      switch kind
      {
         case "setflag":
            code.operation(node["on"].is_truthy ? "SetFlag" : "ClearFlag")
            code.word(flag_id(name, node))

         case "setself":
            code.operation("SelfSwitch")
            code.byte(self_switch(node))
            code.byte(node["on"].is_truthy)
            uses_self_switches = true

         case "assign":
            write_assignment(name, code, node)

         case "random":
            let id = variable_id(name, node)
            let bound = operand(node, "bound")

            if let most = value(of: bound)
            {
               if (1...ScriptCompiler.MAX_RANDOM).contains(most)
               {
                  check_span(node, "name", 0...most - 1, "random(\(most))")
               }
               else
               {
                  error("random(n) takes n from 1 to \(ScriptCompiler.MAX_RANDOM)", node)
               }
            }

            code.operation("Random")
            code.word(id)
            write_operand(code, bound)

         default:
            return false
      }

      return true
   }

   private func write_assignment(_ name: String, _ code: ScriptCode, _ node: ScriptNode)
   {
      let sign = node.text("op") ?? ""
      let given = operand(node, "value")
      let id = variable_id(name, node)

      if let index = machine.words("VarOpKind").firstIndex(of: sign)
      {
         if ["/=", "%="].contains(sign) && value(of: given) == 0
         {
            error("\(sign) 0 divides by zero", node)
         }

         code.operation("VarOp")
         code.byte(index)
         code.word(id)
      }
      else
      {
         code.operation(ScriptCompiler.SIMPLE_ASSIGNMENTS[sign] ?? "SetVar")
         code.word(id)

         if sign == "="
         {
            check_range(name, node, value(of: given))
         }
      }

      write_operand(code, given)
   }

   // -- messages -----------------------------------------------------------------------------------------------------

   private func write_messages(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      switch kind
      {
         case "msg":
            write_message(code, node, flow)
            return true

         case "close_msg":
            code.operation("CloseMessage")
            return true

         case "msg_pos":
            code.operation("MessagePos")
            code.byte(ScriptLanguage.MESSAGE_POSITIONS.firstIndex(of: node.text("pos") ?? "") ?? 0)
            return true

         case "wait_button":
            code.operation("WaitButton")

         case "yesno":
            code.operation("YesNo")
            write_variable(code, node, "name")
            check_span(node, "name", 0...1, "yesno")

         case "choice":
            write_choice(code, node)

         case "delay":
            code.operation("Delay")
            let frames = operand(node, "frames")

            if let count = value(of: frames), count < 0
            {
               error("delay frames cannot be negative", node)
            }

            write_operand(code, frames)

         case "input_number":
            let given = node.integer("digits") ?? 0
            let digits = max(1, min(ScriptCompiler.MAX_DIGITS, given))

            if digits != given
            {
               error("input_number takes 1-\(ScriptCompiler.MAX_DIGITS) digits", node)
            }

            let id = variable_id(node.text("name") ?? "", node)
            let highest = (0..<digits).reduce(1) { power, _ in power * ScriptCompiler.DECIMAL } - 1
            check_span(node, "name", 0...highest, "\(given) digits")
            code.operation("InputNumber")
            code.word(id)
            code.byte(digits)

         case "wait_key":
            let id = variable_id(node.text("name") ?? "", node)
            check_span(node, "name", 1...ScriptCompiler.MAX_KEY, "a key code")
            code.operation("WaitKey")
            code.word(id)

         default:
            return false
      }

      flow.waits = true
      return true
   }

   private func write_message(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow)
   {
      let kind = node.text("kind")
      let flags = node.integer("flags") ?? 0
      let is_box = node["box"].is_truthy
      let lock = machine.constant(kind == "sign" ? "kLockAll" : "kLockSelf")

      if kind == "npc" || kind == "sign"
      {
         code.operation("Lock")
         code.byte(lock)
      }

      if kind == "npc"
      {
         code.operation("ObjectFace")
         write_operand(code, number(machine.constant("kObjectSelf"), at: node))
         code.byte(machine.constant("kFacePlayer"))
      }

      code.operation(flags == 0 ? "Message" : "MessageEx")

      if flags != 0
      {
         code.byte(flags)
      }

      write_text(code, operand(node, "text"))

      if kind == "yesno"
      {
         code.operation("YesNo")
         write_variable(code, node)
         check_span(node, "result", 0...1, "msgbox yesno")
      }
      else if is_box
      {
         code.operation("WaitButton")
      }

      if let kind, kind != "yesno"
      {
         code.operation("Release")
         code.byte(lock)
      }

      flow.waits = flow.waits || is_box || flags & machine.constant("kMessageNoWait") == 0
   }

   private func write_choice(_ code: ScriptCode, _ node: ScriptNode)
   {
      let options = node.objects("options")
      let most = machine.constant("kMaxChoices")
      let cancel = node.integer("cancel")

      if options.count > most
      {
         error("a choice has at most \(most) options", node)
      }

      if let cancel, !options.indices.contains(cancel)
      {
         error("cancel must be an option index 0-\(options.count - 1)", node)
      }

      code.operation("Choice")
      write_variable(code, node, "name")
      check_span(node, "name", 0...options.count - 1, "a choice of \(options.count)")
      code.byte(cancel ?? machine.constant("kNoCancel"))
      code.byte(options.count)
      options.forEach { write_text(code, $0) }
   }

   // -- objects ------------------------------------------------------------------------------------------------------

   private func write_objects(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      let object = operand(node, "obj")
      let word = object.text("obj")

      switch kind
      {
         case "move":
            check_object(object, node)
            write_move(code, node, object)
            flow.waits = true

         case "face":
            check_object(object, node)
            let direction = node.text("dir") ?? ""

            if direction == word
            {
               error("\(direction) cannot face itself", node)
            }

            code.operation("ObjectFace")
            write_operand(code, object)
            code.byte(ScriptCompiler.FACES[direction].map(machine.constant) ?? direction_index(node, "dir"))

         case "showobj":
            check_object(object, node)

            if word == "player"
            {
               error("the player cannot be hidden or shown (only map objects)", node)
            }

            code.operation(node["on"].is_truthy ? "ObjectShow" : "ObjectHide")
            write_operand(code, object)

         case "route":
            check_object(object, node)
            write_route(code, node, object)
            flow.waits = flow.waits || !node["nowait"].is_truthy

         case "wait_moves":
            if node.child("obj") != nil
            {
               check_object(object, node, allows_last: true)
               code.operation("WaitObject")
               write_operand(code, object)
            }
            else
            {
               code.operation("WaitMoves")
            }

            flow.waits = true

         case "native":
            write_native(code, node, flow)

         default:
            return false
      }

      return true
   }

   /// The number of a direction, or of keeping the one there is.
   func direction_index(_ node: ScriptNode, _ key: String = "facing") -> Int
   {
      return node.text(key).flatMap(ScriptLanguage.DIRECTIONS.firstIndex) ?? machine.constant("kKeepFacing")
   }

   private func write_move(_ code: ScriptCode, _ node: ScriptNode, _ object: ScriptNode)
   {
      let is_checked = node["checked"].is_truthy
      let steps = operand(node, "steps")
      code.operation(is_checked ? "ObjectMoveChecked" : "ObjectMove")
      write_operand(code, object)
      code.byte(direction_index(node, "dir"))

      if let count = value(of: steps), !(0...ScriptCompiler.MAX_WORD).contains(count)
      {
         error("move takes 0-\(ScriptCompiler.MAX_WORD) steps", node)
      }

      write_operand(code, steps)

      if is_checked
      {
         write_variable(code, node)
      }
   }

   private func write_route(_ code: ScriptCode, _ node: ScriptNode, _ object: ScriptNode)
   {
      let repeats = node["repeat"].is_truthy

      if repeats && object.text("obj") == "player"
      {
         error("the player cannot take a repeating route", node)
      }

      var source = node

      if let name = node.text("movement")
      {
         if let movement = movements[name]
         {
            source = movement
         }
         else
         {
            error("unknown movement \(JsonText.repr(name))", node)
         }
      }

      let lookup = RouteCompiler.Lookup(
         flag: { [self] in flag_id($0, node) },
         sprite: { [self] in UInt32(truncatingIfNeeded: key($0, "route sprite", node)) },
         step: { [self] name in
            guard let index = route_steps.keys.firstIndex(of: name) else
            {
               throw RouteCompiler.RouteError("unknown game route step \(JsonText.repr(name)) (declare it with " +
                                              "'step \(name);')")
            }

            return index
         })
      let steps = source.array("steps")?.arrays.map(\.texts) ?? []
      let bytes: [UInt8]

      do
      {
         bytes = try RouteCompiler.compile(steps, repeats: repeats, skips: node["skip"].is_truthy, lookup)
      }
      catch
      {
         self.error("route: \(words(for: error))", source)
         bytes = [0, 0]
      }

      code.operation("Route")
      write_operand(code, object)
      code.byte(node["nowait"].is_truthy ? machine.constant("kRouteNoWait") : 0)
      code.word(bytes.count)
      code.raw(bytes)
   }

   private func write_native(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow)
   {
      let name = node.text("name") ?? ""
      let values = node.objects("args")
      let native = natives[name]

      if let native
      {
         used.insert(ScriptName(.native, name))
         let count = native.texts("params").count

         if values.count != count
         {
            error("\(name) takes \(count) argument(s), not \(values.count)", node)
         }

         if node.text("result") != nil && !native["returns"].is_truthy
         {
            error("\(name) returns no value", node)
         }

         flow.waits = flow.waits || native["waits"].is_truthy
      }
      else
      {
         error("unknown native \(JsonText.repr(name)) (declare it with 'native \(name)(...);')", node)
      }

      code.operation("Native")
      code.word(native_ids[name] ?? 0)
      code.byte(values.count)
      values.forEach { write_operand(code, $0) }
      write_variable(code, node)
   }

   // -- places -------------------------------------------------------------------------------------------------------

   private func write_places(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      switch kind
      {
         case "warp_to":
            code.operation("WarpTo")
            code.byte(index(node, "kind", "WarpSlot"))
            write_transition(code, node)
            flow.waits = true

         case "warp":
            let goes_on = node["nowait"].is_truthy
            code.operation("Warp")
            write_map(code, node)
            code.byte(direction_index(node) | (goes_on ? machine.constant("kWarpNoWait") : 0))
            write_transition(code, node)
            flow.waits = flow.waits || !goes_on

         case "place":
            let object = operand(node, "obj")
            check_object(object, node)

            if object.text("obj") == "camera"
            {
               error("place takes a map object or the player", node)
            }

            code.operation("Place")
            write_operands(code, node, "obj", "x", "y")
            code.byte(direction_index(node))

         case "scroll":
            let speed = node.integer("speed") ?? 0
            let allowed = max(1, min(ScriptCompiler.MAX_SCROLL_SPEED, speed))

            if speed != allowed
            {
               error("scroll speed is 1-\(ScriptCompiler.MAX_SCROLL_SPEED)", node)
            }

            code.operation("Scroll")
            code.byte(node.text("dir") == "back" ? ScriptCompiler.BACK : direction_index(node, "dir"))
            write_operands(code, node, "cells")
            code.byte(allowed)
            flow.waits = true

         default:
            return false
      }

      return true
   }

   /// Writes the map and the cell of a warp.
   func write_map(_ code: ScriptCode, _ node: ScriptNode)
   {
      let name = node.text("map") ?? ""

      if let world = inputs.world, !world.maps.contains(name)
      {
         error("\(node.text("k") ?? ""): \(JsonText.repr(name)) is not a map of the world", node)
      }

      code.long(key("map:\(name)", "map", node))
      write_operands(code, node, "x", "y")
   }

   func write_transition(_ code: ScriptCode, _ node: ScriptNode)
   {
      let name = node.text("transition") ?? ScriptLanguage.DEFAULT_TRANSITION
      let is_default = name == ScriptLanguage.DEFAULT_TRANSITION
      code.byte(is_default ? machine.constant("kTransitionDefault") : language.transitions.firstIndex(of: name) ?? 0)
   }

   // -- effects ------------------------------------------------------------------------------------------------------

   private func write_effects(_ kind: String, _ code: ScriptCode, _ node: ScriptNode) -> Bool
   {
      let frames = node.integer("frames") ?? 0

      switch kind
      {
         case "tint", "flash":
            let color = node.array("rgb")?.integers ?? []
            let strength = node.integer("strength") ?? 0
            let is_tint = kind == "tint"
            let fewest = is_tint ? 0 : 1

            if color.contains(where: { !(0...ScriptCompiler.MAX_CHANNEL).contains($0) })
            {
               error("\(kind) colors are 0-\(ScriptCompiler.MAX_CHANNEL) (red, green, blue)", node)
            }

            if !(0...ScriptCompiler.MAX_TINT).contains(strength)
            {
               error("tint strength is 0-\(ScriptCompiler.MAX_TINT)", node)
            }

            if !(fewest...ScriptCompiler.MAX_WORD).contains(frames)
            {
               error("\(kind) frames are \(fewest)-\(ScriptCompiler.MAX_WORD)", node)
            }

            code.operation(is_tint ? "Tint" : "Flash")
            color.forEach { code.byte($0 & ScriptCompiler.MAX_CHANNEL) }

            if is_tint
            {
               code.byte(max(0, min(ScriptCompiler.MAX_TINT, strength)))
            }

            code.word(frames)

         case "shake":
            let power = node.integer("power") ?? 0

            if !(1...ScriptCompiler.MAX_SHAKE).contains(power) || !(1...ScriptCompiler.MAX_WORD).contains(frames)
            {
               error("shake takes a power of 1-\(ScriptCompiler.MAX_SHAKE) pixels and 1-\(ScriptCompiler.MAX_WORD) frames",
                     node)
            }

            code.operation("Shake")
            code.byte(power)
            code.word(frames)

         case "timer":
            if let seconds = node.child("seconds")
            {
               if let count = value(of: seconds), !(1...ScriptCompiler.MAX_SECONDS).contains(count)
               {
                  error("timer start takes 1-\(ScriptCompiler.MAX_SECONDS) seconds", node)
               }

               code.operation("TimerStart")
               write_operand(code, seconds)
            }
            else
            {
               code.operation("TimerStop")
            }

         case "encounters":
            code.operation("Encounters")

            if let method = node.child("method")
            {
               code.byte(machine.constant("kEncountersRoll"))
               write_operand(code, method)
               write_variable(code, node)
            }
            else
            {
               code.byte(node["on"].is_truthy)
            }

         default:
            return false
      }

      return true
   }
}
