import Foundation
@testable import TurquoiseCore

/// Templates, samples, new games, and worlds added to games.
enum NewGameCalls
{
   private static func sources(_ request: JsonObject) -> GameSources
   {
      return GameSources(toolkit: request.text("toolkit").map { Files.join($0, "editor") },
                         engine: request.text("engine"), environment: [:])
   }

   private static func path(_ request: JsonObject, _ key: String) -> String { request.text(key) ?? "" }

   static func template(_ request: JsonObject) throws -> Json
   {
      let template = try GameTemplate(path: path(request, "template"), .engine)

      if let target = request.text("target")
      {
         return .strings(try template.apply(to: target, request["parts"].is_null ? nil : request.texts("parts")))
      }

      return [.string(template.id), .string(template.name), .string(template.description), .int(template.version),
              .string(template.label), .strings(template.files)]
   }

   static func new_game(_ request: JsonObject) throws -> Json
   {
      let sources = sources(request)
      let template = try request.text("template").map { try GameTemplate(path: $0, .engine) }
         ?? sources.templates().found.first { $0.id == request.text("id") }

      guard let template else
      {
         throw DocumentError("no template")
      }

      return .string(try NewGame.make(path(request, "target"), template, name: request.text("name"), sources))
   }

   static func sample(_ request: JsonObject) throws -> Json
   {
      let sample = try SampleGame(path: path(request, "sample"))
      let made = try sample.copy(to: path(request, "target"), name: request.text("name"), sources(request))
      return [.string(sample.label), .string(sample.description), .string(made)]
   }

   static func leaving(_ request: JsonObject) -> Json { .strings(GamePaths.leaving(path(request, "game"))) }

   private static func project(_ request: JsonObject) throws -> Document
   {
      return try Document.open(path(request, "project"), schema: ProjectCalls.SCHEMA)
   }

   static func create_world(_ request: JsonObject) throws -> Json
   {
      return .strings(try GameWorld(project(request)).create(engine: path(request, "engine"),
                                                             is_starter: request["starter"].flag == true))
   }

   static func add_world(_ request: JsonObject) throws -> Json
   {
      let world = try GameWorld(project(request))
      let plan = try world.plan(path(request, "source"))
      let maps = request["maps"].is_null ? nil : request.texts("maps")
      let lines = try world.add(path(request, "source"), maps: maps, tilesets: request.texts("tilesets"),
                                engine: path(request, "engine"))
      return [.string(plan.action.rawValue), .string(plan.relative), plan.replaces.map(Json.string) ?? .null,
              .bool(plan.creates), .strings(lines)]
   }

   static func import_world(_ request: JsonObject) throws -> Json
   {
      let world = try World.open(path(request, "world"))
      let source = try World.open(path(request, "source"))
      let task = WorldImport(into: world, from: source, engine: path(request, "engine"))
      let lines = try task.run(maps: request.texts("maps"), tilesets: request.texts("tilesets"))
      try world.save_all()
      return .strings(lines)
   }
}
