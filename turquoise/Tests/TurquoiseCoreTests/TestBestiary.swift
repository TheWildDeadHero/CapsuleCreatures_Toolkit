import Foundation
@testable import TurquoiseCore

/// A small game with a world of four maps in a worlds tree, encounter tables, battle data and a bestiary with something
/// of every kind, opened in a studio that shows its Bestiary page.
final class TestBestiary
{
   /// The files, from the game's folder.
   enum File
   {
      static let PROJECT = "reference/project.json"
      static let WORLD = "data/world.json"
      static let BATTLE = "data/battle/battle.json"
      static let BESTIARY = "data/bestiary.json"
      static let SCRIPTS = "data/scripts.json"
   }

   static let KEYS = ["wisp", "ember", "echo"]
   static let MAPS = ["meadow", "pond", "cave", "house"]

   private static let PROJECT = """
      {"schema": "capsule.project/1", "name": "Test Game",
       "rom": {"title": "TEST", "code": "CTST", "maker": "00"}, "sources": [],
       "text": {"language": "en", "code_pages": {"en": "data/text/en.json"}},
       "maps": "data/world.json", "battle": "data/battle/battle.json"BESTIARY}
      """

   private static let WORLD = """
      {"schema": "capsule.world/1", "id": "land", "behaviors": [{"name": "normal"}],
       "vehicle_classes": ["foot", "swim"],
       "tilesets": {"ground": "ground.json"}, "start": {"map": "meadow", "x": 1, "y": 1},
       "battle": "battle/battle.json",
       "maps": {"meadow": "maps/meadow.json", "pond": "maps/pond.json", "cave": "maps/cave.json",
                "house": "maps/house.json"},
       "encounter_methods": [{"name": "walk", "trigger": "step", "vehicles": ["foot"]},
                             {"name": "swim", "trigger": "step", "vehicles": ["swim"]}],
       "encounter_conditions": ["night"],
       "worlds": [{"name": "land", "regions": [{"name": "north", "subregions": [
          {"name": "coast", "maps": ["meadow", "pond"]}, {"name": "hills", "maps": ["cave", "house"]}]}]}]}
      """

   private static let TILESET = """
      {"schema": "capsule.tileset/2", "id": "ground",
       "sheets": [{"name": "s", "palette": ["#ff0000"], "size": [8, 8], "shapes": [{"shape": "rect", "color": 1}]}],
       "metatiles": [{"name": "red", "tiles": ["s:0", "s:0", "s:0", "s:0"]}]}
      """

   /// The encounter entries of the maps with tables: the method, then species, weight and the condition it needs.
   private static let TABLES: [(map: String, method: String, entries: [(String, Int, String?)])] = [
      ("meadow", "walk", [("Wisp", 60, nil), ("Ember", 40, "night")]), ("pond", "swim", [("Ember", 1, nil)]),
      ("cave", "walk", [("Wisp", 1, nil), ("Ember", 9, nil)])]

   private static let BESTIARY = """
      {"schema": "capsule.bestiary/1",
       "entries": [{"key": "wisp", "species": "Wisp"}, {"key": "ember", "species": "Ember"}, {"key": "echo"}],
       "dexes": [{"name": "national", "entries": "all"}, {"name": "valley", "entries": ["ember", "wisp"]}],
       "parameters": [
          {"name": "category", "kind": "text", "max": 12}, {"name": "height", "kind": "number", "bits": 16},
          {"name": "color", "kind": "choice", "choices": ["green", "brown"]},
          {"name": "marks", "kind": "flags", "flags": ["footprint", "glows"]}, {"name": "rival", "kind": "species"},
          {"name": "home", "kind": "area"},
          {"name": "sizes", "kind": "list", "of": "number", "bits": 8, "length": 3},
          {"name": "met", "kind": "number", "bits": 8, "storage": "save"},
          {"name": "beaten", "kind": "number", "bits": 8, "storage": "save"}],
       "areas": [{"name": "fields", "maps": ["meadow"]}, {"name": "water", "maps": ["pond"]},
                 {"name": "depths", "maps": ["cave"]}],
       "functions": [
          {"name": "habitat", "kind": "habitat",
           "tiers": [{"name": "common", "min": "50%"}, {"name": "rare", "min": 0}]},
          {"name": "held_items", "kind": "held_items"},
          {"name": "reveal", "kind": "reveal", "rules": [
             {"params": ["category", "habitat"], "when": "seen"},
             {"params": ["height"], "when": ["caught", {"param": "met", "at_least": 2}]}]},
          {"name": "research", "kind": "research", "levels": [10, 30], "tasks": [
             {"name": "sightings", "event": "seen", "counter": "met", "steps": [1, 3], "points": 10}]}],
       "values": {"wisp": {"category": "Glow", "height": 7, "rival": "Ember"},
                  "ember": {"habitat": {"remove": ["water"]}}}}
      """

   let game: TestGame
   let studio: Studio
   let host = SilentHost()

   /// What the status line says.
   private(set) var status = ""

   /// - Parameters:
   ///   - has_bestiary: whether the game has a bestiary.
   ///   - prepare: changes the game's files before it is opened.
   init(has_bestiary: Bool = true, prepare: (TestBestiary) throws -> Void = { _ in }) throws
   {
      game = try TestGame()
      studio = Studio(shipped_engine: game.path("engine"))
      studio.host = host
      try write_game(has_bestiary)
      try prepare(self)
      studio.on_status = { [unowned self] in status = $0 }
      try studio.open(path(File.PROJECT))
      studio.show_page(studio.bestiary.id)
   }

   private func write_game(_ has_bestiary: Bool) throws
   {
      try write(File.PROJECT, TestBestiary.PROJECT
         .replacingOccurrences(of: "BESTIARY", with: has_bestiary ? ", \"bestiary\": \"\(File.BESTIARY)\"" : ""))
      try write(File.WORLD, TestBestiary.WORLD)
      try write("data/ground.json", TestBestiary.TILESET)

      for map in TestBestiary.MAPS
      {
         let row = Json.array(JsonArray(repeating: 0, count: MapFormat.CHUNK))
         let grid = Json.array(JsonArray(repeating: row, count: MapFormat.CHUNK))
         let data: Json = ["schema": .string(MapFormat.MAP_SCHEMA), "id": .string(map), "tilesets": ["ground"],
                           "layers": [["bg": 2, "priority": 2]], "metatiles": ["ground/red"], "behaviors": ["normal"],
                           "chunks": [["at": [0, 0], "cells": grid.copy(), "layers": [grid.copy()]]],
                           "border": ["size": [1, 1], "layers": [[0]]]]

         if let table = TestBestiary.TABLES.first(where: { $0.map == map })
         {
            data.object?["encounters"] = .string("../encounters/\(map).json")
            try write_table(map, table.method, table.entries)
         }

         try JsonText.save(path("data/maps/\(map).json"), data)
      }

      try write_battle()

      if has_bestiary
      {
         try write(File.BESTIARY, TestBestiary.BESTIARY)
      }
   }

   /// Writes a map's encounter table.
   func write_table(_ map: String, _ method: String, _ entries: [(String, Int, String?)]) throws
   {
      let listed = entries.map { species, weight, condition -> Json in
         let entry: Json = ["species": .string(species), "levels": [2, 4], "weight": .int(weight)]
         condition.map { entry.object?["requires"] = [.string($0)] }
         return entry
      }
      let table: Json = ["slot": 0, "method": .string(method), "rate": "1/10", "entries": .array(JsonArray(listed))]
      try JsonText.save(path("data/encounters/\(map).json"),
                        ["schema": "capsule.encounters/1", "tables": .array(JsonArray([table]))])
   }

   /// Blank battle data with two species, a move, and an item the first species may hold.
   private func write_battle() throws
   {
      let page = try CodePage(game.json("game/data/text/en.json"), "page")
      let project = try BattleProject.create(path(File.BATTLE), page: page)

      try project.edit("Fill")
      {
         _ = try BattleEntries.add(project, "moves", "Nudge")
         _ = try BattleEntries.add(project, "items", "Tonic")

         for species in ["Wisp", "Ember"]
         {
            _ = try BattleEntries.add(project, "species", species)
            try LearnsetEdits.learn(project, species, 1, "Nudge")
         }

         project.battle.data.objects("species").first { $0.text("name") == "Wisp" }?["unowned_items"] =
            [["item": "Tonic", "chance": "50%"]]
      }

      try project.save_all()
   }

   // -- what tests use -----------------------------------------------------------------------------------------------

   var page: BestiaryPage { studio.bestiary }
   var bestiary: Bestiary { page.bestiary! }
   var view: Node { page.view() }

   /// The full path of a file of the game.
   func path(_ file: String) -> String { game.path("game/" + file) }

   func write(_ file: String, _ text: String) throws { try game.write("game/" + file, text) }

   func json(_ file: String) throws -> JsonObject { try game.json("game/" + file) }

   /// Every text the page shows.
   var labels: [String]
   {
      return view.all.compactMap { if case .label(let text, _) = $0.kind { return text } else { return nil } }
   }

   /// A table's cells.
   func cells(_ key: String) throws -> [[String]] { try view.table(key).rows.map { $0.map(\.text) } }

   /// The entries of a list.
   func listed(_ key: String) throws -> [String] { try view.list(key).entries.map(\.id) }

   /// Presses a button a question follows, and answers it.
   func press(_ label: String, _ answers: String...) throws
   {
      answers.forEach { host.answer(.text($0)) }
      try view.press(label)
   }
}
