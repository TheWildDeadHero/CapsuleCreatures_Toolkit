/// What a button does to the list it belongs to.
public enum ActionRole
{
   case add, duplicate, rename, remove, up, down

   /// Ends the text of a button that asks something first.
   private static let MORE = ["...", "…"]

   private static let TEXTS: [String: ActionRole] = [
      "New": .add, "Add": .add, "+": .add, "Copy": .duplicate, "Duplicate": .duplicate, "Rename": .rename,
      "Delete": .remove, "Remove": .remove, "-": .remove, "Up": .up, "Down": .down]

   /// First words of texts that also name what is added or taken away.
   private static let VERBS: [(text: String, role: ActionRole)] = [
      ("Add ", .add), ("New ", .add), ("Duplicate ", .duplicate), ("Rename ", .rename), ("Remove ", .remove),
      ("Delete ", .remove)]

   /// What a button with a text does, or nil when it does something else.
   static func of(_ label: String) -> ActionRole?
   {
      let plain = MORE.first(where: label.hasSuffix).map { String(label.dropLast($0.count)) } ?? label
      return TEXTS[plain] ?? VERBS.first { label.hasPrefix($0.text) }?.role
   }
}
