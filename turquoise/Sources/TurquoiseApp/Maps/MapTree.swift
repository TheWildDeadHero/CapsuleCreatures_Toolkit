import SwiftUI
import TurquoiseCore

/// The world's maps in their groups, with a filter. A right click offers new maps and groups, renaming, removing and
/// moving a map to another group; a map can also be dragged onto a group. A world with a worlds tree lists its maps
/// by it instead, and a map moves to the subregion it is dropped on.
struct MapTree: View
{
   /// A row that can be chosen.
   private enum Row: Hashable
   {
      case map(String)
      case group([String])
      case level(TreeLevel.Kind, String)
   }

   /// What keeps a branch folded: the names of the groups or levels down to it.
   private typealias Branch = [String]

   @ObservedObject var model: StudioModel
   @State private var filter = ""
   @State private var collapsed: Set<Branch> = []

   /// The group chosen last, or nil while a map is.
   @State private var chosen_group: [String]?

   /// The level of the worlds tree chosen last, or nil while a map is.
   @State private var chosen_level: Row?

   private var session: MapSession? { model.session }

   /// Whether the maps are listed by the worlds tree.
   private var is_by_level: Bool { session.map { RegionEdits.has_tree($0.world.file.data) } ?? false }

   private var nodes: [MapNode]
   {
      return session.map { session in
         let (world, names) = (session.world.file.data, session.world.map_names)
         return is_by_level ? RegionEdits.tree(world, map_names: names) : MapGroups.tree(world, map_names: names)
      } ?? []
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
            ForEach(MapGroups.filtered(nodes, by: wanted), id: \.self) { rows(for: $0, in: [], branch: []) }
         }
         .lineLimit(1)
         .contextMenu { new_items(in: []) }
         .dropDestination(for: String.self) { names, _ in !is_by_level && move(names, to: []) }

         HStack
         {
            Button("New map...") { add_map(in: target_group) }
               .help(is_by_level ? "A blank map, in the subregion chosen in the list or with the start map"
                                 : "A blank map, in the group chosen in the list")
            Button("New group...") { add_group(in: target_group) }
               .help("A map group, inside the group chosen in the list")
               .disabled(is_by_level)
         }
         .disabled(session == nil)
      }
      .padding(Spacing.SMALL)
   }

   // -- rows ---------------------------------------------------------------------------------------------------------

   private func rows(for node: MapNode, in group: [String], branch: Branch) -> AnyView
   {
      // The type is erased because the rows contain themselves.
      if let kind = node.level
      {
         return AnyView(level_rows(node, kind, branch + [node.name]))
      }

      guard let path = node.path else
      {
         return AnyView(Text(node.name)
            .tag(Row.map(node.name))
            .draggable(node.name)
            .contextMenu { new_items(in: group); Divider(); move_menu(node.name, from: group) })
      }

      return AnyView(DisclosureGroup(isExpanded: expansion(of: path))
      {
         ForEach(node.children, id: \.self) { rows(for: $0, in: path, branch: path) }
      }
      label:
      {
         branch_label(node.name)
            .tag(Row.group(path))
            .contextMenu { new_items(in: path); Divider(); group_items(path) }
            .dropDestination(for: String.self) { names, _ in move(names, to: path) }
      })
   }

   /// A level of the worlds tree with what is in it. Maps are dropped on a subregion only.
   @ViewBuilder
   private func level_rows(_ node: MapNode, _ kind: TreeLevel.Kind, _ branch: Branch) -> some View
   {
      let label = branch_label("\(node.name) (\(kind.rawValue))").tag(Row.level(kind, node.name))

      DisclosureGroup(isExpanded: expansion(of: branch))
      {
         ForEach(node.children, id: \.self) { rows(for: $0, in: [], branch: branch) }
      }
      label:
      {
         if kind == .subregion
         {
            label
               .contextMenu { Button("New map...") { add_map(in: [], subregion: node.name) } }
               .dropDestination(for: String.self) { names, _ in move(names, to_subregion: node.name) }
         }
         else
         {
            label
         }
      }
   }

   /// The name of a branch, in one line: the list would offer it less than the width there is.
   private func branch_label(_ name: String) -> some View
   {
      return Label(name, systemImage: "folder").fixedSize()
   }

   private func expansion(of path: Branch) -> Binding<Bool>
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
         chosen_level ?? chosen_group.map(Row.group) ?? session?.map_name.map(Row.map)
      }
      set:
      {
         switch $0
         {
            case .map(let name):
               (chosen_group, chosen_level) = (nil, nil)

               if name != session?.map_name
               {
                  session?.select_map(name)
               }

            case .group(let path):
               (chosen_group, chosen_level) = (path, nil)

            case .level:
               (chosen_group, chosen_level) = (nil, $0)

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
      Button("New group...") { add_group(in: group) }.disabled(is_by_level)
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
         if is_by_level, let world = session?.world.file.data
         {
            let subregion = RegionEdits.subregion(world, of: map)

            ForEach(RegionEdits.names(world, .subregion).filter { $0 != subregion }, id: \.self) { target in
               Button(target) { _ = move([map], to_subregion: target) }
            }
         }
         else
         {
            ForEach(([[]] + MapGroups.paths(nodes)).filter { $0 != current }, id: \.self) { target in
               Button(target.isEmpty ? "No group" : target.joined(separator: " / ")) { _ = move([map], to: target) }
            }
         }
      }
   }

   // -- actions ------------------------------------------------------------------------------------------------------

   private func move(_ names: [String], to path: [String]) -> Bool
   {
      return move(names) { try MapGroups.move_map($0, name: $1, to: path) }
   }

   private func move(_ names: [String], to_subregion subregion: String) -> Bool
   {
      return move(names) { try RegionEdits.move($0, map: $1, to: subregion) }
   }

   private func move(_ names: [String], _ change: (JsonObject, String) throws -> Void) -> Bool
   {
      // Text dragged in from elsewhere names no map.
      let maps = names.filter { session?.world.map_names.contains($0) == true }

      if !maps.isEmpty
      {
         session?.edit_groups("Move map") { world in try maps.forEach { try change(world, $0) } }
      }

      return !maps.isEmpty
   }

   /// - Parameter subregion: where it goes in the worlds tree; nil: into the subregion chosen, or with the start map.
   private func add_map(in group: [String], subregion: String? = nil)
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
         var chosen: String?

         if case .level(.subregion, let name)? = chosen_level
         {
            chosen = name
         }

         (chosen_group, chosen_level) = (nil, nil)
         session.add_map(name, tilesets: tilesets, group: group, subregion: subregion ?? chosen)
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
