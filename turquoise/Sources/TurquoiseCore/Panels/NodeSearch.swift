/// Finds controls in a panel's view, so tests and scripts can use a panel as a user does.
extension Node
{
   /// Every node of the tree, this one included, in reading order.
   public var all: [Node] { [self] + children.flatMap(\.all) }

   /// The text that names the control, or nil.
   public var label: String?
   {
      switch kind
      {
         case .label(let text, _), .group(let text, _), .menu_button(let text, _):
            return text

         case .button(let button):
            return button.label

         case .text_field(let field):
            return field.label

         case .number_field(let field), .slider(let field):
            return field.label

         case .choice(let choice):
            return choice.label

         case .check(let check):
            return check.label

         default:
            return nil
      }
   }

   /// Clicks a button.
   public func press(_ label: String) throws
   {
      try use(label) { if case .button(let button) = $0 { return button.click } else { return nil } }()
   }

   /// Enters a text.
   public func enter(_ label: String, _ text: String) throws
   {
      try use(label) { if case .text_field(let field) = $0 { return field.commit } else { return nil } }(text)
   }

   /// Enters a number.
   public func enter(_ label: String, _ number: Int) throws
   {
      try use(label) { if case .number_field(let field) = $0 { return field.commit } else { return nil } }(number)
   }

   /// Moves a slider.
   public func slide(_ label: String, _ number: Int) throws
   {
      try use(label) { if case .slider(let field) = $0 { return field.commit } else { return nil } }(number)
   }

   /// Ticks a check box or clears it.
   public func tick(_ label: String, _ value: Bool) throws
   {
      try use(label) { if case .check(let check) = $0 { return check.set } else { return nil } }(value)
   }

   /// Picks an option of a drop-down list.
   public func pick(_ label: String, _ option: String) throws
   {
      let choice: Choice = try use(label) { if case .choice(let choice) = $0 { return choice } else { return nil } }

      guard let index = choice.options.firstIndex(of: option) else
      {
         throw DocumentError("\(label) has no option \(option)")
      }

      choice.select(index)
   }

   /// The list with a key.
   public func list(_ key: String) throws -> EntryList
   {
      return try use(key) { if case .list(let list) = $0 { return list } else { return nil } }
   }

   /// The table with a key.
   public func table(_ key: String) throws -> DataTable
   {
      return try use(key) { if case .table(let table) = $0 { return table } else { return nil } }
   }

   /// The source editor with a key.
   public func code(_ key: String) throws -> CodeField
   {
      return try use(key) { if case .code(let code) = $0 { return code } else { return nil } }
   }

   /// The log with a key.
   public func log(_ key: String) throws -> OutputLog
   {
      return try use(key) { if case .log(let log) = $0 { return log } else { return nil } }
   }

   /// The picture with a key.
   public func picture(_ key: String) throws -> PixelPicture
   {
      return try use(key) { if case .picture(let picture) = $0 { return picture } else { return nil } }
   }

   /// The gallery with a key.
   public func gallery(_ key: String) throws -> Gallery
   {
      return try use(key) { if case .gallery(let gallery) = $0 { return gallery } else { return nil } }
   }

   /// Chooses a tab by its id.
   public func show_tab(_ id: String) throws
   {
      for case .tabs(let tabs) in all.map(\.kind) where tabs.tabs.contains(where: { $0.id == id })
      {
         return tabs.select(id)
      }

      throw DocumentError("no tab \(id) is shown")
   }

   /// What a control that takes input offers. Throws when it is missing or disabled, as a user could not use it.
   private func use<Part>(_ name: String, _ part: (NodeKind) -> Part?) throws -> Part
   {
      for node in all where node.key == name || node.label == name
      {
         guard let found = part(node.kind) else
         {
            continue
         }

         guard node.is_enabled else
         {
            throw DocumentError("\(name) is disabled")
         }

         return found
      }

      throw DocumentError("no control \(name) is shown")
   }
}
