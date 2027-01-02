/// How items recruit wild creatures, and the odds of it (Structure > Recruit).
final class RecruitPanel: StructurePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let BONUSES = "status_bonuses"
   }

   private enum Column: String, TableColumn
   {
      case status = "Status", bonus = "Bonus"

      var title: String { rawValue }
      var input: DataTable.Input { self == .bonus ? .text : .fixed }
   }

   private static let MARK: Character = ","

   private lazy var preview = RecruitOddsPreview(self)

   override var id: String { "recruit" }
   override var title: String { "Recruit" }

   override var note: String
   {
      return "An item recruits with `recruit holder BONUS;` in its use_battle logic (Content > Items: Recruit). The " +
             "engine then makes the checks, each a draw against the ruleset's recruit_odds; every check passed and " +
             "the creature joins the party, else the storage boxes (Structure > Storage), and the battle ends."
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func content() -> [Node]
   {
      let is_on = RecruitEdits.is_stated(project)
      let section = RecruitEdits.section(project)
      let left = Node.column(.group("Rules", rules(section, is_on)),
                             .group("Status bonuses", bonuses(section, is_on)).with(fills: true))
      let right = Node.scroll(.column(.group("Messages", messages(section, is_on)), preview.view()))

      return [
         switches(is_on),
         .split(is_horizontal: true, left.with(fills: true), right.with(fills: true)).with(fills: true),
         .label(items_line),
      ]
   }

   private func switches(_ is_on: Bool) -> Node
   {
      let has_pipeline = RecruitEdits.has_pipeline(project)
      let name = RecruitEdits.PIPELINE
      let state = (is_on ? "Recruitment is on." : "No recruitment: no item can recruit.") +
                  (has_pipeline ? " The ruleset lists \(name)." : " The ruleset lists no \(name) (Add pipeline).")

      return .row(
         .label(state).with(fills: true),
         .button("Add pipeline") { [weak self] in self?.add_pipeline() }
            .with(tip: "Write a neutral recruit_odds into the ruleset (rate + bonus + status, percent)",
                  enabled: !has_pipeline),
         .button("Enable") { [weak self] in self?.enable() }
            .with(tip: "Give the structure a recruit section", enabled: !is_on && has_pipeline),
         .button("Disable") { [weak self] in self?.disable() }
            .with(tip: "Take the recruit section out", enabled: is_on))
   }

   private func rules(_ section: JsonObject, _ is_on: Bool) -> Node
   {
      let checks = section.integer("checks") ?? 0
      let eggs = (try? EggEdits.takes_eggs(project, .recruit)) ?? false

      return .column([
         .number("Checks", checks > 0 ? checks : RecruitEdits.NEW_CHECKS, 1...RecruitEdits.MAX_CHECKS) { [weak self] in
            self?.set("checks", .int($0))
         },
         .choice("Recruit rate", RecruitEdits.rate_choices(project), section.text("rate"),
                 none: Node.NO_CHOICE) { [weak self] in self?.set("rate", .optional($0)) },
         .choice("Owned battlers", RecruitEdits.OWNED_CHOICES, section["owned"].words) { [weak self] in
            self?.set("owned", .string($0))
         },
         .choice("Item role", RecruitEdits.role_choices(project), section.text("item_role"),
                 none: Node.NO_CHOICE) { [weak self] in self?.set("item_role", .optional($0)) },
         boxes("Keeps", is_on, RecruitEdits.KEEPS, section.texts("keep")) { [weak self] in self?.set_keep($0) },
         boxes("Refusals use the item up", is_on, RecruitEdits.REFUSALS, section.texts("refusal_consumes")) {
            [weak self] in self?.set_refusals($0)
         },
         .check("Eggs may be recruited", eggs) { [weak self] in self?.set_eggs($0) },
      ].map { $0.with(enabled: is_on) })
   }

   /// A check box per choice, which changes the list of the ticked ones.
   private func boxes(_ label: String, _ is_enabled: Bool, _ choices: [String], _ ticked: [String],
                      _ set: @escaping ([String]) -> Void) -> Node
   {
      return .row([.label(label)] + choices.map { choice in
         .check(choice, ticked.contains(choice)) { is_on in
            set(choices.filter { $0 == choice ? is_on : ticked.contains($0) })
         }.with(enabled: is_enabled)
      })
   }

   private func bonuses(_ section: JsonObject, _ is_on: Bool) -> Node
   {
      let given = RecruitEdits.given(project).child("status_bonus")
      let shown = Array(section.child("status_bonus")?.entries ?? JsonObject().entries)

      let table = DataTable.keyed(shown, { (row, column: Column) in
         let tip = given?.has(row.0) == true ? "stated" : "default (the none row's value)"
         return column == .status ? .init(row.0) : .init(row.1.words, enabled: is_on, tip: tip)
      }, commit: { [weak self] in self?.enter_bonus($0.0, $2.trimmed) })
      return Node(.table(table)).with(key: Key.BONUSES, fills: true)
   }

   private func messages(_ section: JsonObject, _ is_on: Bool) -> Node
   {
      let choices = RecruitEdits.message_choices(project)
      let given = section.child("messages")
      let free = section.texts("break_free")

      let moments = RecruitEdits.MOMENTS.map { moment in
         Node.choice(moment, choices, given?.text(moment), none: Node.NO_CHOICE) { [weak self] in
            self?.set_message(moment, $0)
         }.with(enabled: is_on)
      }
      let broken = Node.text("broke free", free.joined(separator: "\(RecruitPanel.MARK) ")) { [weak self] in
         self?.set_break_free($0, before: free)
      }.with(tip: "Message keys by the checks passed (the last one for more), comma separated", enabled: is_on)

      return .column(moments + [broken])
   }

   private var items_line: String
   {
      let items = RecruitEdits.items(project).map { item in
         let call = RecruitEdits.call(project, item)
         return "\(item) (bonus \(call?.bonus ?? "")\(call?.rate.map { ", rate \($0)" } ?? ""))"
      }
      return "Items that recruit: \(BattleEditing.listed(items, none: "none (Content > Items: Recruit)"))"
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func enable() { change("Enable recruitment") { try RecruitEdits.enable(project) } }
   private func disable() { change("Disable recruitment") { try RecruitEdits.disable(project) } }

   private func add_pipeline()
   {
      step("Add recruit_odds")
      {
         try project.edit_ruleset("Add recruit_odds") { try RecruitEdits.add_pipeline(project) }
      }
   }

   private func set(_ field: String, _ value: Json)
   {
      change("Recruit \(field)") { try RecruitEdits.set(project, field, value) }
   }

   private func set_keep(_ kept: [String])
   {
      change("Recruit keep") { try RecruitEdits.set_keep(project, kept) }
   }

   private func set_refusals(_ refused: [String])
   {
      change("Recruit refusal consumes") { try RecruitEdits.set_refusal_consumes(project, refused) }
   }

   private func set_eggs(_ is_on: Bool)
   {
      change("Recruit eggs") { try EggEdits.set_takes_eggs(project, .recruit, "", is_on) }
   }

   /// An empty bonus puts the default back.
   private func enter_bonus(_ status: String, _ text: String)
   {
      guard text.allSatisfy({ $0.isASCII && $0.isNumber }), text.isEmpty || Int(text) != nil else
      {
         refresh()
         return
      }

      change("Recruit status bonus") { try RecruitEdits.set_status_bonus(project, status, Int(text)) }
   }

   private func set_message(_ moment: String, _ key: String?)
   {
      change("Recruit message") { try RecruitEdits.set_message(project, moment, key) }
   }

   private func set_break_free(_ text: String, before: [String])
   {
      let keys = text.split(separator: RecruitPanel.MARK).map { String($0).trimmed }.filter { !$0.isEmpty }

      if keys != before
      {
         change("Recruit break free") { try RecruitEdits.set_break_free(project, keys) }
      }
   }
}
