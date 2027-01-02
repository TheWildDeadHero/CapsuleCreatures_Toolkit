/// Content > Parties, which a game may call its trainers: reward, rank, AI, who is shown for them, and their members.
final class PartiesPanel: EntryPanel
{
   /// The keys of the page's controls.
   enum Control
   {
      static let PRESENTERS = "presenters"
      static let PRESENTER = "presenter_to_add"
      static let MEMBERS = "members"
      static let ADD_MEMBER = "add_member"
      static let REMOVE_MEMBER = "remove_member"

      static func presenter(_ action: String) -> String { "presenter_\(action)" }
      static func member(_ field: String) -> String { "member_\(field)" }
      static func move(_ place: Int) -> String { "member_move_\(place)" }
   }

   private static let PRESENTERS_KEY = "presenters"
   private static let MEMBERS_KEY = "members"
   private static let PASSIVE_KEY = "passive"
   private static let GENES_ROLE = "stat_genes"
   private static let PRESENTERS_HEIGHT = 70.0
   private static let MEMBERS_HEIGHT = 150.0

   /// The party the picked rows are of.
   private var shown: String?
   private var presenter_row: Int?
   private var member_row: Int?
   private var presenter: String?

   override var id: String { "parties" }
   override var kind: String { "parties" }

   override func form(_ entry: JsonObject) -> Node
   {
      if shown != picked
      {
         shown = picked
         presenter_row = nil
         member_row = nil
      }

      return .column(value_rows(entry), presenter_group(entry), member_group(entry), intro_group)
   }

   // -- its values ----------------------------------------------------------------------------------------------------

   private func value_rows(_ entry: JsonObject) -> Node
   {
      let profiles = AiEdits.names(project)
      let first = "\(PartiesPanel.DEFAULT_PROFILE) (\(AiEdits.default_name(project) ?? "none"))"
      let rank = entry.integer("rank") ?? BattleParties.DEFAULT_RANK

      return .column(
         .row(.number("\(word("reward")) (base)", entry.integer("reward") ?? 0,
                      0...BattleChecks.U16_MAX) { [weak self] in self?.set_field("reward", .int($0)) },
              .number("Rank", rank, 0...max(0, project.rank_max)) { [weak self] in
                 self?.set_field("rank", .int($0))
              }),
         .row(.check("the player may escape", entry["escape"].flag != false) { [weak self] is_on in
                 self?.set_field("escape", is_on ? .null : false, label: "Set escape")
              },
              NameChoice.node("AI", [first] + profiles, entry.text("ai") ?? first) { [weak self] name in
                 self?.set_field("ai", .optional(name == first ? nil : name), label: "Set AI profile")
              }))
   }

   /// What the AI list calls the profile of a party that names none.
   private static let DEFAULT_PROFILE = "default"

   // -- who is shown --------------------------------------------------------------------------------------------------

   private func presenter_group(_ entry: JsonObject) -> Node
   {
      let given = entry.texts(PartiesPanel.PRESENTERS_KEY)
      let others = project.names_of("presenters").filter { !given.contains($0) }
      presenter = BattlePanel.kept(presenter, in: others)
      presenter_row = presenter_row.flatMap { given.indices.contains($0) ? $0 : nil } ?? (given.isEmpty ? nil : 0)

      let list = EntryList(given.enumerated().map { ListEntry(String($0.offset), $0.element) },
                           selected: presenter_row.map { String($0) }) { [weak self] in
         self?.presenter_row = Int($0)
         self?.refresh()
      }
      let is_picked = presenter_row != nil
      let has_place = !others.isEmpty && given.count < BattlePresenters.MAX_PRESENTERS

      return .group("\(word("presenter", many: true)) (the first enters first)", .column(
         Node(.list(list)).with(key: Control.PRESENTERS, height: PartiesPanel.PRESENTERS_HEIGHT),
         .row(.choice(word("presenter"), others, presenter) { [weak self] in
                 self?.presenter = $0
                 self?.refresh()
              }.with(key: Control.PRESENTER),
              .button("Add") { [weak self] in self?.attach() }
                 .with(key: Control.presenter("add"), enabled: has_place),
              .button("Remove") { [weak self] in self?.detach(given) }
                 .with(key: Control.presenter("remove"), enabled: is_picked),
              .button("Up") { [weak self] in self?.move_presenter(given, by: -1) }
                 .with(key: Control.presenter("up"), tip: "Enters earlier", enabled: is_picked),
              .button("Down") { [weak self] in self?.move_presenter(given, by: 1) }
                 .with(key: Control.presenter("down"), tip: "Enters later", enabled: is_picked))))
   }

   private func attach()
   {
      if let picked, let presenter
      {
         change("Attach \(word("presenter"))") { try PartyEdits.attach_presenter(project, picked, presenter) }
      }
   }

   private func detach(_ given: [String])
   {
      if let picked, let row = presenter_row
      {
         change("Detach \(word("presenter"))") { try PartyEdits.detach_presenter(project, picked, given[row]) }
      }
   }

   private func move_presenter(_ given: [String], by delta: Int)
   {
      guard let row = presenter_row, given.indices.contains(row + delta) else
      {
         return
      }

      var moved = given
      moved.swapAt(row, row + delta)
      presenter_row = row + delta
      set_field(PartiesPanel.PRESENTERS_KEY, .strings(moved), label: "Reorder \(word("presenter", many: true))")
   }

   // -- its members ---------------------------------------------------------------------------------------------------

   private func member_group(_ entry: JsonObject) -> Node
   {
      let members = entry.array(PartiesPanel.MEMBERS_KEY)?.items ?? []
      member_row = member_row.flatMap { members.isEmpty ? nil : min($0, members.count - 1) }
                   ?? (members.isEmpty ? nil : 0)

      let entries = members.enumerated().map { place, member in
         let (species, level) = (member.object?.get("species", missing: "?").words ?? "?",
                                 member.object?.get("level", missing: "?").words ?? "?")
         return ListEntry(String(place), "\(species)  \(word("level")) \(level)")
      }
      let list = EntryList(entries, selected: member_row.map { String($0) }) { [weak self] in
         self?.member_row = Int($0)
         self?.refresh()
      }
      let has_place = members.count < RecordEdits.party_size(project) && !project.names_of("species").isEmpty

      return .group("Members", .column(
         Node(.list(list)).with(key: Control.MEMBERS, height: PartiesPanel.MEMBERS_HEIGHT),
         .row(.button("Add \(word("creature"))") { [weak self] in self?.add_member(members) }
                 .with(key: Control.ADD_MEMBER, enabled: has_place),
              .button("Remove") { [weak self] in self?.remove_member() }
                 .with(key: Control.REMOVE_MEMBER, enabled: member_row != nil)),
         member_row.flatMap { members[$0].object }.map(member_fields)))
   }

   private func member_fields(_ member: JsonObject) -> Node
   {
      let optional = { [weak self] (title: String, field: String, names: [String]) -> Node in
         NameChoice.node(title, names, .optional(member.text(field)), is_optional: true) {
            self?.set_member(field, .optional($0))
         }.with(key: Control.member(field))
      }
      let most_genes = RecordEdits.role_max(project, PartiesPanel.GENES_ROLE)

      // A slot is written by name; a number, as older data has it, is shown as the name of its slot.
      let slots = PassiveSlotEdits.names(project)
      let given = member.get(PartiesPanel.PASSIVE_KEY, missing: 0)
      let named = given.integer.flatMap { slots.indices.contains($0) ? slots[$0] : nil }
      let slot = named.map(Json.string) ?? given

      return .column(
         .row(NameChoice.node(word("species"), project.names_of("species"), member["species"]) { [weak self] in
                 self?.set_member("species", .optional($0))
              }.with(key: Control.member("species")),
              .number(word("level"), member.integer("level") ?? 1, 1...max(1, project.level_max)) { [weak self] in
                 self?.set_member("level", .int($0))
              }.with(key: Control.member("level")),
              optional(word("item"), "item", project.names_of("items"))),
         .row(NameChoice.node("\(word("passive")) slot", slots, slot) { [weak self] name in
                 if slot != .optional(name)
                 {
                    self?.set_member(PartiesPanel.PASSIVE_KEY, .optional(name))
                 }
              }.with(key: Control.member(PartiesPanel.PASSIVE_KEY)),
              .number(word("genes"), member.integer("genes") ?? 0, 0...max(0, most_genes)) { [weak self] in
                 self?.set_member("genes", .int($0))
              }.with(key: Control.member("genes")),
              optional(word("trait"), "trait", project.names_of("traits"))),
         move_row(member))
   }

   /// A move for each slot; without any, the creature has the last ones it learned.
   private func move_row(_ member: JsonObject) -> Node
   {
      let given = member.array("moves")?.items ?? []
      let shown = (0..<RecordEdits.move_slots(project)).map { given.indices.contains($0) ? given[$0] : .null }
      let moves = project.names_of("moves")

      return .row([.label("\(word("move", many: true)) (none: learnset)")] + shown.indices.map { place in
         NameChoice.node("", moves, shown[place], is_optional: true) { [weak self] name in
            var chosen = shown
            chosen[place] = .optional(name)
            let kept = chosen.filter { !$0.is_null }
            self?.set_member("moves", kept.isEmpty ? .null : .array(JsonArray(kept)))
         }.with(key: Control.move(place))
      })
   }

   /// Changes one field of the picked member; null removes it.
   private func set_member(_ field: String, _ value: Json)
   {
      guard let row = member_row, let members = entry?.array(PartiesPanel.MEMBERS_KEY)?.copy(),
            let member = members.items.indices.contains(row) ? members[row].object : nil,
            value.is_null ? member.has(field) : member[field] != value else
      {
         return
      }

      member.set(field, value.is_null ? nil : value)
      set_field(PartiesPanel.MEMBERS_KEY, .array(members), label: "Edit members")
   }

   /// Adds the first species, at the level of the party's last member.
   private func add_member(_ members: [Json])
   {
      guard let picked, let species = project.names_of("species").first else
      {
         return
      }

      let last = members.last?.object?.integer("level") ?? 1
      let level = (1...max(1, project.level_max)).contains(last) ? last : 1

      change("Add member")
      {
         try PartyEdits.add_member(project, picked, species, level)
         member_row = members.count
      }
   }

   private func remove_member()
   {
      if let picked, let row = member_row
      {
         change("Remove member") { try PartyEdits.remove_member(project, picked, row) }
      }
   }

   // -- its intro -----------------------------------------------------------------------------------------------------

   private var intro_group: Node
   {
      let text: String

      do
      {
         text = try PresenterPreview.intro(project, party: picked ?? "").joined(separator: "\n")
      }
      catch
      {
         text = "(no intro: \(words(for: error)))"
      }

      return .group("Intro (first \(word("format")), foe side)", .label(text))
   }
}
