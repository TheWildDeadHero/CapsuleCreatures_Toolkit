@testable import TurquoiseCore

/// The bench's scenarios, their text forms and what a run wrote.
extension BattleEditCalls
{
   private static func folder(_ project: BattleProject) -> String { Files.folder(of: project.battle.path) }

   private static func document(_ project: BattleProject, _ given: BattleArguments) throws -> Document?
   {
      return try given.maybe_text("file").map { try project.scenario(Files.join(folder(project), $0)) }
   }

   private static func edited(_ project: BattleProject, _ given: BattleArguments,
                              _ change: (Document) -> Bool) throws -> Bool?
   {
      return try document(project, given).map { document in
         var made = false
         try document.edit("change") { made = change(document) }
         return made
      }
   }

   private static func columns(_ given: BattleArguments) -> [BenchText.Column]
   {
      switch given.text("table")
      {
         case "party": BenchText.PARTY_COLUMNS
         case "member": BenchText.MEMBER_COLUMNS
         default: BenchText.POKE_COLUMNS
      }
   }

   /// Builds the bench of a battle manifest and compares a scenario's run with its expected transcript.
   static func check_scenario(_ request: JsonObject) throws -> Json
   {
      let project = try BattleProject.open(request.text("path") ?? "")
      var phases: [String] = []
      let problems = try BenchRunner().check(project, Files.full_path(request.text("scenario") ?? "")) { phase, _ in
         if phases.last != phase.rawValue
         {
            phases.append(phase.rawValue)
         }
      }
      return ["problems": .strings(problems), "phases": .strings(phases)]
   }

   /// A run's views.
   private struct RunViews
   {
      let transcript: String
      let errors: [String]
      let ok: Bool
      let events: [BenchRun.Event]
      let positions: [BenchRun.Position]
   }

   /// Makes a change a user makes in the page's form.
   private static func change(_ form: inout BenchForm, _ given: JsonObject, can_change_members: Bool)
   {
      let text = given.text("text") ?? ""
      let is_on = given["on"].flag == true

      func number(_ range: ClosedRange<Int>) -> Int
      {
         return min(max(given.integer("number") ?? 0, range.lowerBound), range.upperBound)
      }

      switch given.text("what")
      {
         case "cell":
            guard let table = BenchForm.Table(rawValue: given.text("table") ?? ""), let row = given.integer("row"),
                  let column = given.integer("column"), row < form.cells[table]?.count ?? 0,
                  column < table.columns.count, table != .members || can_change_members else
            {
               return
            }

            form.cells[table]?[row][column] = text

         case "name": form.name = text
         case "description": form.description = text
         case "format": form.format = text == "(default)" ? nil : text
         case "weather": form.weather = text == "(none)" ? nil : text
         case "choices": form.choices = text
         case "answers": form.answers = text
         case "stop_kind": form.stop_kind = text
         case "seed": form.seed = number(BenchForm.SEEDS)
         case "weather_turns": form.weather_turns = number(BenchForm.WEATHER_TURNS)
         case "stop_count": form.stop_count = number(BenchForm.STOP_COUNTS)
         case "no_escape": form.is_escape_forbidden = is_on
         case "owner_texts": form.shows_owner_texts = is_on
         case "trace": form.traces = is_on ? form.traces.union([text]) : form.traces.subtracting([text])
         default: break
      }
   }

   static let BENCH: [String: BattleEdit] = [
      "bench.form": { project, given in
         let scenario = given["scenario"].object!
         var form = BenchForm(scenario, party: given.number("party"), project)
         let is_own = BenchForm.has_own_members(BenchForm.party(scenario, form.party))
         given["changes"].array!.items.compactMap(\.object).forEach { change(&form, $0, can_change_members: is_own) }
         return try form.scenario(scenario, project)
      },
      "bench.form_rows": { project, given in
         let table = BenchForm.Table(rawValue: given.text("table"))!
         let scenario = given["scenario"].object!
         let party = BenchForm(scenario, party: given.number("party"), project).party
         return given.flag("adds") ? BenchForm.adding(table, to: scenario, party: party, project)
                                   : BenchForm.removing(given.number("row"), table, from: scenario, party: party)
      },
      "bench.files": { project, _ in
         BenchScenario.paths(project).map { Files.relative($0, to: folder(project)) }
      },
      "bench.create": {
         Files.relative(try BenchScenario.create($0, $1.text("name"), format: $1.maybe_text("format_name"),
                                                 parties: $1.texts("parties"),
                                                 seed: $1.maybe_number("seed") ?? BenchScenario.DEFAULT_SEED).path,
                        to: folder($0))
      },
      "bench.validate": { BenchScenario.problems($1["scenario"], $1.flag("names") ? $0 : nil) },
      "bench.set_scenario": { project, given in
         try edited(project, given) { BenchScenario.set($0, given["scenario"].object!) }
      },
      "bench.set_owner_texts": { project, given in
         try edited(project, given) { BenchScenario.set_owner_texts($0, given.flag("on")) }
      },
      "bench.scenario_rng": { BenchScenario.generator($1["scenario"].object!) },
      "bench.trace_options": { BenchScenario.traces($1["scenario"].object!) },
      "bench.new_member_level": {
         BenchScenario.new_member_level($0, $1["scenario"].object, party: $1.maybe_number("party"))
      },
      "bench.expected_path": { project, given in
         try document(project, given).flatMap(BenchScenario.expected_path).map {
            Files.relative($0, to: folder(project))
         }
      },
      "bench.expected_text": { try document($0, $1).flatMap(BenchScenario.expected_text) },
      "bench.save_expected": { project, given in
         try document(project, given).map {
            Files.relative(try BenchScenario.save_expected($0, given.text("text")), to: folder(project))
         }
      },
      "bench.expected_problems": { BenchScenario.differences($1.text("expected"), $1.text("text")) },
      "bench.scenarios_to_migrate": { project, _ in BenchFollow.outdated(project) },
      "bench.migrate_scenarios": { project, _ in try BenchFollow.migrate(project) },
      "bench.choices_text": { BenchText.text(ofChoices: $1["choices"].array!.items) },
      "bench.parse_choices": { try BenchText.choices($1.text("text")) },
      "bench.answers_text": { BenchText.text(ofAnswers: $1["answers"].array!.items) },
      "bench.parse_answers": { try BenchText.answers($1.text("text")) },
      "bench.cells": { BenchText.cells($1["row"].object!, columns($1)) },
      "bench.from_cells": { try BenchText.row($1.texts("cells")!, columns($1), base: $1["base"].object) },
      "bench.run": { _, given in
         let run = try BenchRun(given.text("text"), status: given.number("status"), errors: given.text("errors"))
         return RunViews(transcript: run.transcript, errors: run.errors, ok: run.is_ok,
                         events: run.events(given.texts("kinds").map(Set.init)), positions: run.positions)
      },
   ]
}
