/// Statements about what a game is made of: the bag, the boxes, the party, encounters, battles, the dex.
extension ScriptCompiler
{
   private static let MAX_ITEMS = 0xFFFF
   private static let MAX_VEHICLES = 8
   private static let MAX_ELEMENT = 255
   private static let MAX_VALUE = Int(Int32.max)
   private static let MAX_MODE = 255
   private static let MAX_AMOUNT = 0xFFFF

   /// The operands of "battle unowned": the last one, the item, may be left out.
   private static let UNOWNED_OPERANDS = 3
   private static let NO_ITEM = 0

   /// The widest role, and the most of its bits read at once: a variable's value has a sign.
   private static let MAX_ROLE_WIDTH = 32
   private static let MAX_ROLE_BITS = 31

   /// The roles a game's own record layout may add.
   private static let CUSTOM_ROLES = 0x80..<0x80 + 32

   /// The most members a combination takes, and the bits beside their number.
   private static let MAX_MEMBERS = 8
   private static let HAS_ITEMS = 0x80
   private static let HAS_CHOICE = 0x40
   private static let HAS_BOXES = 0x20

   /// The bit of a nursery statement that names its nursery.
   private static let NAMES_NURSERY = 0x80

   private static let ITEM_COMMANDS: [String: (operation: String, query: String?, is_counted: Bool)] =
      ["give_item": ("ItemGive", nil, true), "take_item": ("ItemTake", nil, true),
       "count_item": ("ItemCount", nil, false), "item_room": ("ItemQuery", "room", true),
       "item_pocket": ("ItemQuery", "pocket", false), "item_pc": ("ItemQuery", "pc", true)]
   private static let BOX_COMMANDS = ["deposit_box": "BoxDeposit", "withdraw_box": "BoxWithdraw",
                                      "count_boxed": "BoxCount", "open_boxes": "BoxesOpen"]
   private static let CONTACT_METHODS: Set = ["status", "odds", "fee", "call", "ringing", "answer", "ignore"]
   private static let INCOMING_CONTACTS: Set = ["ringing", "answer", "ignore"]
   private static let WAITING_NURSERIES: Set = ["pick", "name"]
   private static let WAITING_COMBINATIONS: Set = ["open", "run"]

   /// What the operands of the dex kinds may name.
   private static let DEX_SPACES: [String: [ScriptBestiary.Space?]] =
      ["param": [.entries, .parameters], "area": [.entries, .areas], "number": [.dexes, .entries],
       "tier": [.entries, .areas], "shown": [.entries, .subjects], "held item": [.entries], "held chance": [.entries],
       "raise": [.entries, .saved_parameters], "research points": [.entries], "research level": [.entries],
       "in subregion": [.entries], "in region": [.entries], "in world": [.entries]]

   func write_game(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      return write_belongings(kind, code, node, flow) || write_creatures(kind, code, node, flow) ||
             write_named(kind, code, node, flow) || write_scene(kind, code, node, flow) ||
             write_world(kind, code, node, flow)
   }

   /// A name as an error lists it among those there are.
   private func unknown(_ name: String, _ what: String, _ names: [String], none: String = "none") -> String
   {
      return "\(JsonText.repr(name)) is not \(what) (\(listed(names, none: none)))"
   }

   // -- the bag, the boxes and shops ---------------------------------------------------------------------------------

   private func write_belongings(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      let word = node.text("kind") ?? ""

      switch kind
      {
         case "item_op":
            write_item_command(word, code, node)

         case "box_op":
            code.operation(ScriptCompiler.BOX_COMMANDS[word] ?? "")
            write_variable(code, node)
            write_operands(code, node, "at")

         case "box_query":
            code.operation(ScriptCompiler.BOX_COMMANDS[word] ?? "")
            write_variable(code, node, "name")
            flow.waits = flow.waits || word == "open_boxes"

         case "transform":
            code.operation("Transform")
            write_variable(code, node, "name")
            write_operands(code, node, "member")
            flow.waits = true

         case "open_bag":
            code.operation("BagOpen")
            write_variable(code, node, "name")
            flow.waits = true

         case "time_of_day":
            code.operation("TimeOfDay")
            write_variable(code, node, "name")

         case "shop":
            let name = node.text("shop") ?? ""
            let index = battle.shops?.firstIndex(of: name)

            if battle.shops == nil
            {
               error("shop: shop names need the manifest's battle", node)
            }
            else if index == nil
            {
               error("shop: \(unknown(name, "a shop of the battle manifest", battle.shops ?? []))", node)
            }

            code.operation("Shop")
            code.byte(index ?? 0)
            write_variable(code, node, "name")
            flow.waits = true

         case "boxes":
            code.operation("Boxes")
            code.byte(index(node, "kind", "BoxesOp"))
            write_variable(code, node)
            write_operands(code, node, "move")

         default:
            return false
      }

      return true
   }

   private func write_item_command(_ kind: String, _ code: ScriptCode, _ node: ScriptNode)
   {
      guard let command = ScriptCompiler.ITEM_COMMANDS[kind] else
      {
         return
      }

      code.operation(command.operation)

      if let query = command.query
      {
         code.byte(machine.words("ItemQueryOp").firstIndex(of: query) ?? 0)
      }

      write_variable(code, node)
      write_item(code, operand(node, "item"), node)

      guard command.is_counted else
      {
         return
      }

      // Whether there is room for none more is a question, too.
      let fewest = command.query == nil ? 1 : 0
      let count = operand(node, "count")

      if let count = value(of: count), !(fewest...ScriptCompiler.MAX_ITEMS).contains(count)
      {
         error("\(kind): \(count) items (\(fewest)-\(ScriptCompiler.MAX_ITEMS))", node)
      }

      write_operand(code, count)
   }

   /// Writes an item: a value, or a name of the battle manifest. Items count from 1.
   private func write_item(_ code: ScriptCode, _ item: ScriptNode, _ node: ScriptNode)
   {
      guard item.text("k") == "item_name" else
      {
         write_operand(code, item)
         return
      }

      let kind = node.text("kind") ?? ""
      let name = item.text("name") ?? ""
      let index = battle.items?.firstIndex(of: name)

      if battle.items == nil
      {
         error("\(kind): item names need the manifest's battle (or give an id)", node)
      }
      else if index == nil
      {
         error("\(kind): \(JsonText.repr(name)) is not an item of the battle manifest", node)
      }

      write_operand(code, number(index.map { $0 + 1 } ?? 0, at: node))
   }

   // -- creatures ----------------------------------------------------------------------------------------------------

   private func write_creatures(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      switch kind
      {
         case "party":
            write_party(code, node)

         case "member":
            code.operation("Member")
            code.byte(index(node, "field", "MemberField"))
            write_variable(code, node)
            write_operands(code, node, "slot", "data")

         case "battle_setup":
            code.operation("BattleSetup")
            code.byte(index(node, "kind", "BattleSetupOp"))

            if node.text("kind") == "prepare"
            {
               write_unowned(code, node)
               code.byte(node.integer("flags") ?? 0)
            }
            else
            {
               write_variable(code, node)
            }

         case "battle":
            code.operation("Battle")
            code.byte(index(node, "kind", "BattleKind"))

            if node.text("kind") == "unowned"
            {
               write_unowned(code, node)
            }
            else
            {
               node.objects("args").forEach { write_operand(code, $0) }
            }

            write_variable(code, node)
            flow.waits = true

         case "role_get", "role_set":
            write_role(kind, code, node)

         default:
            return false
      }

      return true
   }

   private func write_unowned(_ code: ScriptCode, _ node: ScriptNode)
   {
      var values = node.objects("args")

      if values.count < ScriptCompiler.UNOWNED_OPERANDS
      {
         values.append(number(ScriptCompiler.NO_ITEM, at: node))
      }

      values.forEach { write_operand(code, $0) }
   }

   private func write_party(_ code: ScriptCode, _ node: ScriptNode)
   {
      code.operation("Party")
      code.byte(index(node, "kind", "PartyOp"))
      let given = node.child("given")

      switch node.text("kind")
      {
         case "count":
            code.byte(node["hatched"].is_truthy)
            write_variable(code, node)

         case "find":
            write_variable(code, node)
            write_variable(code, node, "species")
            write_operands(code, node, "move")

         case "give":
            write_variable(code, node)
            write_operands(code, node, "given", "level")
            write_operand(code, operand(node, "item"))

         case "lead":
            write_variable(code, node)

         case "give egg", "find species":
            write_variable(code, node)
            write_operands(code, node, "given")

         case "count alive", "has type":
            write_variable(code, node)
            write_operand(code, given ?? number(machine.constant("kNoMember"), at: node))

         case "forget":
            write_operands(code, node, "given", "move")

         default:
            break
      }
   }

   /// Writes that a script reads or changes a role of a party member.
   private func write_role(_ kind: String, _ code: ScriptCode, _ node: ScriptNode)
   {
      let (id, role) = role(of: node)
      let (slot, element) = (operand(node, "slot"), operand(node, "element"))

      if let slot = value(of: slot), !(0..<battle.party_size).contains(slot)
      {
         error("\(kind): party slot \(slot) does not exist (0-\(battle.party_size - 1))", node)
      }

      let last = role.map { $0.count - 1 } ?? ScriptCompiler.MAX_ELEMENT

      if let element = value(of: element), element < 0 || element > last
      {
         error("\(kind): element \(element) does not exist (0-\(last))", node)
      }

      let highest = role.map { min(1 << $0.width - 1, ScriptCompiler.MAX_VALUE) } ?? ScriptCompiler.MAX_VALUE

      if let bits = node.array("bits")?.integers
      {
         write_role_bits(code, node, id: id, width: role?.width ?? ScriptCompiler.MAX_ROLE_WIDTH, bits)
         return
      }

      if kind == "role_get"
      {
         let id_of_variable = variable_id(node.text("name") ?? "", node)
         check_span(node, "name", 0...highest, role.map { "role_get of a \($0.width)-bit role" } ?? "role_get")
         code.operation("RoleGet")
         code.word(id_of_variable)
         write_operand(code, slot)
         code.byte(id)
         write_operand(code, element)
         return
      }

      let given = operand(node, "value")

      if let given = value(of: given), given < 0 || given > highest
      {
         error("role_set: \(given) does not fit the role (0-\(highest))", node)
      }

      code.operation("RoleSet")
      write_operand(code, slot)
      code.byte(id)
      write_operand(code, element)
      write_operand(code, given)
   }

   /// Writes that a script reads some bits of a role.
   /// - Parameter bits: the first bit and how many.
   private func write_role_bits(_ code: ScriptCode, _ node: ScriptNode, id: Int, width: Int, _ bits: [Int])
   {
      let (first, count) = (bits[0], bits[1])

      guard count >= 1, count <= ScriptCompiler.MAX_ROLE_BITS, first >= 0, first <= width - count else
      {
         error("role_get: bits \(first) \(count) do not fit the role (\(width) bits, at most " +
               "\(ScriptCompiler.MAX_ROLE_BITS) at once)", node)
         return
      }

      let variable = variable_id(node.text("name") ?? "", node)
      check_span(node, "name", 0...(1 << count - 1), "role_get of \(count) bits")
      code.operation("RoleBits")
      code.word(variable)
      write_operands(code, node, "slot")
      code.byte(id)
      write_operands(code, node, "element")
      code.byte(first)
      code.byte(count)
   }

   /// The role a statement names by name, by a constant or by number.
   private func role(of node: ScriptNode) -> (id: Int, role: ScriptBattle.Role?)
   {
      let kind = node.text("k") ?? ""
      var id = node.integer("role") ?? 0

      if let name = node.text("role_name")
      {
         if let role = battle.role(name)
         {
            return (role.id, role)
         }

         guard let constant = constants[name]?.integer("value") else
         {
            error("\(kind): \(unknown(name, "a record role", battle.roles.map(\.name)))", node)
            return (0, nil)
         }

         id = constant
      }

      // Two roles never share a number; the last would count.
      if let role = battle.roles.last(where: { $0.id == id })
      {
         return (id, role)
      }

      if !battle.has_layout && ScriptCompiler.CUSTOM_ROLES.contains(id)
      {
         return (id, nil)
      }

      error("\(kind): role \(id) is not a record role of the layout", node)
      return (0, nil)
   }

   func write_encounter(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      let kind = node.text("kind") ?? ""
      code.operation("Encounter")
      code.byte(index(node, "kind", "EncounterOp"))

      switch kind
      {
         case "set":
            write_encounter_side(code, node, flow)

         case "select":
            write_operands(code, node, "side")

         case "get":
            code.byte(index(node, "field", "EncounterField"))
            write_variable(code, node)

         case "text":
            let flags = node.integer("flags") ?? 0
            code.byte(language.encounter_texts.first { $0.word == node.text("which") }?.bit ?? 0)
            code.byte(flags)
            flow.waits = flow.waits || flags & machine.constant("kMessageNoWait") == 0

         case "approach":
            flow.waits = true

         case "next":
            write_variable(code, node)

         default:
            break
      }

      // "continue" goes on in the encounter's own script.
      return kind != "continue"
   }

   private func write_encounter_side(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow)
   {
      code.byte(language.encounter_sides.first { $0.word == node.text("side") }?.value ?? 0)
      write_operands(code, node, "party")
      let object = operand(node, "obj")
      check_object(object, node)
      write_operand(code, object)
      code.word(node.text("beaten").map { flag_id($0, node) } ?? machine.constant("kEncounterNoFlag"))

      let texts = language.encounter_texts.compactMap { text in
         node.child("texts")?.child(text.word).map { (bit: text.bit, node: $0) }
      }
      let targets = [("after", "kEncounterHasAfter"), ("then", "kEncounterHasThen")].compactMap { key, bit in
         node.text(key).map { (bit: machine.constant(bit), script: $0) }
      }
      code.byte((texts.map(\.bit) + targets.map(\.bit)).reduce(0, |))
      texts.forEach { write_text(code, $0.node) }

      for target in targets
      {
         // Both go on there in the same frame, as a jump does.
         code.word(script_id(target.script, node) { flow.jumps.insert($0) })
      }

      let bits = node.texts("bits")
      code.byte(language.encounter_bits.filter { bits.contains($0.word) }.map(\.bit).reduce(0, |))
      let mode = node.integer("mode") ?? 0

      if !(0...ScriptCompiler.MAX_MODE).contains(mode)
      {
         error("encounter set: mode \(mode) is outside 0-\(ScriptCompiler.MAX_MODE)", node)
      }

      code.byte(mode)
   }

   // -- what a battle manifest names -----------------------------------------------------------------------------------

   private func write_named(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      let word = node.text("kind") ?? ""
      let name = node.text("name") ?? ""

      switch kind
      {
         case "field_effect":
            let names = battle.field_effects.map(\.name)
            let number = names.firstIndex(of: name)

            if number == nil
            {
               error("field_effect: " + unknown(name, "a field effect of the battle manifest's structure", names,
                                                none: "none: the manifest needs its battle"), node)
            }

            code.operation("FieldEffect")
            code.byte(index(node, "kind", "FieldEffectOp"))
            code.byte(number ?? 0)

            if word == "start"
            {
               let amount = operand(node, "amount")

               if let amount = value(of: amount), !(1...ScriptCompiler.MAX_AMOUNT).contains(amount)
               {
                  error("field_effect start: the amount is \(amount); it is 1 to \(ScriptCompiler.MAX_AMOUNT)", node)
               }

               write_operand(code, amount)
            }

            write_variable(code, node)

         case "field_action":
            let names = battle.field_actions.map(\.name)
            let number = names.firstIndex(of: name)

            if number == nil
            {
               error("field_action: " + unknown(name, "a field action of the battle manifest's structure", names,
                                                none: "none: the manifest needs its battle"), node)
            }

            code.operation("FieldAction")
            code.byte(index(node, "kind", "FieldActionOp"))
            code.byte(number ?? 0)
            write_variable(code, node)

         case "nursery":
            write_nursery(word, code, node)
            flow.waits = flow.waits || ScriptCompiler.WAITING_NURSERIES.contains(word)

         case "contact":
            write_contact(word, name, code, node)
            flow.waits = flow.waits || word == "pick"

         case "combine":
            write_combination(word, name, code, node)
            flow.waits = flow.waits || ScriptCompiler.WAITING_COMBINATIONS.contains(word)

         default:
            return false
      }

      return true
   }

   private func write_nursery(_ kind: String, _ code: ScriptCode, _ node: ScriptNode)
   {
      let nurseries = battle.eggs.nurseries
      let name = node.text("where")

      // Naming a creature works anywhere.
      if kind != "name" && nurseries.isEmpty
      {
         error("nursery \(kind): the battle manifest's structure has no nursery", node)
      }

      if let name, !nurseries.contains(name)
      {
         error("nursery \(kind) in \(name): not a nursery of the battle manifest's structure (\(listed(nurseries)))",
               node)
      }

      code.operation("Nursery")
      code.byte(index(node, "kind", "NurseryOp") | (name == nil ? 0 : ScriptCompiler.NAMES_NURSERY))

      if let name
      {
         code.byte(nurseries.firstIndex(of: name) ?? 0)
      }

      write_operands(code, node, "arg")

      if kind == "withdraw"
      {
         write_variable(code, node, "money")
      }

      write_variable(code, node)
   }

   private func write_contact(_ kind: String, _ name: String, _ code: ScriptCode, _ node: ScriptNode)
   {
      let is_method = ScriptCompiler.CONTACT_METHODS.contains(kind)
      let names = is_method ? battle.calls.methods.map(\.name) : battle.calls.lists
      let number = names.firstIndex(of: name)

      if let number, is_method
      {
         let is_incoming = battle.calls.methods[number].is_incoming

         if is_incoming && kind == "call"
         {
            error("contact \(kind) \(name): its contacts call the player (direction incoming)", node)
         }

         if !is_incoming && ScriptCompiler.INCOMING_CONTACTS.contains(kind)
         {
            error("contact \(kind) \(name): the player calls with it (direction outgoing)", node)
         }
      }
      else if number == nil
      {
         let what = is_method ? "call method" : "contact list"
         error("contact \(kind): " + unknown(name, "a \(what) of the battle manifest's structure", names,
                                             none: "none: the manifest needs its battle with calls"), node)
      }

      code.operation("Contact")
      code.byte(index(node, "kind", "ContactOp"))
      code.byte(number ?? 0)
      node.objects("args").forEach { write_operand(code, $0) }

      if kind == "role"
      {
         code.byte(role(of: node).id)
      }

      if kind == "call"
      {
         write_variable(code, node, "money")
      }

      write_variable(code, node)
   }

   private func write_combination(_ kind: String, _ name: String, _ code: ScriptCode, _ node: ScriptNode)
   {
      let names = battle.combine_methods.map(\.name)
      let number = names.firstIndex(of: name)
      let method = number.map { battle.combine_methods[$0] }
      let members = node.objects("members")
      let has_choice = node.child("chosen") != nil

      if let method
      {
         let inputs = method.inputs

         if kind != "open" && !inputs.contains(members.count)
         {
            error("combine \(kind) \(name): \(members.count) members (the method takes \(inputs.lowerBound) to " +
                  "\(inputs.upperBound))", node)
         }

         if kind == "run" && has_choice && !method.offers_results
         {
            error("combine run \(name) at: the method does not let the player pick its result (result_chooser)", node)
         }
      }
      else
      {
         error("combine: " + unknown(name, "a combination method of the battle manifest's structure", names,
                                     none: "none: the manifest needs its battle with combine_methods"), node)
      }

      if members.count > ScriptCompiler.MAX_MEMBERS
      {
         error("combine: at most \(ScriptCompiler.MAX_MEMBERS) members", node)
      }

      code.operation("Combine")
      code.byte(index(node, "kind", "CombineOp"))
      code.byte(number ?? 0)

      if kind != "open"
      {
         write_members("combine \(kind) \(name)", members, method, code, node)
         write_operands(code, node, "chosen")
      }

      write_variable(code, node)
   }

   private func write_members(_ where_: String, _ members: [ScriptNode], _ method: ScriptBattle.CombineMethod?,
                              _ code: ScriptCode, _ node: ScriptNode)
   {
      let are_items = method?.are_items ?? []
      let is_item = { (index: Int) in are_items.indices.contains(index) && are_items[index] }
      let boxes = members.indices.filter { members[$0].text("k") == "box_slot" }

      code.byte(members.count | (are_items.contains(true) ? ScriptCompiler.HAS_ITEMS : 0) |
                (node.child("chosen") != nil ? ScriptCompiler.HAS_CHOICE : 0) |
                (boxes.isEmpty ? 0 : ScriptCompiler.HAS_BOXES))

      if !boxes.isEmpty
      {
         code.byte(boxes.reduce(0) { $0 | 1 << $1 })

         if method?.takes_from_boxes == false
         {
            error("\(where_): box: the method takes nothing out of the storage boxes (from_boxes)", node)
         }
      }

      for (index, member) in members.enumerated()
      {
         if let slot = member.child("slot"), member.text("k") == "box_slot"
         {
            if is_item(index)
            {
               error("\(where_): input \(index) is an item, not a storage slot", node)
            }

            write_operand(code, slot)
            continue
         }

         if member.text("k") == "item_name" && !are_items.isEmpty && !is_item(index)
         {
            error("\(where_): input \(index) is a party member, not an item", node)
         }

         write_item(code, member, node)
      }
   }

   // -- the scene ----------------------------------------------------------------------------------------------------

   private func write_scene(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      switch kind
      {
         case "darkness":
            let darkest = inputs.world?.darkest ?? MapFormat.MAX_DARKNESS
            let level = operand(node, "level")

            if let level = value(of: level), !(0...darkest).contains(level)
            {
               error("darkness: level \(level) (0 lit to \(darkest), the world's darkest)", node)
            }

            code.operation(node["fade"].is_truthy ? "DarknessFade" : "Darkness")
            write_operand(code, level)

         case "map_view":
            code.operation("MapView")
            code.byte(index(node, "kind", "MapViewOp"))
            write_operands(code, node, "n")

         case "animation":
            code.operation("Animation")
            code.byte(index(node, "kind", "AnimationOp"))
            write_operands(code, node, "first", "value")

         case "camera":
            code.operation("Camera")
            code.byte(index(node, "kind", "CameraOp"))
            node.objects("shake").forEach { write_operand(code, $0) }

         case "picture":
            code.operation("Picture")
            code.byte(index(node, "kind", "PictureOp"))
            node.objects("show").forEach { write_operand(code, $0) }

         case "screen":
            code.operation("Screen")
            write_operands(code, node, "screen")

         case "vehicle":
            code.operation("Vehicle")
            code.byte(vehicle(node))

         default:
            return false
      }

      return true
   }

   private func vehicle(_ node: ScriptNode) -> Int
   {
      let known = inputs.world?.vehicles
      var index = node.integer("index") ?? 0

      if let name = node.text("name")
      {
         if known == nil
         {
            error("vehicle \(name): class names need the manifest's world (or give a class number)", node)
         }
         else if known?.contains(name) == false
         {
            error("vehicle: \(JsonText.repr(name)) is not a vehicle class of the world " +
                  "(\((known ?? []).joined(separator: ", ")))", node)
         }

         index = known?.firstIndex(of: name) ?? 0
      }

      let count = known?.count ?? ScriptCompiler.MAX_VEHICLES

      if index < 0 || index >= count
      {
         error("vehicle: class \(index) does not exist (0-\(count - 1))", node)
         index = 0
      }

      return index
   }

   // -- the world ----------------------------------------------------------------------------------------------------

   private func write_world(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      switch kind
      {
         case "clock":
            code.operation("Clock")
            code.byte(index(node, "kind", "ClockOp"))
            let has_result = node.text("result") != nil

            if node.text("kind") == "events"
            {
               code.byte(has_result)
            }

            if has_result
            {
               write_variable(code, node)
            }

            write_operands(code, node, "hours")

         case "save":
            code.operation("Save")
            write_variable(code, node)

         case "dex":
            write_dex(code, node)

         case "plot":
            write_plot(code, node)

         case "flight":
            write_flight(code, node)
            flow.waits = flow.waits || node.text("kind") == "menu" || node.text("kind") == "visit"

         case "escape":
            if inputs.world?.has_escape != true
            {
               error("escape: no map of the manifest's world has escape_point (nothing records an escape point)", node)
            }

            code.operation("Escape")
            write_transition(code, node)
            write_variable(code, node)
            flow.waits = true

         default:
            return false
      }

      return true
   }

   private func write_flight(_ code: ScriptCode, _ node: ScriptNode)
   {
      let kind = node.text("kind") ?? ""
      let points = inputs.world?.flight_points.map(\.name) ?? []
      var number = 0

      if let point = node.text("point")
      {
         if let found = points.firstIndex(of: point)
         {
            number = found
         }
         else
         {
            error("flight \(kind): " + unknown(point, "a flight point of the manifest's world", points,
                                               none: "none: the world needs flight_points"), node)
         }
      }
      else if points.isEmpty
      {
         error("flight menu: the manifest's world has no flight_points", node)
      }

      code.operation("Flight")
      code.byte(index(node, "kind", "FlightOp"))

      if kind == "menu"
      {
         write_variable(code, node)
         return
      }

      code.byte(number)

      if kind == "visit"
      {
         write_transition(code, node)
      }
   }

   private func write_plot(_ code: ScriptCode, _ node: ScriptNode)
   {
      code.operation("Plot")
      code.byte(index(node, "kind", "PlotOp"))

      if node.text("result") != nil
      {
         write_variable(code, node)
      }

      let plot = operand(node, "plot")

      // "at" takes an object, everything else a plot by name or number.
      write_operand(code, node.text("kind") == "at" ? plot : named(plot, inputs.world?.plots, first: 0))

      if let crop = node.child("crop")
      {
         // Crop 0 is none.
         write_operand(code, named(crop, inputs.world?.crops, first: 1))
      }
   }

   /// A name's number as an operand. Constants come first; an unknown name stays, and writing it reports it.
   private func named(_ node: ScriptNode, _ names: [String]?, first: Int) -> ScriptNode
   {
      guard let name = node.text("name"), node.text("k") == "constname", !constants.contains(name),
            let index = names?.firstIndex(of: name) else
      {
         return node
      }

      return number(first + index, at: node)
   }

   private func write_dex(_ code: ScriptCode, _ node: ScriptNode)
   {
      let kind = node.text("kind") ?? ""
      let has_result = node.text("result") != nil
      code.operation("Dex")
      code.byte(index(node, "kind", "DexOp"))
      code.byte(node["regional"].is_truthy)

      if has_result || kind == "raise"
      {
         write_variable(code, node)
      }

      write_operands(code, node, "species")
      let spaces = ScriptCompiler.DEX_SPACES[kind] ?? []

      for (index, value) in node.objects("operands").enumerated()
      {
         write_operand(code, named(value, spaces.indices.contains(index) ? spaces[index] : nil, "dex \(kind)", node))
      }
   }

   /// An operand that may name something of the bestiary.
   private func named(_ value: ScriptNode, _ space: ScriptBestiary.Space?, _ where_: String, _ node: ScriptNode)
      -> ScriptNode
   {
      let name = value.text("name") ?? ""
      let is_text = value.text("k") == "bestiary_name"
      let is_name = value.text("k") == "constname" && !constants.contains(name) && bestiary?.constants[name] == nil

      guard is_text || is_name else
      {
         return value
      }

      var found = 0

      if let bestiary
      {
         if let space
         {
            let names = bestiary.names(space)

            // Where a parameter and a function share a name, the function counts.
            if let id = names.last(where: { $0.name == name })?.id
            {
               found = id
            }
            else
            {
               error("\(where_): unknown \(space.word) \(JsonText.repr(name)) " +
                     "(\(listed(names.map(\.name), none: "the bestiary declares none")))", node)
            }
         }
         else
         {
            error("\(where_): this operand takes a number, not the name \(JsonText.repr(name))", node)
         }
      }
      else if is_text
      {
         error("\(where_): \(JsonText.repr(name)) names a bestiary id, but the compile knows no bestiary " +
               "(the manifest's \"bestiary\" or --bestiary)", node)
      }
      else
      {
         return value
      }

      return number(found, at: value)
   }
}
