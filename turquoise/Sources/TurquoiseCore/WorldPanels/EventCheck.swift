/// Checks every map's events and objects with the compilers' rules, again only after a change.
final class EventCheck
{
   /// The keys of a map the event and object compilers read, besides its cells.
   private static let KEYS = ["schema", "id", "events", "objects", "area", "object_view", "stacked_objects",
                              EventEdits.UNPAINTED]

   private let world: World
   private let scripts: WorldScripts
   private var checked = ""
   private var problem: String?

   /// The parts of the maps the compilers read, by map, with the revision they were taken at: a large map's tile layers
   /// need no copy.
   private var views: [String: (revision: Int, view: JsonObject)] = [:]

   init(_ world: World, _ scripts: WorldScripts)
   {
      self.world = world
      self.scripts = scripts
   }

   private func view(_ name: String) throws -> JsonObject
   {
      let map = try world.map(name)

      if let known = views[name], known.revision == map.revision
      {
         return known.view
      }

      let view = JsonObject(EventCheck.KEYS.filter(map.data.has).map { ($0, Manifests.strip(map.data[$0])) })
      view["chunks"] = .array(JsonArray(map.data.objects("chunks").map { chunk in
         .object(JsonObject(["at", "cells"].filter(chunk.has).map { ($0, chunk[$0]) }))
      }))

      views[name] = (map.revision, view)
      return view
   }

   /// What the build refuses, or nil.
   func error() -> String?
   {
      let names = scripts.names
      let revisions = world.map_names.map { (try? world.map($0).revision).map(String.init) ?? "-" }
      let state = "\(world.file.revision)|\(scripts.reading)|\(revisions.joined(separator: ","))"

      if state != checked
      {
         checked = state
         problem = Compiled { () throws -> WorldEvents in
            if let file = names.file, let problem = names.problem
            {
               let compile = names.error.map { "\(Files.name(of: file)) does not compile (\($0)); fix the scripts first" }
               throw ManifestError("world scripts: \(compile ?? problem)")
            }

            return try WorldEvents(world: Manifests.strip(world.file.data),
                                   maps: world.map_names.map { ($0, try view($0)) }, names: names.checked)
         }.error
      }

      return problem
   }
}
