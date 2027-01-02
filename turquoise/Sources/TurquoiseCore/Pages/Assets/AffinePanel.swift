import Foundation

/// Affine animations: the commands that scale and turn a sprite, in a file of their own, with a preview that steps them
/// as the engine does and an export as C++.
final class AffinePanel: AssetPanel
{
   enum Key
   {
      static let ANIMATIONS = "affine animations"
      static let COMMANDS = "affine commands"
      static let STEPS = "affine steps"
      static let PREVIEW = "affine preview"
   }

   private typealias Kind = AffineCommand.Kind

   private static let LEFT_WIDTH = 260.0
   private static let COMMANDS_WIDTH = 480.0
   private static let PREVIEW_HEIGHT = 340.0
   private static let ZOOM = 4
   private static let MAX_STEPS = 2000
   private static let ENDINGS = ["json"]
   private static let HEADER_ENDINGS = ["h", "hpp"]
   private static let FILE_NAME = "anims" + AffineAnimations.SUFFIX
   private static let HEADER_NAME = "affine_anims.h"
   private static let COLUMNS = ["Kind", "X scale / count / target", "Y scale", "Rotation", "Duration"]
   private static let STATES = ["Step", "Command", "Left", "Loop", "X scale", "Y scale", "Rotation", "pa", "pb", "pc",
                                "pd",
                                "Note"]

   private var numbers: AffineNumbers?
   private var numbers_problem: String?
   private var file: Document?

   /// Whether the file has a name; one without isn't saved with the manifest.
   private var is_named = false

   private var animation = 0
   private var row = 0
   private var new_kind = Kind.frame

   private var steps: [AffineRun.Step] = []
   private var steps_problem = ""
   private var step_count = 120
   private var shape = AffinePicture.Shape.ball
   private var is_double = true

   /// What the steps were made of.
   private var ran = (revision: -1, animation: -1, count: 0)

   private lazy var bar = FrameBar { [weak self] _ in self?.refresh() }

   override var inner_panels: [Panel] { [bar] }
   override var document: Document { file ?? project.document }
   override var own_documents: [Document] { is_named ? [file].compactMap { $0 } : [] }

   override func appear()
   {
      if file == nil && numbers_problem == nil
      {
         do
         {
            let read = try AffineNumbers(project.engine)
            numbers = read
            try start(read)
         }
         catch
         {
            numbers_problem = words(for: error)
         }
      }
   }

   override func leave()
   {
      bar.stop()
      super.leave()
   }

   // -- the file -----------------------------------------------------------------------------------------------------

   private func show(_ next: Document, named: Bool)
   {
      bar.stop()
      (file, is_named, animation, row) = (next, named, 0, 0)
      ran = (-1, -1, 0)
      bar.set_range(1...1, showing: 1)
   }

   private func start(_ numbers: AffineNumbers) throws
   {
      let path = Files.join(project.folder, AffinePanel.FILE_NAME)
      show(try Document(data: AffineAnimations.sample(numbers), path: path, schema: AffineAnimations.SCHEMA),
           named: false)
   }

   /// Whether another file may take this one's place: unsaved changes are asked about first.
   private func may_replace() -> Bool
   {
      guard let file, file.dirty else
      {
         return true
      }

      switch host.ask_to_save("Save the changes to the affine animations first?")
      {
         case .save: return is_named ? attempt("Save affine animations") { try file.save() } : save_as()
         case .discard: return true
         case .cancel: return false
      }
   }

   private func new_file()
   {
      if let numbers, may_replace()
      {
         attempt("New affine animations") { try start(numbers) }
         on_edit()
      }
   }

   private func open_file()
   {
      let title = "Open affine animations"

      if may_replace(), let path = host.open_file(FileQuestion(title, AffinePanel.ENDINGS, folder: folder))
      {
         attempt(title) { show(try Document.open(path, schema: AffineAnimations.SCHEMA), named: true) }
         on_edit()
      }
   }

   /// Where the file dialogs start.
   private var folder: String { Files.folder(of: file?.path ?? project.document.path) }

   @discardableResult
   private func save_as() -> Bool
   {
      let title = "Save affine animations"
      let name = is_named ? file.map { Files.name(of: $0.path) } : AffinePanel.FILE_NAME

      guard let file, let path = host.save_file(FileQuestion(title, AffinePanel.ENDINGS, folder: folder,
                                                             name: name)) else
      {
         return false
      }

      let is_done = attempt(title)
      {
         // Written first, so a file that can't be written leaves the old name.
         let copy = try Document(data: file.data, path: path, schema: AffineAnimations.SCHEMA)
         try copy.save()
         file.move(to: path)
         try file.save()
         is_named = true
         say("Saved \(Files.name(of: path))")
      }

      on_edit()
      return is_done
   }

   private func export()
   {
      let title = "Export affine animations"

      guard let file, let numbers,
            let path = host.save_file(FileQuestion(title, AffinePanel.HEADER_ENDINGS, folder: folder,
                                                   name: AffinePanel.HEADER_NAME)) else
      {
         return
      }

      attempt(title)
      {
         let is_written = try AffineExport.write(file, named: is_named, to: path, numbers)
         say(is_written ? "Wrote \(Files.name(of: path))" : "\(Files.name(of: path)) is up to date")
      }
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   @discardableResult
   private func edit(_ label: String, _ work: (JsonObject) throws -> Void) -> Bool
   {
      guard let file else
      {
         return false
      }

      return change(label, in: file) { try work(file.data) }
   }

   private var names: [String] { file.map { AffineAnimations.names($0.data) } ?? [] }
   private var commands: [Json] { file.map { AffineAnimations.commands($0.data, animation) } ?? [] }

   private func pick(_ next: Int)
   {
      (animation, row) = (next, 0)
      bar.stop()
      refresh()
   }

   private func add_animation()
   {
      let at = names.isEmpty ? 0 : animation + 1

      if edit("Add affine animation", { try AffineAnimations.add($0, AffineAnimations.free_name($0), at: at) })
      {
         (animation, row) = (at, 0)
         refresh()
      }
   }

   private func rename(_ name: String)
   {
      if names.indices.contains(animation), names[animation] != name.trimmed
      {
         edit("Rename affine animation") { try AffineAnimations.rename($0, animation, name.trimmed) }
      }
   }

   private func add_command()
   {
      let at = commands.isEmpty ? 0 : row + 1

      if edit("Add \(new_kind.rawValue)", { try AffineAnimations.add_command($0, animation, new_kind, at: at) })
      {
         row = at
         refresh()
      }
   }

   private func move_command(by step: Int)
   {
      let to = row + step

      if commands.indices.contains(row), commands.indices.contains(to),
         edit("Move command", { try AffineAnimations.swap_commands($0, animation, row, to) })
      {
         row = to
         refresh()
      }
   }

   /// Takes a cell's new text: the kind in the first column, a number in the others.
   private func type_cell(_ row: Int, _ column: Int, _ text: String)
   {
      guard commands.indices.contains(row), let numbers else
      {
         return
      }

      if column == 0
      {
         if let kind = Kind(rawValue: text), kind != self.kind(commands[row])
         {
            edit("Make command \(text)") { try AffineAnimations.set_kind($0, animation, row, kind) }
         }

         return
      }

      let fields = kind(commands[row])?.fields ?? []

      guard fields.indices.contains(column - 1), case let key = fields[column - 1].key,
            value(commands[row], key) != text else
      {
         return refresh()
      }

      edit("Set \(key)")
      {
         guard let number = PythonNumber.parse(text) else
         {
            throw DocumentError("\(key): \(JsonText.repr(text)) is not a number")
         }

         try AffineAnimations.set_field($0, animation, row, key, number, numbers)
      }
   }

   private func kind(_ command: Json) -> Kind? { command.object?.text("op").flatMap(Kind.init) }
   private func value(_ command: Json, _ key: String) -> String { command.object?.get(key, missing: "").words ?? "" }

   // -- the preview --------------------------------------------------------------------------------------------------

   /// Runs the animation again when it isn't the one that was run.
   private func run(_ file: Document, _ numbers: AffineNumbers)
   {
      let wanted = (file.revision, animation, step_count)

      guard wanted != ran else
      {
         return
      }

      ran = wanted
      (steps, steps_problem) = ([], "")

      do
      {
         steps = names.isEmpty ? [] : try AffineRun.steps(commands, count: step_count, numbers)
      }
      catch
      {
         steps_problem = words(for: error)
      }

      bar.set_range(1...max(1, steps.count))
   }

   private static func hex(_ number: Int) -> String { (number < 0 ? "-" : "") + HexText.of(abs(number)) }

   private static func cells(_ step: AffineRun.Step) -> [String]
   {
      let matrix = step.matrix
      let counts = [step.number, step.command, step.frames_left, step.repeats].map(String.init)
      let turned = [step.x_scale, step.y_scale, step.rotation].map(hex)
      let note = step.problem.isEmpty ? step.has_ended ? "ended" : "" : step.problem
      return counts + turned + [matrix.pa, matrix.pb, matrix.pc, matrix.pd].map(String.init) + [note]
   }

   private var preview_view: Node
   {
      let options = Node.row(
         .choice("Shape", AffinePicture.Shape.allCases.map(\.rawValue), shape.rawValue) { [weak self] in
            self?.shape = AffinePicture.Shape(rawValue: $0) ?? .ball
            self?.refresh()
         },
         Node.check("Double size", is_double) { [weak self] in
            self?.is_double = $0
            self?.refresh()
         }.with(tip: "Its area is twice as large, so it isn't cut off when it grows"),
         .number("Steps", step_count, 1...AffinePanel.MAX_STEPS) { [weak self] in
            self?.step_count = $0
            self?.refresh()
         })

      let rows = steps.map { AffinePanel.cells($0).map { DataTable.Cell($0) } }
      let table = DataTable(AffinePanel.STATES.map { .init($0) }, rows, selected: steps.isEmpty ? nil : bar.frame - 1)
      { [weak self] in
         self?.bar.stop()
         self?.bar.show($0 + 1)
      }

      let shown = steps.indices.contains(bar.frame - 1) ? steps[bar.frame - 1] : nil
      let picture = shown.map { step -> Node in
         var picture = PixelPicture(AffinePicture.draw(step.matrix, shape, is_double: is_double),
                                      zoom: AffinePanel.ZOOM)
         picture.is_checkered = true
         return .scroll(Node(.picture(picture)).with(key: Key.PREVIEW))
      }

      return Node.split(is_horizontal: false,
                        Node.column(picture?.with(fills: true) ?? .label(steps_problem, .error), options,
                                    Node(.embedded(bar))).with(height: AffinePanel.PREVIEW_HEIGHT),
                        Node(.table(table)).with(key: Key.STEPS, fills: true))
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private var file_view: Node
   {
      let entries = names.enumerated().map { ListEntry("\($0)", $1) }

      return .column(
         .label(is_named ? file.map { Files.name(of: $0.path) } ?? "" : "New file (not saved yet)"),
         .row(Node.button("New") { [weak self] in self?.new_file() }.with(tip: "A new file with the sample animations"),
              .button("Open...") { [weak self] in self?.open_file() }),
         .row(Node.button("Save as...") { [weak self] in self?.save_as() }
                 .with(tip: "Name the file: it is saved with the manifest from then on"),
              Node.button("Export C++...") { [weak self] in self?.export() }
                 .with(tip: "The animations as tables for sprite templates")),
         Node(.list(EntryList(entries, selected: "\(animation)")
         { [weak self] in
            self?.pick(Int($0) ?? 0)
         })).with(key: Key.ANIMATIONS, fills: true),
         Node.text("Name", names.indices.contains(animation)
                   ? names[animation] : "") { [weak self] in self?.rename($0) }
            .with(enabled: !names.isEmpty),
         .row(.button("Add") { [weak self] in self?.add_animation() }.with(key: "add animation"),
              Node.button("Remove") { [weak self] in
                 self?.edit("Remove affine animation") { try AffineAnimations.remove($0, self?.animation ?? 0) }
              }.with(key: "remove animation", enabled: !names.isEmpty)))
   }

   private func commands_view(_ problems: [String]) -> Node
   {
      let rows = commands.map { command -> [DataTable.Cell] in
         let fields = kind(command)?.fields ?? []
         let values = fields.map { DataTable.Cell(value(command, $0.key)) }
         let empty = Array(repeating: DataTable.Cell("", .muted), count: AffinePanel.COLUMNS.count - 1 - fields.count)
         return [DataTable.Cell(value(command, "op"))] + values + empty
      }

      let columns = AffinePanel.COLUMNS.enumerated().map {
         DataTable.Column($1, $0 == 0 ? .choice(Kind.allCases.map(\.rawValue)) : .text)
      }

      let table = DataTable(columns, rows, selected: rows.isEmpty ? nil : row,
                            select: { [weak self] in
                               self?.row = $0
                               self?.refresh()
                            }, commit: { [weak self] in self?.type_cell($0, $1, $2) })

      return .column(
         Node(.table(table)).with(key: Key.COMMANDS, fills: true),
         .row(.choice("Kind", Kind.allCases.map(\.rawValue), new_kind.rawValue) { [weak self] in
                 self?.new_kind = Kind(rawValue: $0) ?? .frame
                 self?.refresh()
              },
              Node.button("Add") { [weak self] in self?.add_command() }
                 .with(key: "add command", tip: "After the chosen command", enabled: !names.isEmpty),
              Node.button("Remove") { [weak self] in
                 self?.edit("Remove command") { try AffineAnimations.remove_command($0, self?.animation ?? 0,
                                                                                    self?.row ?? 0) }
              }.with(key: "remove command", enabled: !rows.isEmpty),
              Node.button("Up") { [weak self] in self?.move_command(by: -1) }.with(enabled: row > 0),
              Node.button("Down") { [weak self] in self?.move_command(by: 1) }.with(enabled: row + 1 < rows.count)),
         problems.isEmpty ? .label("No problems: the C++ export is ready.", .muted)
                          : .column(problems.map { .label($0, .error) }))
   }

   override func view() -> Node
   {
      guard let file, let numbers else
      {
         return .label(numbers_problem ?? "", .error)
      }

      animation = min(animation, max(0, names.count - 1))
      row = min(row, max(0, commands.count - 1))
      run(file, numbers)

      return Node.split(is_horizontal: true, file_view.with(width: AffinePanel.LEFT_WIDTH),
                        commands_view(AffineAnimations.problems(file.data, numbers))
                           .with(width: AffinePanel.COMMANDS_WIDTH),
                        preview_view).with(fills: true)
   }
}
