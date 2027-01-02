/// Turns the text box styles older studios kept among a manifest's editor data into assets.
enum TextBoxMigration
{
   /// A style that became an asset.
   struct Moved
   {
      let name: String
      let key: String

      /// The settings the engine has no place for.
      let dropped: [String]
   }

   private static let EDITOR = "editor"
   private static let STYLES = "text_boxes"
   private static let NO_NAME = "STYLE"
   private static let ARROW = "arrow"

   /// The old styles.
   static func styles(_ project: AssetProject) -> [JsonObject]
   {
      return project.data.child(EDITOR)?.array(STYLES)?.objects ?? []
   }

   /// The key an old style's name becomes.
   private static func key(_ name: String) -> String
   {
      let parts = name.split { !($0.isASCII && ($0.isLetter || $0.isNumber)) }
      let shown = parts.joined(separator: "_").uppercased()
      return TextBoxStyles.KEY_PREFIX + (shown.isEmpty ? NO_NAME : shown)
   }

   /// Makes every old style an asset and takes the old list away. Run it inside an edit.
   static func run(_ project: AssetProject) -> [Moved]
   {
      let moved = styles(project).map { old -> Moved in
         let name = old.get("name", missing: "style").words
         let wanted = key(name)
         var (key, number) = (wanted, 1)

         while project.find(key) != nil
         {
            number += 1
            key = "\(wanted)_\(number)"
         }

         let asset = JsonObject([("key", .string(key)), ("kind", .string(AssetCompiler.Kind.TEXT_BOX))])

         if old["font"].is_truthy
         {
            asset["font"] = old["font"]
         }

         let dropped = [.window, .frame].flatMap { move($0, from: old, to: asset) }

         if let preview = old.child("preview")
         {
            asset[EDITOR] = .object(JsonObject([("preview", .object(preview.copy()))]))
         }

         project.data.array_or_new("assets").items.append(.object(asset))
         return Moved(name: name, key: key, dropped: dropped)
      }

      if let editor = project.data.child(EDITOR)
      {
         editor.remove(STYLES)

         if editor.count == 0
         {
            project.data.remove(EDITOR)
         }
      }

      return moved
   }

   private static func move(_ group: TextBoxField.Group, from old: JsonObject, to asset: JsonObject) -> [String]
   {
      let part = JsonObject()
      var dropped: [String] = []

      for (key, value) in old.child(group.rawValue)?.entries ?? JsonObject().entries
      {
         if key == ARROW, value.integer == TextFormat.END
         {
            // The end code stood for no arrow.
            continue
         }

         let field = TextBoxField.find(group, key)

         if let field, field.words.isEmpty, AssetValues.strict(value, field.range) != nil
         {
            part[key] = value
         }
         else
         {
            dropped.append("\(group.rawValue).\(key)")
         }
      }

      if part.count > 0
      {
         asset[group.rawValue] = .object(part)
      }

      return dropped
   }
}
