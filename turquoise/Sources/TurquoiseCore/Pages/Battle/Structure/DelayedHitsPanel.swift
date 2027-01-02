/// The delayed hits: what a hit that lands some turns after its move takes from the time of use.
final class DelayedHitsPanel: RecordListPanel
{
   /// The words of the page's controls.
   enum Label
   {
      static let AT_USE = "Taken on use"
      static let ACCURACY = "Accuracy when it lands"
      static let MISS = "A miss says"
   }

   override var id: String { "delayed_hits" }
   override var title: String { "Delayed hits" }
   override var record_word: String { "delayed hit" }
   override var names: [String] { DelayedHitEdits.names(project) }

   override var note: String
   {
      return "A move's `delay_hit WHO TURNS NAME;` keeps a snapshot of its user at the target's position; when it " +
             "lands (the end-of-turn phase delayed), the move's land phase `damage;` works the hit out through the " +
             "damage pipeline. The record says what the landing takes from the time of use, whether the hit has a " +
             "type and may be critical, and its accuracy check when it lands."
   }

   override func form(_ name: String) throws -> Node
   {
      guard let row = try DelayedHitEdits.rows(project).first(where: { $0.name == name }) else
      {
         return .column()
      }

      let project = project
      let flags = row.flags.entries.map { flag, is_on in
         Node.check(flag, is_on) { [weak self] value in
            self?.set { try DelayedHitEdits.set_flag(project, $0, flag, value) }
         }
      }
      let messages = DelayedHitEdits.message_choices(project)

      return .column(
         .ticks(Label.AT_USE, DelayedHitEdits.AT_USE, row.at_use)
         { [weak self] names in
            self?.set { try DelayedHitEdits.set_at_use(project, $0, names) }
         },
         .row([.label("Flags")] + flags),
         .row(.number(Label.ACCURACY, row.accuracy, 0...DelayedHitEdits.MAX_ACCURACY)
              { [weak self] value in
                 self?.set { try DelayedHitEdits.set_accuracy(project, $0, value) }
              },
              .label(row.accuracy == 0 ? "no check" : "", .muted)),
         .choice(Label.MISS, messages.contains(row.miss_message) ? messages : messages + [row.miss_message],
                 row.miss_message)
         { [weak self] message in
            self?.set { try DelayedHitEdits.set_miss_message(project, $0, message) }
         },
         .label(used_by(name, row.users), .muted))
   }

   override func insert(_ name: String, at place: Int?) throws
   {
      try DelayedHitEdits.add(project, name, at: place)
   }

   override func remove(_ name: String) throws { try DelayedHitEdits.remove(project, name) }

   override func rename(_ name: String, to new: String) throws
   {
      try DelayedHitEdits.rename(project, name, to: new)
   }

   override func move(_ name: String, by delta: Int) throws
   {
      try DelayedHitEdits.move(project, name, by: delta)
   }
}

extension RecordListPanel
{
   /// The line that says what names a record.
   func used_by(_ name: String, _ users: [String]) -> String
   {
      return "\(name) is used by: \(users.isEmpty ? "nothing" : users.joined(separator: ", "))"
   }
}
