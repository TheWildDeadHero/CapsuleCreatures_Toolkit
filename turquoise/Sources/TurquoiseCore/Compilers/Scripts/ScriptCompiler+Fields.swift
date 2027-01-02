/// Statements of imported event scripts: locks, doors, weather, props, menus, names and sounds.
extension ScriptCompiler
{
   private static let MAX_FADE_SPEED = 255
   private static let MAX_MART_KIND = 255
   private static let OBJECT_COMMANDS = ["remove": "ObjectRemove", "visible": "ObjectVisible",
                                         "set_template": "ObjectTemplate"]
   private static let OVERRIDES = ["clear", "apply"]

   func write_field(_ kind: String, _ code: ScriptCode, _ node: ScriptNode, _ flow: Flow) -> Bool
   {
      switch kind
      {
         case "lock", "release":
            code.operation(kind == "lock" ? "Lock" : "Release")
            code.byte(machine.constant(node["all"].is_truthy ? "kLockAll" : "kLockSelf"))

         case "wait_msg", "wait_state":
            code.operation(kind == "wait_msg" ? "WaitMessage" : "WaitState")
            flow.waits = true

         case "remove", "visible", "set_template":
            write_object_change(kind, code, node)

         case "order":
            let order = node.integer("order")
            code.operation("ObjectOrder")
            write_operands(code, node, "obj")
            code.byte(order != nil)
            code.byte(order ?? 0)

         case "door":
            code.operation("Door")
            code.byte(index(node, "kind", "DoorOp"))

            if node.text("kind") == "wait"
            {
               flow.waits = true
            }
            else
            {
               write_operands(code, node, "x", "y")
            }

         case "weather":
            code.operation("Weather")
            code.byte(index(node, "kind", "WeatherOp"))
            write_operands(code, node, "value")

         case "fade":
            let speed = node.integer("speed") ?? 0

            if !(0...ScriptCompiler.MAX_FADE_SPEED).contains(speed)
            {
               error("fade speed is 0-\(ScriptCompiler.MAX_FADE_SPEED) (frames per step; 0: the default)", node)
            }

            code.operation("Fade")
            code.byte(index(node, "kind", "FadeOp"))
            code.byte(speed)
            code.byte(node["swap"].is_truthy ? machine.constant("kFadeSwap") : 0)
            flow.waits = true

         case "set_metatile":
            code.operation("SetMetatile")
            write_operands(code, node, "x", "y", "id", "solid")

         case "set_metatiles", "flicker_metatile":
            code.operation(kind == "set_metatiles" ? "SetMetatiles" : "FlickerMetatile")
            node.objects("args").forEach { write_operand(code, $0) }

         case "respawn":
            code.operation("Respawn")
            write_operands(code, node, "value")

         case "override":
            write_override(code, node)

         case "set_warp":
            code.operation("SetWarp")
            code.byte(index(node, "kind", "WarpSlot"))
            write_map(code, node)

         case "sound":
            write_sound(code, node)

         case "wait_sound":
            code.operation("WaitSound")
            code.byte(index(node, "kind", "SoundWait"))
            flow.waits = true

         case "mart_open":
            write_mart(code, node)
            flow.waits = true

         case "menu":
            write_menu(code, node)
            flow.waits = true

         case "prop":
            write_prop(code, node)

         case "counter":
            write_counter(code, node)

         case "stat", "stat_get":
            write_stat(kind, code, node)

         case "name_set":
            write_name(code, node)

         default:
            return false
      }

      return true
   }

   /// The key of an asset that must be of a kind, as far as the game's own assets say.
   private func key(_ reference: String, _ where_: String, _ kind: String, _ node: ScriptNode,
                    _ message: (String) -> String) -> Int
   {
      let key = key(reference, where_, node)

      // It may come from another asset manifest than the scripts' own.
      if let known = asset_kind(key), known != kind
      {
         error(message(known), node)
      }

      return key
   }

   private func write_object_change(_ kind: String, _ code: ScriptCode, _ node: ScriptNode)
   {
      let object = operand(node, "obj")
      let word = object.text("obj")
      let allows_player = kind == "visible"
      check_object(object, node)

      if word == "camera" || word == "player" && !allows_player
      {
         error("\(kind) takes a map object\(allows_player ? " or the player" : "")", node)
      }

      code.operation(ScriptCompiler.OBJECT_COMMANDS[kind] ?? "")
      write_operand(code, object)

      if kind == "visible"
      {
         code.byte(node["on"].is_truthy)
      }
      else if kind == "set_template"
      {
         code.byte(index(node, "kind", "TemplateOp"))
         write_operands(code, node, "a", "b")
      }
   }

   private func write_override(_ code: ScriptCode, _ node: ScriptNode)
   {
      let name = node.text("set") ?? ""
      let sets = inputs.world?.override_sets ?? []

      guard let index = sets.firstIndex(of: name) else
      {
         error("override: \(JsonText.repr(name)) is not an override set of the manifest's world (\(listed(sets)))", node)
         return
      }

      code.operation("Override")
      code.byte(ScriptCompiler.OVERRIDES.firstIndex(of: node.text("kind") ?? "") ?? 0)
      code.word(index)
   }

   private func write_sound(_ code: ScriptCode, _ node: ScriptNode)
   {
      let kind = node.text("kind") ?? ""
      let count = language.sounds.first { $0.word == kind }?.operands ?? 0
      let given = node.objects("args")

      if given.count > count
      {
         error("sound \(kind) takes \(count) operand(s)", node)
      }

      // What is left out is 0.
      let values = given + (0..<max(0, count - given.count)).map { _ in number(0, at: node) }
      code.operation("Sound")
      code.byte(language.sounds.firstIndex { $0.word == kind } ?? 0)
      code.byte(values.count)
      values.forEach { write_operand(code, $0) }
   }

   private func write_mart(_ code: ScriptCode, _ node: ScriptNode)
   {
      let name = node.text("name") ?? ""
      let kind = node.integer("kind") ?? 0
      let mart = marts[name]

      if mart == nil
      {
         error("unknown mart \(JsonText.repr(name))", node)
      }

      let items = (mart?.objects("items") ?? []).map { item in
         guard let value = value(of: item), (0...ScriptCompiler.MAX_WORD).contains(value) else
         {
            error("a mart's items are constants 0-\(ScriptCompiler.MAX_WORD)", item)
            return 0
         }

         return value
      }

      if !(0...ScriptCompiler.MAX_MART_KIND).contains(kind)
      {
         error("a mart kind is 0-\(ScriptCompiler.MAX_MART_KIND)", node)
      }

      code.operation("Mart")
      code.byte(kind)
      code.word(items.count)
      items.forEach(code.word)
   }

   private func write_menu(_ code: ScriptCode, _ node: ScriptNode)
   {
      let keys = [("list", "list"), ("style", "text_box")].map { field, kind in
         node.text(field).map { reference in
            key(reference, "menu \(kind)", kind, node) { "menu: \(reference) is a \($0), not a \(kind)" }
         } ?? 0
      }
      let cancel = node.integer("cancel")
      let place = node.array("at")?.integers
      let optional_flags = [("kMenuBack", cancel != nil && node["back"].is_truthy), ("kMenuAt", place != nil),
                            ("kMenuShow", node.child("show") != nil)]
      let flags = optional_flags.reduce(node.integer("flags") ?? 0) { $1.1 ? $0 | machine.constant($1.0) : $0 }

      code.operation("Menu")
      write_variable(code, node, "name")
      code.byte(flags)
      (place ?? [0, 0]).forEach(code.byte)
      ["cursor", "columns", "rows", "delay"].forEach { code.byte(node.integer($0) ?? 0) }
      code.byte(cancel ?? machine.constant("kNoCancel"))
      keys.forEach(code.long)
      write_operands(code, node, "show")
   }

   private func write_prop(_ code: ScriptCode, _ node: ScriptNode)
   {
      let kind = node.text("kind") ?? ""
      code.operation("Prop")
      code.byte(index(node, "kind", "PropOp"))
      code.byte(node.integer("id") ?? 0)

      if let sprite = node.text("sprite"), kind == "place"
      {
         code.long(key(sprite, "prop sprite", "sprite", node) { "prop place: \(sprite) is a \($0), not a sprite" })
         write_operands(code, node, "x", "y")
         code.byte(node.integer("elevation") ?? 0)
      }

      if kind == "place" || kind == "face"
      {
         code.byte(direction_index(node))
      }
   }

   private func write_counter(_ code: ScriptCode, _ node: ScriptNode)
   {
      let name = node.text("box") ?? ""
      let counters = settings?.counters ?? []

      guard let index = counters.firstIndex(where: { $0.name == name }) else
      {
         error("counter: \(JsonText.repr(name)) is no counter of the manifest's counters", node)
         return
      }

      code.operation("Counter")
      code.byte(self.index(node, "kind", "CounterOp"))
      code.byte(index)
      code.word(variable_id(counters[index].variable, node))

      guard node.text("kind") == "show" else
      {
         return
      }

      node.array("at")?.integers.forEach(code.byte)
      let label = number(0, at: node)
      label["k"] = "inline"
      label["file"] = node["file"]
      label["text"] = .string(counters[index].label)
      write_text(code, label)
   }

   private func write_stat(_ kind: String, _ code: ScriptCode, _ node: ScriptNode)
   {
      let name = node.text("stat") ?? ""
      let stats = settings?.stats ?? []

      guard let index = stats.firstIndex(where: { $0.name == name }) else
      {
         error("stat: \(JsonText.repr(name)) is no statistic of the manifest's stats", node)
         return
      }

      if kind == "stat_get"
      {
         write_stat_value(code, node, index, stats[index].variable)
         return
      }

      if let variable = stats[index].variable
      {
         code.operation("AddVar")
         code.word(variable_id(variable, node))
      }
      else
      {
         code.operation("Stat")
         code.byte(index)
      }

      write_operand(code, node.child("amount") ?? number(1, at: node))
   }

   /// Writes that a script reads a statistic: a copy of its variable, or the value the game keeps.
   private func write_stat_value(_ code: ScriptCode, _ node: ScriptNode, _ index: Int, _ variable: String?)
   {
      guard let variable else
      {
         code.operation("StatGet")
         code.byte(index)
         write_variable(code, node)
         return
      }

      code.operation("SetVar")
      write_variable(code, node)
      code.byte(machine.constant("kOpVar"))
      code.word(variable_id(variable, node))
   }

   private func write_name(_ code: ScriptCode, _ node: ScriptNode)
   {
      let slot = node.text("slot") ?? ""
      let bindings = placeholders?.bindings ?? []

      guard let index = bindings.firstIndex(where: { $0.name == slot && $0.kind == .name }) else
      {
         error("name: \(slot) is no name placeholder of the manifest", node)
         return
      }

      code.operation("Name")
      code.byte(index)
      code.byte(self.index(node, "source", "NameSource"))

      switch node.text("source")
      {
         case "text":
            write_text(code, operand(node, "text"))

         case "list":
            let list = node.text("list") ?? ""
            code.long(key(list, "name list", "list", node) { "name: \(list) is a \($0), not a list" })
            write_operands(code, node, "index")

         case "number":
            write_operands(code, node, "value")

         default:
            let own = machine.words("NameKind")
            let kind = node.text("kind") ?? ""

            guard let number = (own + (settings?.name_kinds ?? [])).firstIndex(of: kind) else
            {
               error("name: unknown name kind \(JsonText.repr(kind)) (the engine's \(own.joined(separator: ", ")), " +
                     "or the manifest's name_kinds)", node)
               return
            }

            code.byte(number)
            write_operands(code, node, "id")
            code.byte(node.child("count") != nil)
            write_operands(code, node, "count")
      }
   }
}
