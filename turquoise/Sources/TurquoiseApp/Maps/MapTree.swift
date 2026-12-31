import SwiftUI
import TurquoiseCore

/// The world's maps in their groups, with a filter. A right click offers new maps and groups, renaming, removing and
/// moving a map to another group; a map can also be dragged onto a group.
struct MapTree: View
{
   /// A row that can be chosen.
   private enum Row: Hashable
   {
      case map(String)
      case group([String])
   }

   @ObservedObject var model: StudioModel
   @State private var filter = ""
   @State private var collapsed: Set<[String]> = []

   /// The group chosen last, or nil while a map is.
   @State private var chosen_group: [String]?

   private var session: MapSession? { model.session }

   private var nodes: [MapNode]
   {
      return session.map { MapGroups.tree($0.world.file.data, map_names: $0.world.map_names) } ?? []
   }

   private var wanted: String { filter.trimmingCharacters(in: .whitespaces) }

   var body: some View
   {
      VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         Text("Maps").font(.headline)
         TextField("Filter maps", text: $filter).textFieldStyle(.roundedBorder)

         List(selection: selection)
         {
            ForEach(MapGroups.filtered(nodes, by: wanted), id: \.self) { rows(for: $0, in: []) }
         }
         .contextMenu { new_items(in: []) }
         .dropDestination(for: String.self) { names, _ in move(names, to: []) }

         HStack
         {
            Button("New map...") { add_map(in: target_group) }
               .help("A blank map, in the group chosen in the list")
            Button("New group...") { add_group(in: target_group) }
               .help("A map group, inside the group chosen in the list")
         }
         .disabled(session == nil)
      }
      .padding(Spacing.SMALL)
   }

   // -- rows ---------------------------------------------------------------------------------------------------------

   private func rows(for node: MapNode, in group: [String]) -> AnyView
   {
      // The type is erased because the rows contain themselves.
      guard let path = node.path else
      {
         return AnyView(Text(node.name)
            .tag(Row.map(node.name))
            .draggable(node.name)
            .contextMenu { new_items(in: group); Divider(); move_menu(node.name, from: group) })
      }

      return AnyView(DisclosureGroup(isExpanded: expansion(of: path))
      {
         ForEach(node.children, id: \.self) { rows(for: $0, in: path) }
      }
      label:
      {
         Label(node.name, systemImage: "folder")
            .tag(Row.group(path))
            .contextMenu { new_items(in: path); Divider(); group_items(path) }
            .dropDestination(for: String.self) { names, _ in move(names, to: path) }
      })
   }

   private func expansion(of path: [String]) -> Binding<Bool>
   {
      // While filtering, every group left is open.
      return Binding { !wanted.isEmpty || !collapsed.contains(path) }
             set:
             {
                if wanted.isEmpty
                {
                   collapsed.formSymmetricDifference($0 == collapsed.contains(path) ? [path] : [])
                }
             }
   }

   private var selection: Binding<Row?>
   {
      return Binding
      {
         chosen_group.map(Row.group) ?? session?.map_name.map(Row.map)
      }
      set:
      {
         switch $0
         {
            case .map(let name):
               chosen_group = nil

               if name != session?.map_name
               {
                  session?.select_map(name)
               }

            case .group(let path):
               chosen_group = path

            case nil:
               break
         }
      }
   }

   /// The group chosen, or the one the shown map is in (empty: the top level).
   private var target_group: [String]
   {
      return chosen_group ?? session?.map_name.flatMap { MapGroups.group(of: $0, in: nodes) } ?? []
   }

   // -- menus --------------------------------------------------------------------------------------------------------

   @ViewBuilder
   private func new_items(in group: [String]) -> some View
   {
      Button("New map...") { add_map(in: group) }
      Button("New group...") { add_group(in: group) }
   }

   @ViewBuilder
   private func group_items(_ path: [String]) -> some View
   {
      Button("Rename group...") { rename_group(path) }
      Button("Remove group (keeps its maps)")
      {
         chosen_group = nil
         session?.edit_groups("Remove group") { try MapGroups.remove($0, path: path) }
      }
   }

   private func move_menu(_ map: String, from current: [String]) -> some View
   {
      Menu("Move to")
      {
         ForEach(([[]] + MapGroups.paths(nodes)).filter { $0 != current }, id: \.self) { target in
            Button(target.isEmpty ? "No group" : target.joined(separator: " / ")) { _ = move([map], to: target) }
         }
      }
   }

   // -- actions ------------------------------------------------------------------------------------------------------

   private func move(_ names: [String], to path: [String]) -> Bool
   {
      // Text dragged in from elsewhere names no map.
      let maps = names.filter { session?.world.map_names.contains($0) == true }

      if !maps.isEmpty
      {
         session?.edit_groups("Move map") { world in
            try maps.forEach { try MapGroups.move_map(world, name: $0, to: path) }
         }
      }

      return !maps.isEmpty
   }

   private func add_map(in group: [String])
   {
      guard let session, let name = Dialogs.ask_name("New map", "Name") else
      {
         return
      }

      let offered = session.world.tileset_names
      let tilesets = offered.isEmpty ? [] : Dialogs.ask_names("New map", "Tilesets this map draws from:", offered,
                                                              ticked: Array(offered.prefix(1)))

      if let tilesets
      {
         chosen_group = nil
         session.add_map(name, tilesets: tilesets, group: group)
      }
   }

   private func add_group(in parent: [String])
   {
      if let session, let name = Dialogs.ask_name("New group", "Group name")
      {
         session.edit_groups("New group") { try MapGroups.add($0, parent: parent, name: name) }
      }
   }

   private func rename_group(_ path: [String])
   {
      if let session, let old = path.last, let name = Dialogs.ask_name("Rename group", "Group name", start: old),
         name != old
      {
         chosen_group = nil
         session.edit_groups("Rename group") { try MapGroups.rename($0, path: path, name: name) }
      }
   }
}
