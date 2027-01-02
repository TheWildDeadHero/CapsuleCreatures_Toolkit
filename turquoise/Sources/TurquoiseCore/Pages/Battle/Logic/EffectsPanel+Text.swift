// The text of the picked owner's source, with the problems of every source.
extension EffectsPanel
{
   private static let PROBLEMS_HEIGHT = 130.0
   private static let SEVERITY_WIDTH = 70.0
   private static let PLACE_WIDTH = 170.0

   var source_view: Node
   {
      guard let path, let document = try? project.effect_source(path) else
      {
         return .column(.label("No effect source yet: Add logic makes one.", .muted))
      }

      let problems = LogicCheck.of(project).problems
      var code = CodeField(text: typed.text ?? EffectSource.text(of: document), color: LogicLook.spans) { [weak self] in
         self?.type($0, path)
      }
      let look = surroundings.look
      code.complete = { DottedWords.completions(after: $0, look.source_words) }
      code.help = { look.help($1, after: $0) }
      code.target = target
      code.marks = problems.filter { $0.file == path && $0.line > 0 }.map {
         CodeField.Mark(line: $0.line, column: $0.column, is_error: $0.is_error, message: $0.message)
      }

      return .split(is_horizontal: false,
                    .column(.label(path, .heading), Node(.code(code)).with(key: Key.SOURCE, fills: true))
                       .with(fills: true),
                    problems_view(problems).with(height: EffectsPanel.PROBLEMS_HEIGHT))
   }

   private func problems_view(_ problems: [LogicCheck.Problem]) -> Node
   {
      let rows = problems.map { problem in
         [DataTable.Cell(problem.is_error ? "error" : "warning", problem.is_error ? .error : .warning),
          DataTable.Cell((problem.file.isEmpty ? "logic" : problem.file) +
                         (problem.line > 0 ? ":\(problem.line):\(problem.column)" : "")),
          DataTable.Cell(problem.message)]
      }
      let columns = [DataTable.Column("", width: EffectsPanel.SEVERITY_WIDTH),
                     DataTable.Column("Where", width: EffectsPanel.PLACE_WIDTH), DataTable.Column("Problem")]

      return Node(.table(DataTable(columns, rows, activate: { [weak self] row in
         let problem = problems[row]
         self?.go_to(problem.file, line: problem.line, column: problem.column)
      }))).with(key: Key.PROBLEMS)
   }

   private func type(_ text: String, _ path: String)
   {
      // The place was shown; moving there again would take the cursor from the typing.
      target = nil
      typed.type(text, host) { [weak self] in self?.write($0, path) }
   }

   /// Writes the typed text. The blocks follow once it can be read.
   private func write(_ text: String, _ path: String)
   {
      guard let document = try? project.effect_source(path), EffectSource.text(of: document) != text else
      {
         return
      }

      change("Edit logic text") { try LogicOwners.set_source_text(project, path, text) }

      // The owner may have another name in the text now: then the first one of the file is shown.
      if let rows = try? LogicOwners.rows(project), let owner,
         !rows.contains(where: { $0.kind == owner.kind && $0.name == owner.name })
      {
         let first = rows.first { $0.file == path }
         self.owner = first.map { OwnerKey($0.kind, $0.name) }
         handler = nil
         blocks.clear()
         refresh()
      }
   }
}
