import Foundation
import TurquoiseCore

/// The command line: what the editor does, without a window.
enum CommandLineTool
{
   private static let SUCCESS: Int32 = 0
   private static let FAILED: Int32 = 1
   private static let USAGE_ERROR: Int32 = 2

   /// Cells of border drawn around a rendered map.
   private static let RENDER_MARGIN = 4

   private static let USAGE = """
      turquoise: CapsuleCreatures Studio's commands

      turquoise check FILE                      compile every map of a world
      turquoise render FILE MAP OUT.png         draw a map, border included
      turquoise edit FILE MAP ACTIONS.json      run the map editor's actions and save
      turquoise dump FILE                       print every map's compiled data as JSON

      FILE is a world.json or a game's reference/project.json.

      """

   /// Runs a command and gives the process's exit status.
   static func run(_ arguments: [String]) -> Int32
   {
      do
      {
         switch (arguments.first, arguments.count)
         {
            case ("check", 2):
               return check(try open(arguments[1]))

            case ("render", 4):
               return try render(open(arguments[1]), map: arguments[2], output: arguments[3])

            case ("edit", 4):
               return try edit(open(arguments[1]), map: arguments[2], actions: arguments[3])

            case ("dump", 2):
               return try dump(open(arguments[1]))

            default:
               complain(USAGE)
               return USAGE_ERROR
         }
      }
      catch
      {
         complain("turquoise: \(words(for: error))\n")
         return FAILED
      }
   }

   private static func complain(_ text: String)
   {
      FileHandle.standardError.write(Data(text.utf8))
   }

   private static func open(_ file: String) throws -> World { try World.open(GameFile.world_path(file)) }

   private static func check(_ world: World) -> Int32
   {
      var status = SUCCESS

      for name in world.map_names
      {
         let error = world.built_map(name).error
         status = error == nil ? status : FAILED
         print("\(name): \(error ?? "ok")")
      }

      return status
   }

   private static func render(_ world: World, map name: String, output: String) throws -> Int32
   {
      let result = world.compiled_map(name)

      guard let map = result.value else
      {
         throw DocumentError(result.error ?? "")
      }

      let (grid, side) = (map.grid, MapFormat.CHUNK)
      let area = CellArea(grid.x * side - RENDER_MARGIN, grid.y * side - RENDER_MARGIN,
                          grid.w * side + RENDER_MARGIN + RENDER_MARGIN,
                          grid.h * side + RENDER_MARGIN + RENDER_MARGIN)
      try PngFile.write(output, MapPicture.render(map, area))
      return SUCCESS
   }

   private static func edit(_ world: World, map: String, actions: String) throws -> Int32
   {
      guard world.map_names.contains(map) else
      {
         throw DocumentError("the world has no map \(JsonText.repr(map))")
      }

      guard let listed = try JsonText.parse(String(contentsOfFile: actions, encoding: .utf8)).array else
      {
         throw DocumentError("an actions file holds a list of actions")
      }

      let session = MapSession(world: world)
      session.on_status = { print($0) }
      session.select_map(map)

      for action in listed.objects
      {
         try MapActions.run(session, action)
      }

      try world.save_all()
      return SUCCESS
   }

   private static func dump(_ world: World) throws -> Int32
   {
      let maps = JsonObject()

      for name in world.map_names
      {
         switch world.built_map(name)
         {
            case .ready(let map):
               maps[name] = .object(CompiledDump.of(map, resolved: try world.resolved_map(name)))

            case .failed(let error):
               maps[name] = .string(error)
         }
      }

      print(JsonText.format_flat(.object(maps)))
      return SUCCESS
   }
}
