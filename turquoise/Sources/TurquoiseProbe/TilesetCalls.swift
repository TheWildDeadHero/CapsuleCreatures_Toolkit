@testable import TurquoiseCore

/// Changes of tilesets, for the comparison with the Python editor.
enum TilesetCalls
{
   /// Runs one change on a tileset file and gives the manifest after it.
   static func edit(_ request: JsonObject) throws -> Json
   {
      let document = try Document.open(request.text("path") ?? "", schema: MapFormat.TILESET_SCHEMA)
      try document.edit("change") { try change(document, request) }
      return .string(PlainJson.format(.object(document.data)))
   }

   private static func change(_ document: Document, _ request: JsonObject) throws
   {
      let data = document.data
      let name = request.text("name") ?? ""
      let index = request.integer("index") ?? 0
      let fields = Array(request.child("fields")?.entries ?? JsonObject().entries).map { ($0.0, $0.1) }

      switch request.text("do")
      {
         case "transparent":
            try TilesetEdits.set_transparent(data, name, request.text("color"))

         case "place":
            let picked = SheetPick(sheet: name, index: index, w: request.integer("w") ?? 1, h: request.integer("h") ?? 1)
            let rows = TilesetEdits.block(picked, columns: request.integer("columns") ?? 1,
                                          flips: request.integer("flips") ?? 0)
            try TilesetEdits.place(data, request.text("metatile") ?? "", slot: request.integer("slot") ?? 0, rows)

         case "flip":
            try TilesetEdits.toggle_flip(data, name, slot: request.integer("slot") ?? 0, request.integer("flips") ?? 0)

         case "add":
            _ = TilesetEdits.add_metatile(data, name)

         case "rename":
            try TilesetEdits.rename_metatile(data, name, to: request.text("new") ?? "")

         case "remove":
            try TilesetEdits.remove_metatile(data, name)

         case "set place":
            try FixedTilesetEdits.set_place(data, fields)

         case "bank color":
            try FixedTilesetEdits.set_color(data, bank: index, entry: request.integer("slot") ?? 0,
                                            request.text("color") ?? "")

         case "remove bank":
            try FixedTilesetEdits.remove_last_bank(data)

         case "add fixed":
            _ = try FixedTilesetEdits.add_metatile(data, name)

         case "set entry":
            try FixedTilesetEdits.set_entry(data, name, slot: request.integer("slot") ?? 0,
                                            FixedTilesetEdits.Entry(index))

         case "blocks":
            let compiled = try TilesetCompiler.compile("t", path: document.path, data)

            guard let sheet = compiled.sheets[name] else
            {
               throw DocumentError("no sheet")
            }

            _ = try TilesetEdits.add_metatiles(data, from: sheet)

         default:
            try change_animation(data, request, index, fields)
      }
   }

   private static func change_animation(_ data: JsonObject, _ request: JsonObject, _ index: Int,
                                        _ fields: [(String, Json)]) throws
   {
      switch request.text("do")
      {
         case "set animation":
            try TileAnimationEdits.set(data, index, fields)

         case "remove animation":
            try TileAnimationEdits.remove(data, index)

         case "targets":
            try TileAnimationEdits.set_targets(data, index, request.objects("targets"))

         case "drop targets":
            try TileAnimationEdits.drop_targets(data, index)

         case "use targets":
            try TileAnimationEdits.use_targets(data, index)

         case "remove target":
            try TileAnimationEdits.remove_target(data, index, request.integer("slot") ?? 0)

         default:
            throw DocumentError("unknown change")
      }
   }
}
