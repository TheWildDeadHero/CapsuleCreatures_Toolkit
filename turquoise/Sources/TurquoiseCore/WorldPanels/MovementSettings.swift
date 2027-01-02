/// The settings a movement takes: a control each, and the settings they stand for.
enum MovementSettings
{
   private static let KEY = "movement_args"

   /// The settings that are on or off, in the order they are shown.
   private static let SWITCHES = [("watch_runner", "Turns to a running player in its sight"),
                                  ("clockwise", "Turns clockwise"),
                                  ("keep_facing", "Keeps a facing a script gives it")]
   private static let ALL = Direction.allCases.map(\.rawValue)
   private static let ANY_CLASS = "any cell it may enter"

   /// What single choices are when they are left out.
   private static let MIRRORED = Direction.up.rawValue
   private static let PACE = "walk"

   private static func takes(_ movement: String) -> Set<String> { ObjectCompiler.MOVEMENT_ARGUMENTS[movement] ?? [] }

   /// The settings a movement starts with: a circuit doesn't compile without its legs.
   static func initial(_ movement: String) -> Json
   {
      return takes(movement).contains("legs") ? .object(JsonObject([("legs", .strings(ALL))])) : .null
   }

   /// The controls for the settings an object's movement takes; `set` gets all of them, or null when all are the
   /// default.
   static func view(_ object: JsonObject, vehicles: [String], _ set: @escaping (Json) -> Void) -> [Node]
   {
      let takes = takes(ObjectEdits.value(object, "movement").words)
      let given = object.child(KEY) ?? JsonObject()

      /// Changes one setting; its default isn't stored.
      func change(_ key: String, _ value: Json, missing: Json)
      {
         let changed = given.shallow_copy()
         changed[key] = value

         if value == missing
         {
            changed.remove(key)
         }

         set(changed.count == 0 ? .null : .object(changed))
      }

      func choice(_ label: String, _ key: String, _ names: [String], missing: String) -> Node?
      {
         return takes.contains(key) ? .choice(label, names, given.text(key) ?? missing) {
            change(key, .string($0), missing: .string(missing))
         } : nil
      }

      var nodes: [Node?] = []

      if takes.contains("choices")
      {
         let listed = given["choices"].is_null ? ALL : given.texts("choices")
         let counts = [ObjectCompiler.TWO_CHOICES, ObjectCompiler.LEGS]

         nodes.append(.choice("Choose from", counts.map(String.init), String(listed.count)) {
            let count = Int($0) ?? ObjectCompiler.LEGS
            change("choices", .strings((listed + ALL.dropFirst(listed.count)).prefix(count)), missing: .strings(ALL))
         }.with(tip: "A turn draws one of 2 or 4 directions (4 may repeat one, to make it more likely)"))

         nodes.append(directions("Choice", listed) { change("choices", .strings($0), missing: .strings(ALL)) })
      }

      if takes.contains("legs")
      {
         let listed = given["legs"].is_null ? ALL : given.texts("legs")
         nodes.append(directions("Leg", listed) { change("legs", .strings($0), missing: .null) })
      }

      nodes.append(choice("Delays", "delays", ObjectCompiler.DELAYS, missing: ObjectCompiler.DELAYS[0])?
         .with(tip: "medium: 32 to 128 frames between turns; short: 32 to 80"))
      nodes.append(choice("Mirrors a player facing", "facing", ALL, missing: MIRRORED)?
         .with(tip: "The player's moves are turned by the angle from the player's facing at the start to this one"))
      nodes.append(choice("Keeps to", "keep_to", [ANY_CLASS] + vehicles, missing: ANY_CLASS)?
         .with(tip: "The movement mode whose terrain it keeps to"))
      nodes.append(choice("Pace", "pace", ObjectCompiler.PACES, missing: PACE))

      nodes += SWITCHES.filter { takes.contains($0.0) }.map { key, label in
         .check(label, given[key] == true) { change(key, .bool($0), missing: false) }
      }

      return nodes.compactMap { $0 }
   }

   /// A choice for each direction of a list.
   private static func directions(_ label: String, _ listed: [String], _ set: @escaping ([String]) -> Void) -> Node
   {
      return .row(listed.enumerated().map { index, name in
         .choice("\(label) \(index + 1)", ALL, name) {
            var changed = listed
            changed[index] = $0
            set(changed)
         }
      })
   }
}
