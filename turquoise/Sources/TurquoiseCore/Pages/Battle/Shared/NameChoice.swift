/// A drop-down list for a name of the battle data, which may be one that doesn't exist, or none.
enum NameChoice
{
   /// The entry that stands for no name.
   static let NONE = "(none)"

   /// The list; a current name that isn't among the names is shown too, so that damaged data stays visible.
   /// - Parameter is_optional: Whether no name can be picked; `select` then gets nil.
   static func node(_ label: String, _ names: [String], _ current: Json, is_optional: Bool = false,
                    _ select: @escaping (String?) -> Void) -> Node
   {
      let given = current.is_null ? nil : current.words
      let options = (is_optional ? [NONE] : []) + names
      let chosen = given ?? (is_optional ? NONE : nil)
      let shown = chosen.map { options.contains($0) ? options : options + [$0] } ?? options

      return .choice(label, shown, chosen) { name in select(is_optional && name == NONE ? nil : name) }
   }

   static func node(_ label: String, _ names: [String], _ current: String?, is_optional: Bool = false,
                    _ select: @escaping (String?) -> Void) -> Node
   {
      return node(label, names, .optional(current), is_optional: is_optional, select)
   }
}
