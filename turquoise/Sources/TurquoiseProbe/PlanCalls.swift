@testable import TurquoiseCore

/// Screen plans: their files, changes, checks, pictures and C++ export.
enum PlanCalls
{
   /// The engine's words; they don't change between requests.
   private static var known: PlanRules?

   private static func rules(_ project: AssetProject) throws -> PlanRules
   {
      let found = try known ?? PlanRules(project.engine)
      known = found
      return found
   }

   /// Makes the steps of a request in a plan. The request names the plan and its manifest.
   static func run(_ request: JsonObject) throws -> Json
   {
      let project = try AssetCalls.project(JsonObject([("path", request["manifest"])]))
      let rules = try rules(project)
      let plan = try ScreenPlans.open(request.text("path") ?? "")
      return AssetEditCalls.steps(request, plan, shown: [{ try shown($0, $1, plan, project, rules) }],
                                  edits: [{ try edit($0, $1, plan, rules) }])
   }

   private static func shown(_ name: String, _ step: JsonObject, _ plan: Document, _ project: AssetProject,
                             _ rules: PlanRules) throws -> Json?
   {
      let (later, data) = (step["later"].is_truthy, plan.data)

      switch name
      {
         case "plan files":
            return .strings(ScreenPlans.files(of: project.document.path))

         case "new plan":
            return .string(JsonText.format(.object(try ScreenPlans.create(for: project.document.path,
                                                                          step.text("name") ?? "",
                                                                          rules).data)))

         case "plan checks":
            return .strings(PlanCheck.problems(data, step["alone"].is_truthy ? nil : project, later: later, rules)
               .map(\.text))

         case "plan memory":
            let storage = PlanExport.window_storage(data, rules)
            return [.strings(PlanMemory(data, PlanAssets(project), later: later).lines), .int(storage.tiles),
                    .int(storage.bytes)]

         case "plan picture":
            var look = PlanPicture.Look(later: later, guides: step["guides"].is_truthy)
            look.fade = step.text("which").map { ($0, step.integer("frame") ?? 0) }
            return AssetEditCalls.digest(try PlanPicture.draw(data, project, look, rules))

         case "plan levels":
            return .array(JsonArray(try ScreenPlans.levels(data, step.text("which") ?? "", rules).map {
               .integers([$0.background, $0.sprites])
            }))

         case "plan export":
            return .string(try PlanExport.header(data, source: step.text("source") ?? "", rules))

         case "plan exit":
            return .array(JsonArray(try ScreenExit.frames(data, rules).map { [.int($0.frame), .string($0.what)] }))

         default:
            return nil
      }
   }

   private static func edit(_ name: String, _ step: JsonObject, _ plan: Document, _ rules: PlanRules) throws -> Json?
   {
      let index = step.integer("index") ?? 0
      let fields = step.child("fields")?.entries.map { ($0, $1) } ?? []

      if let section = step.text("section").flatMap(PlanSection.init)
      {
         switch name
         {
            case "plan add": return .int(try ScreenPlans.add(plan, section, fields, rules))
            case "plan set": try ScreenPlans.set(plan, section, index, fields, rules)
            case "plan remove": try ScreenPlans.remove(plan, section, index)
            case "plan move": return .int(try ScreenPlans.move(plan, section, index, by: step.integer("by") ?? 0))
            default: return nil
         }

         return .null
      }

      switch name
      {
         case "plan name": try ScreenPlans.set_name(plan, step.text("name") ?? "")
         case "plan mode": try ScreenPlans.set_mode(plan, index)
         case "plan steps": try ScreenPlans.set_steps(plan, step.array("steps")?.texts ?? [], rules)
         case "plan transition": try ScreenPlans.set_transition(plan, step.text("which") ?? "", step["value"])
         case "plan exit way": try ScreenExit.set(plan, step.text("name") ?? "", next: step.text("next") ?? "", rules)
         default: return nil
      }

      return .null
   }
}
