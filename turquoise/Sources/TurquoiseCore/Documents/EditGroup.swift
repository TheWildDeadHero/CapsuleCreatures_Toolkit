/// One undo step across several documents: every edit made while the group is open joins it, and undoing or redoing
/// any of its documents does so in all of them, whole.
public final class EditGroup
{
   /// The group edits join now, or nil. Documents belong to one thread, the user interface's.
   nonisolated(unsafe) private static var open_group: EditGroup?

   /// What the step is called.
   public let label: String

   /// Documents with a step in the group, in the order of their first one.
   private var members: [Document] = []

   /// Steps made in the group, oldest first.
   private var made: [(document: Document, step: EditStep)] = []

   /// What outside the members follows the group: the work that undoes it and that does it again.
   private var followers: [(undo: () -> Void, redo: () -> Void)] = []

   /// Each member's unsaved state before its first step in the group.
   private var was_dirty: [ObjectIdentifier: Bool] = [:]

   private init(label: String)
   {
      self.label = label
   }

   /// The group edits join now, or nil outside `run`.
   static var current: EditGroup? { open_group }

   /// Lets something that is no document, such as the text of an open script, follow the group: `undo` and `redo` run
   /// after the members' own step. Outside a group nothing follows.
   static func follow(undo: @escaping () -> Void, redo: @escaping () -> Void)
   {
      open_group?.followers.append((undo, redo))
   }

   /// Runs changes as one undo step. A group inside another one joins it. When the changes throw, the steps they made
   /// are reverted.
   public static func run(_ label: String, _ changes: () throws -> Void) throws
   {
      let outer = open_group
      let group = outer ?? EditGroup(label: label)
      let mark = group.made.count
      let follower_mark = group.followers.count
      open_group = group
      defer { open_group = outer }

      do
      {
         try changes()
      }
      catch
      {
         group.followers[follower_mark...].reversed().forEach { $0.undo() }
         group.followers.removeLast(group.followers.count - follower_mark)
         group.roll_back(to: mark)
         throw error
      }

      if outer == nil
      {
         group.commit()
      }
   }

   private func is_member(_ document: Document) -> Bool { members.contains { $0 === document } }

   /// Notes a step a document made inside the group.
   func record(_ document: Document, _ step: EditStep)
   {
      if !is_member(document)
      {
         members.append(document)
      }

      let key = ObjectIdentifier(document)
      was_dirty[key] = was_dirty[key] ?? document.dirty
      made.append((document, step))
   }

   /// Undoes (or redoes) the group in every member, and says whether a document changed.
   func step(forward: Bool) -> Bool
   {
      for member in members
      {
         // Steps this member made after the group's come off first: they are newer, so the walk ends.
         while member.history(forward: forward).contains(where: { $0.group === self }),
               member.history(forward: forward).last?.group !== self
         {
            guard forward ? member.redo() : member.undo() else
            {
               break
            }
         }
      }

      var changed: [Document] = []

      for member in forward ? members : members.reversed()
      {
         // A member may hold several steps of the group (one per edit): all of them go.
         while let newest = member.history(forward: forward).last, newest.group === self
         {
            member.swap_step(forward: forward)

            if !changed.contains(where: { $0 === member })
            {
               changed.append(member)
            }
         }
      }

      changed.forEach { $0.restore(unsaved: true) }

      if !changed.isEmpty
      {
         forward ? followers.forEach { $0.redo() } : followers.reversed().forEach { $0.undo() }
      }

      return !changed.isEmpty
   }

   /// Settles the history of every member once the outermost group ends without an error.
   private func commit()
   {
      members.forEach { $0.settle() }
      was_dirty = [:]

      // The steps belong to the documents' histories now.
      made = []
   }

   /// Reverts the steps made since a mark, newest first, as if they had not happened.
   private func roll_back(to mark: Int)
   {
      var reverted: [Document] = []

      while made.count > mark
      {
         let (document, step) = made.removeLast()

         if document.revert_step(step), !reverted.contains(where: { $0 === document })
         {
            reverted.append(document)
         }
      }

      members.removeAll { member in !made.contains { $0.document === member } }

      for document in reverted
      {
         // A document left without a step in the group is unsaved only if it was before its first one.
         let dirty = is_member(document) || was_dirty[ObjectIdentifier(document)] ?? false
         document.restore(unsaved: dirty)
      }
   }

   /// The documents to save with one of them, so that no step over several files is saved in part: itself, then every
   /// unsaved document that shares a step with it, and theirs in turn.
   static func saved_together(with document: Document) -> [Document]
   {
      var found = [document]
      var index = 0

      while index < found.count
      {
         let steps = found[index].history(forward: false) + found[index].history(forward: true)

         for member in steps.compactMap(\.group).flatMap(\.members)
            where member.dirty && !found.contains(where: { $0 === member })
         {
            found.append(member)
         }

         index += 1
      }

      return found
   }

   /// Drops groups from their members' histories, each whole, with every step below it: those would bring back a part
   /// of the group. The groups of the steps dropped with them go the same way.
   static func drop_through(forward: Bool, _ groups: [EditGroup])
   {
      var pending = groups
      var done: Set<ObjectIdentifier> = []

      while let group = pending.popLast()
      {
         guard done.insert(ObjectIdentifier(group)).inserted else
         {
            continue
         }

         for member in group.members
         {
            let steps = member.history(forward: forward)

            if let last = steps.lastIndex(where: { $0.group === group })
            {
               pending += steps[...last].compactMap(\.group)
               member.drop_steps(forward: forward, count: last + 1)
            }
         }
      }
   }
}
