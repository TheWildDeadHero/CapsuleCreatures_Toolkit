import TurquoiseCore

/// Runs the map editor's actions from JSON: {"action": NAME, ...}. Each one is what a click in the editor does, so a
/// script and a user get the same files.
enum MapActions
{
   /// Runs one action.
   static func run(_ session: MapSession, _ action: JsonObject) throws
   {
      let number = { (key: String, missing: Int) in action.integer(key) ?? missing }

      switch try text(action, "action")
      {
         case "apply":
            session.select_layer(action.integer("layer"))
            session.select_tool(try tool(action))
            try choose_paint(session, action)
            session.apply(try cells(action))

         case "paint_border":
            session.select_layer(number("layer", 0))
            session.select_tool(try tool(action))
            session.paint_border(try cells(action))

         case "resize_border":
            session.resize_border(w: number("w", 1), h: number("h", 1))

         case "add_layer":
            session.add_layer(bg: number("bg", 0))

         case "remove_layer":
            session.select_layer(number("layer", 0))
            session.remove_layer()

         case "set_layer":
            session.select_layer(number("layer", 0))
            session.set_layer(bg: number("bg", 0), priority: number("priority", 0),
                              purpose: try text(action, "purpose"))

         case "set_tilesets":
            session.set_tilesets(action.texts("tilesets"))

         case "set_uses_all":
            session.set_uses_all(action["all"].flag == true)

         case "set_backdrop":
            session.set_backdrop(try text(action, "color"))

         case "trim":
            session.trim()

         case "undo":
            session.undo()

         case "redo":
            session.redo()

         case let unknown:
            throw DocumentError("unknown action \(JsonText.repr(unknown))")
      }
   }

   /// Chooses the stamp and the attribute an "apply" names.
   private static func choose_paint(_ session: MapSession, _ action: JsonObject) throws
   {
      if let rows = action.array("stamp")
      {
         session.select_stamp(Stamp(rows: rows.arrays.map { $0.items.map(\.text) }))
      }

      if let name = action.text("field")
      {
         guard let field = AttributeField(rawValue: name) else
         {
            throw DocumentError("unknown attribute \(JsonText.repr(name))")
         }

         session.select_field(field)
         session.select_value(action.integer("value") ?? 0)
         session.select_behavior(action.text("behavior"))
      }
   }

   private static func text(_ action: JsonObject, _ key: String) throws -> String
   {
      guard let found = action.text(key) else
      {
         throw DocumentError("\(action.text("action") ?? "an action") needs \(JsonText.repr(key))")
      }

      return found
   }

   private static func tool(_ action: JsonObject) throws -> MapTool
   {
      let name = try text(action, "tool")

      guard let tool = MapTool(rawValue: name) else
      {
         throw DocumentError("unknown tool \(JsonText.repr(name))")
      }

      return tool
   }

   private static func cells(_ action: JsonObject) throws -> [Cell]
   {
      return try (action.array("cells")?.items ?? []).map { value in
         guard let pair = value.array?.integers, pair.count == 2 else
         {
            throw DocumentError("cells are [x, y]")
         }

         return Cell(pair[0], pair[1])
      }
   }
}
