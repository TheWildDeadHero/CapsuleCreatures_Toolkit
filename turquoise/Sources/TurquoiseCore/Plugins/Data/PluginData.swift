/// The data plugins keep on a game's records: which records there are, what is on them, and changes to it. Plugins
/// declare it in Python; reading, checking it by its fields and changing it is done here.
final class PluginData
{
   /// A change: data on a record, or null to remove it.
   typealias Change = (point: AttachPoint, name: String, block: Json)

   /// The game's project manifest.
   let manifest: String
   let connectors: [PluginRegistry.Connector]
   private let store: PluginStore

   init(_ manifest: String, _ connectors: [PluginRegistry.Connector], _ store: PluginStore)
   {
      self.manifest = Files.real_path(manifest)
      self.connectors = connectors
      self.store = store
   }

   func connector(_ id: String) throws -> PluginRegistry.Connector
   {
      guard let found = connectors.first(where: { $0.id == id }) else
      {
         let known = connectors.isEmpty ? "none" : connectors.map(\.id).joined(separator: ", ")
         throw DocumentError("the game has no plugin \(JsonText.repr(id)) with a connector (it has: \(known))")
      }

      return found
   }

   // -- records ------------------------------------------------------------------------------------------------------

   func targets(_ point: AttachPoint) throws -> [BlockTarget] { try point.targets(manifest, read: store.read) }

   func target(_ point: AttachPoint, _ name: String) throws -> BlockTarget
   {
      return try point.find(name, manifest, read: store.read)
   }

   /// The document a record is in.
   func document(_ target: BlockTarget) throws -> Document { try store.document(target.path) }

   /// A plugin's data on a record as it is written, or null.
   func get(_ plugin: String, _ point: AttachPoint, _ name: String) throws -> Json
   {
      let target = try target(point, name)
      return try target.get(store.read(target.path), plugin)
   }

   /// The records of a kind with a plugin's data.
   func records(_ plugin: String, _ point: AttachPoint) throws -> [String]
   {
      return try targets(point).flatMap { target -> [String] in
         let data = try store.read(target.path)

         if point == .cell
         {
            return BlockTarget.cells(data, plugin).map { "\(target.name)@\($0.x),\($0.y)" }
         }

         return try target.get(data, plugin).is_null ? [] : [target.name]
      }
   }

   /// The records a reference may name that are read here; nil: only the engine knows all of the battle data's.
   func names(_ kind: String) throws -> [String]?
   {
      switch kind
      {
         case AttachPoint.asset.rawValue:
            return try targets(.asset).map(\.name)

         case AttachPoint.map.rawValue:
            return try targets(.map).map(\.name)

         default:
            return nil
      }
   }

   /// What is wrong with data by its fields alone.
   func problems(_ plugin: String, _ point: AttachPoint, _ block: Json) throws -> [String]
   {
      return try connector(plugin).field(point).check(block, "\(point.rawValue) \(plugin)")
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   /// Sets a plugin's data on a record, or removes it with null, as one step.
   /// - Returns: the document that changed.
   @discardableResult
   func set(_ plugin: String, _ point: AttachPoint, _ name: String, _ block: Json) throws -> Document
   {
      let connector = try connector(plugin)
      _ = try connector.field(point)
      let target = try target(point, name)
      let document = try document(target)
      let title = connector.title.isEmpty ? plugin : connector.title
      try document.edit("\(block.is_null ? "Remove" : "Set") \(title) on \(point.rawValue) \(name)")
      {
         try target.set(document.data, plugin, block.copy())
      }
      return document
   }

   /// Several changes as one step, over all the files they are in.
   /// - Returns: the documents that changed, one for each changed record.
   @discardableResult
   func apply(_ plugin: String, _ changes: [Change], _ label: String) throws -> [Document]
   {
      let connector = try connector(plugin)
      let planned = try changes.map { change in
         _ = try connector.field(change.point)
         return (target: try target(change.point, change.name), block: change.block)
      }
      var changed: [Document] = []
      try EditGroup.run(label)
      {
         for (target, block) in planned
         {
            let document = try document(target)

            if try target.get(document.data, plugin) != block
            {
               try document.edit(label) { try target.set(document.data, plugin, block.copy()) }
               changed.append(document)
            }
         }
      }
      return changed
   }

   // -- renames ------------------------------------------------------------------------------------------------------

   /// The kinds of the battle data's lists and what references call their entries.
   static let BATTLE_KINDS = ["species": "species", "moves": "move", "items": "item", "parties": "party",
                              "presenters": "presenter"]

   /// Finds plugins' data that names a record, and renames it there. Inside the step of the record's own rename the
   /// changes join it.
   /// - Parameter kind: what references call the record, such as "species".
   /// - Parameter new: its new name; nil only looks.
   /// - Returns: the places.
   @discardableResult
   func follow_rename(_ kind: String, _ old: String, to new: String?, _ label: String) throws -> [String]
   {
      var found: [String] = []

      for connector in connectors
      {
         for (point, field) in connector.points
         {
            let paths = field.references(to: kind)

            for name in paths.isEmpty ? [] : try records(connector.id, point)
            {
               let target = try target(point, name)
               let changed = try target.get(store.read(target.path), connector.id).copy()
               let hits = paths.filter { PluginData.replace(changed, $0[...], old, new) > 0 }
               found += hits.map { "\(connector.id) \(point.rawValue) \(name): \($0.joined(separator: "."))" }

               if new != nil, !hits.isEmpty
               {
                  let document = try document(target)
                  try document.edit(label) { try target.set(document.data, connector.id, changed) }
               }
            }
         }
      }

      return found
   }

   /// Counts the references to a name at a path, and gives them the new one.
   private static func replace(_ value: Json, _ path: ArraySlice<String>, _ old: String, _ new: String?) -> Int
   {
      guard let step = path.first else
      {
         return 0
      }

      let rest = path.dropFirst()

      /// One entry: the reference itself, or what it is in.
      func count(_ item: Json, _ put: (Json) -> Void) -> Int
      {
         guard rest.isEmpty else
         {
            return replace(item, rest, old, new)
         }

         guard item.text == old else
         {
            return 0
         }

         new.map { put(.string($0)) }
         return 1
      }

      if step == ConnectorField.EVERY_ENTRY, let list = value.array
      {
         return list.items.indices.reduce(0) { sum, n in sum + count(list[n]) { list[n] = $0 } }
      }

      if let object = value.object, object.has(step)
      {
         return count(object[step]) { object[step] = $0 }
      }

      return 0
   }
}
