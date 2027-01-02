/// Files with affine animations: lists of commands that scale and turn a sprite, frame by frame.
enum AffineAnimations
{
   static let SCHEMA = "capsule.affine-anims/1"
   static let SUFFIX = ".affine.json"
   static let NEW_NAME = "anim"

   private static let LETTERS = Set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_")
   private static let DIGITS = Set("0123456789")

   // -- the examples a new file has ----------------------------------------------------------------------------------

   private static let SPIN = 4
   private static let PULSE = (scale: 16, frames: 8, repeats: 3)
   private static let SQUASH = (scale: 8, frames: 12)

   private static func frame(_ x: Int, _ y: Int, _ rotation: Int = 0, _ duration: Int = 0) -> Json
   {
      return ["op": "frame", "x_scale": .int(x), "y_scale": .int(y), "rotation": .int(rotation),
              "duration": .int(duration)]
   }

   /// What a new file holds: a turn, a pulse and a squash.
   static func sample(_ numbers: AffineNumbers) -> JsonObject
   {
      let start = frame(numbers.scale_one, numbers.scale_one)
      let (pulse, squash) = (PULSE, SQUASH)

      return JsonObject([("schema", .string(SCHEMA)), ("anims", [
         ["name": "spin", "cmds": [frame(0, 0, SPIN, 1), ["op": "jump", "target": 0]]],
         ["name": "pulse", "cmds": [start, ["op": "loop", "count": 0],
                                    frame(pulse.scale, pulse.scale, 0, pulse.frames),
                                    frame(-pulse.scale, -pulse.scale, 0, pulse.frames),
                                    ["op": "loop", "count": .int(pulse.repeats)], ["op": "end"]]],
         ["name": "squash", "cmds": [start, frame(-squash.scale, squash.scale, 0, squash.frames),
                                     frame(squash.scale, -squash.scale, 0, squash.frames),
                                     ["op": "jump", "target": 1]]],
      ])])
   }

   // -- checks -------------------------------------------------------------------------------------------------------

   private static func is_name(_ text: String) -> Bool
   {
      return text.first.map(LETTERS.contains) == true && text.allSatisfy { LETTERS.contains($0) || DIGITS.contains($0) }
   }

   /// Everything wrong with a file's data.
   static func problems(_ data: JsonObject, _ numbers: AffineNumbers) -> [String]
   {
      var found: [String] = []

      if data.text("schema") != SCHEMA
      {
         found.append("schema is \(JsonText.repr(data["schema"])), not \(JsonText.repr(SCHEMA))")
      }

      guard let animations = data.array("anims") else
      {
         return found + ["'anims' is not a list"]
      }

      var names: Set<String> = []

      for (i, animation) in animations.items.enumerated()
      {
         let name = animation.object?["name"] ?? .null

         if name.text.map(is_name) != true
         {
            found.append("animation \(i): name \(JsonText.repr(name)) is not an identifier")
         }
         else if names.contains(name.words)
         {
            found.append("animation \(i): name \(JsonText.repr(name)) is used twice")
         }

         names.insert(name.words)
         found += problems(name.words, animation.object?.array("cmds")?.items ?? [], numbers)
      }

      return found
   }

   private static func problems(_ name: String, _ commands: [Json], _ numbers: AffineNumbers) -> [String]
   {
      guard let last = commands.last else
      {
         return ["\(name): no commands"]
      }

      var found = commands.enumerated().compactMap { i, entry -> String? in
         do
         {
            let command = try AffineCommand(entry, numbers)
            return command.a == numbers.jump && command.b >= commands.count
               ? "\(name) command \(i): jump to \((entry.object?["target"] ?? .null).words), past the last command"
                  : nil
         }
         catch
         {
            return "\(name) command \(i): \(words(for: error))"
         }
      }

      let op = last.object?["op"] ?? .null

      if op != "end" && op != "jump"
      {
         found.append("\(name): the last command is \(JsonText.repr(op)): an animation ends with end or jump")
      }

      return found
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   /// The animations of a file, as far as they can be read.
   static func names(_ data: JsonObject) -> [String]
   {
      return (data.array("anims")?.items ?? []).map { ($0.object?["name"] ?? "").words }
   }

   private static func animation(_ data: JsonObject, _ index: Int) throws -> JsonObject
   {
      guard let animations = data.array("anims"), animations.items.indices.contains(index),
            let found = animations.items[index].object else
      {
         throw DocumentError("there is no animation \(index)")
      }

      return found
   }

   /// The commands of an animation.
   static func commands(_ data: JsonObject, _ index: Int) -> [Json]
   {
      return (try? animation(data, index))?.array("cmds")?.items ?? []
   }

   /// A name for a new animation that none has yet.
   static func free_name(_ data: JsonObject) -> String
   {
      let taken = Set(names(data))
      var name = NEW_NAME
      var number = 1

      while taken.contains(name)
      {
         number += 1
         name = "\(NEW_NAME)\(number)"
      }

      return name
   }

   private static func check_new(_ name: String, _ data: JsonObject) throws
   {
      if names(data).contains(name)
      {
         throw DocumentError("an animation is called \(JsonText.repr(name)) already")
      }
   }

   /// Puts a new animation at a place; it only ends.
   static func add(_ data: JsonObject, _ name: String, at index: Int) throws
   {
      try check_new(name, data)
      data.array_or_new("anims").items.insert(["name": .string(name), "cmds": [.object(AffineCommand.Kind.end.fresh)]],
                                              at: index)
   }

   static func remove(_ data: JsonObject, _ index: Int) throws
   {
      _ = try animation(data, index)
      data.array("anims")?.items.remove(at: index)
   }

   static func rename(_ data: JsonObject, _ index: Int, _ name: String) throws
   {
      try check_new(name, data)
      try animation(data, index)["name"] = .string(name)
   }

   static func add_command(_ data: JsonObject, _ index: Int, _ kind: AffineCommand.Kind, at row: Int) throws
   {
      try animation(data, index).array_or_new("cmds").items.insert(.object(kind.fresh), at: row)
   }

   static func remove_command(_ data: JsonObject, _ index: Int, _ row: Int) throws
   {
      try animation(data, index).array("cmds")?.items.remove(at: row)
   }

   static func swap_commands(_ data: JsonObject, _ index: Int, _ row: Int, _ other: Int) throws
   {
      try animation(data, index).array("cmds")?.items.swapAt(row, other)
   }

   /// Makes a command another one; its fields start again.
   static func set_kind(_ data: JsonObject, _ index: Int, _ row: Int, _ kind: AffineCommand.Kind) throws
   {
      try animation(data, index).array("cmds")?.items[row] = .object(kind.fresh)
   }

   /// Sets a field of a command; a number it can't hold is refused.
   static func set_field(_ data: JsonObject, _ index: Int, _ row: Int, _ key: String, _ value: Int,
                         _ numbers: AffineNumbers) throws
   {
      if let command = try animation(data, index).array("cmds")?.items[row].object
      {
         command[key] = .int(value)
         _ = try AffineCommand(.object(command), numbers)
      }
   }
}
