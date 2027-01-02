/// Turns the buttons below and beside a list into the list's actions.
enum ListActions
{
   /// Gives every list in a node the buttons that belong to it, and lets go of rows that are empty then.
   static func attach(_ node: Node) -> Node
   {
      let inner = node.with_children(attach)

      switch inner.kind
      {
         case .row(let items):
            return beside(inner, items)

         case .column(let items):
            return below(inner, items)

         default:
            return inner
      }
   }

   /// A list whose buttons are in a column beside it.
   private static func beside(_ row: Node, _ items: [Node]) -> Node
   {
      guard items.filter(\.is_list).count == 1 else
      {
         return row
      }

      var actions: [ListAction] = []
      let left = items.map { item -> Node in
         guard case .column(let buttons) = item.kind, buttons.allSatisfy(\.is_button) else
         {
            return item
         }

         return item.holding(.column(take(buttons, &actions, has_fields: false)))
      }
      return actions.isEmpty ? row : row.holding(.row(left.filter { !$0.is_empty }.map { $0.adding(actions) }))
   }

   /// The buttons below each list, as far as nothing but remarks is between them.
   private static func below(_ column: Node, _ given: [Node]) -> Node
   {
      var items = given
      var list: Int?
      var is_changed = false

      for (index, item) in given.enumerated()
      {
         if item.holds_list
         {
            list = index
            continue
         }

         let parts = item.row_parts ?? [item]
         let is_bar = item.row_parts != nil || item.is_button

         // A text in front of buttons tells what else they are for.
         if let above = list, is_bar, parts.contains(where: \.is_button), !parts[0].is_label
         {
            var actions: [ListAction] = []
            let is_mixed = !parts.allSatisfy(\.is_button)
            let left = take(parts, &actions, has_fields: is_mixed)

            if !actions.isEmpty
            {
               is_changed = true
               items[above] = items[above].adding(actions)
               items[index] = item.holding(.row(left))
            }

            // The fields beside buttons make something of their own; what follows belongs to it.
            list = is_mixed ? nil : above
         }
         else if !item.is_label, !item.is_button
         {
            list = nil
         }
      }

      return is_changed ? column.holding(.column(items.filter { !$0.is_empty })) : column
   }

   /// Takes the buttons that change a list's entries.
   /// - Parameter has_fields: whether fields are beside them: what is added is then made of the fields' values, so the
   ///   button that adds stays there.
   /// - Returns: what is left.
   private static func take(_ parts: [Node], _ actions: inout [ListAction], has_fields: Bool) -> [Node]
   {
      return parts.filter { part in
         guard case .button(let button) = part.kind, let role = ActionRole.of(button.label),
               !has_fields || (role != .add && role != .duplicate) else
         {
            return true
         }

         actions.append(ListAction(role: role, label: button.label, tip: part.tip, is_enabled: part.is_enabled,
                                   click: button.click))
         return false
      }
   }
}

extension Node
{
   fileprivate var is_button: Bool { if case .button = kind { return true } else { return false } }

   fileprivate var is_label: Bool { if case .label = kind { return true } else { return false } }

   fileprivate var is_list: Bool
   {
      switch kind
      {
         case .list, .table: return true
         default: return false
      }
   }

   /// Whether it is a row or column with nothing in it.
   fileprivate var is_empty: Bool
   {
      switch kind
      {
         case .row(let items), .column(let items): return items.isEmpty
         default: return false
      }
   }

   private var is_group: Bool
   {
      switch kind
      {
         case .row, .column, .split, .scroll, .group, .tabs, .embedded: return true
         default: return false
      }
   }

   /// What a row has, with the parts of rows of buttons inside it; nil for what is no row.
   fileprivate var row_parts: [Node]?
   {
      guard case .row(let items) = kind, !items.isEmpty else
      {
         return nil
      }

      return items.flatMap { item -> [Node] in
         if case .row(let inner) = item.kind, inner.allSatisfy(\.is_button)
         {
            return inner
         }

         return [item]
      }
   }

   /// Whether buttons below it are for a list: itself, or the only list inside.
   fileprivate var holds_list: Bool
   {
      switch kind
      {
         case .list, .table:
            return true

         case .split(_, let panes):
            return panes.first?.holds_list == true

         case .column(let items), .row(let items):
            return items.filter { $0.is_list || $0.is_group }.count == 1 && items.contains(where: \.is_list)

         default:
            return false
      }
   }

   /// The node with more actions for the list that `holds_list` finds.
   fileprivate func adding(_ actions: [ListAction]) -> Node
   {
      switch kind
      {
         case .list(var list):
            list.actions += actions
            return holding(.list(list))

         case .table(var table):
            table.actions += actions
            return holding(.table(table))

         case .split(let is_horizontal, let panes):
            return holding(.split(is_horizontal: is_horizontal,
                                  [panes[0].adding(actions)] + panes.dropFirst()))

         case .column, .row:
            return holds_list ? with_children { $0.is_list ? $0.adding(actions) : $0 } : self

         default:
            return self
      }
   }
}
