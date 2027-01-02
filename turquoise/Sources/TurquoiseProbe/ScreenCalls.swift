@testable import TurquoiseCore

/// Tiles, tile maps and palettes of full-screen scenes.
enum ScreenCalls
{
   private static func look(_ step: JsonObject) -> ScreenPictures.Look
   {
      return ScreenPictures.Look(palette: step.text("palette"), bank: step.integer("bank") ?? 0,
                                 tiles: step.text("tiles"),
                                 first_tile: step.integer("first") ?? 0)
   }

   private static func path(_ step: JsonObject, _ project: AssetProject) -> String
   {
      return Files.join(project.folder, step.text("file") ?? "")
   }

   static func shown(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let key = step.text("key") ?? ""

      switch name
      {
         case "screen list":
            return .strings(ScreenGraphics.all(project).map { ScreenGraphics.describe(project, $0) })

         case "screen picture":
            return AssetEditCalls.digest(try ScreenPictures.picture(project, key, look(step)))

         case "screen strip":
            return ScreenPictures.strip(project, key, palette: step.text("palette"), bank: step.integer("bank") ?? 0)
               .map(AssetEditCalls.digest) ?? .null

         case "screen export":
            try ScreenImport.export(project, key, to: path(step, project), look(step))
            return .null

         case "map entry":
            let is_affine = step["affine"].is_truthy
            let entry = try ScreenEntry.parse(step.text("text") ?? "", is_affine: is_affine)
            return [.int(entry), .string(ScreenEntry.text(entry, is_affine: is_affine))]

         default:
            return nil
      }
   }

   static func edit(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let (key, number) = (step.text("key") ?? "", step.integer("value") ?? 0)

      switch name
      {
         case "add tiles":
            try ScreenGraphics.add_tiles(project, key, width: step.integer("w") ?? 0, height: step.integer("h") ?? 0,
                                         bits: number)

         case "add tilemap":
            try ScreenGraphics.add_tilemap(project, key, rows: step.integer("h") ?? 0, columns: step.integer("w") ?? 0,
                                           is_affine: step["affine"].is_truthy)

         case "add palette": try ScreenGraphics.add_palette(project, key, banks: number)
         case "screen fields": try ScreenGraphics.set(project, key,
                                                      step.child("fields")?.entries.map { ($0, $1) } ?? [])
         case "tile shapes": try ScreenGraphics.set_shapes(project, key, step["shapes"])
         case "palette color": try ScreenGraphics.set_color(project, key, step.integer("index") ?? 0, step["value"])
         case "palette banks": try ScreenGraphics.set_banks(project, key, number)
         case "map cells": try ScreenGraphics.to_cells(project, key)
         case "map rows": try ScreenGraphics.set_rows(project, key, number)

         case "map paint":
            let area = step.array("area")?.integers ?? []
            try ScreenGraphics.paint(project, key, CellArea(area[0], area[1], area[2], area[3]), number,
                                     step: step.integer("step") ?? 0)

         case "screen import":
            let options = ScreenImport.Options(bits: number, has_map: step["map"].is_truthy,
                                               has_palette: step["colors"].is_truthy, shares: step["shares"].is_truthy,
                                               flips: step["flips"].is_truthy)
            return .strings(try ScreenImport.run(project, key, path(step, project), options))

         default:
            return nil
      }

      return .null
   }
}
