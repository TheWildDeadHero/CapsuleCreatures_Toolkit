//! One undo step across several documents.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::document::{Document, DocumentRef};
use crate::error::Outcome;

thread_local! {
   /// The group edits join now. Documents belong to the user interface's thread.
   static OPEN_GROUP: RefCell<Option<Rc<EditGroup>>> = const { RefCell::new(None) };
}

/// A step a document made inside a group.
struct Made {
   document: DocumentRef,
   step: u64,
}

/// What a group calls when it is undone, redone or rolled back.
type Hook = Rc<dyn Fn()>;

/// When a group calls a hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
   /// Each time the group is undone.
   Undone,
   /// Each time the group is redone.
   Redone,
   /// Once, if the steps made so far are reverted because later changes were refused.
   RolledBack,
}

/// Every edit made while the group is open joins it, and undoing or redoing any of its documents does so in all of
/// them, whole.
#[derive(Default)]
pub(super) struct EditGroup {
   /// Documents with a step in the group, in the order of their first one.
   members: RefCell<Vec<Weak<Document>>>,
   /// Steps made in the group, oldest first; empty once the group has ended.
   made: RefCell<Vec<Made>>,
   /// Each member's unsaved state before its first step in the group; empty once the group has ended.
   was_dirty: RefCell<Vec<(DocumentRef, bool)>>,
   /// What to call, with the number of steps there were when it was given.
   hooks: RefCell<Vec<(When, usize, Hook)>>,
}

/// Makes the open group call something when it is undone, redone or rolled back: state beside the documents that
/// has to follow them. Without an open group nothing is kept.
pub fn on_group(when: When, action: impl Fn() + 'static) {
   if let Some(open) = current_group() {
      let mark = open.made.borrow().len();
      open.hooks.borrow_mut().push((when, mark, Rc::new(action)));
   }
}

/// The group edits join now, or none outside [`group`].
pub(super) fn current_group() -> Option<Rc<EditGroup>> {
   OPEN_GROUP.with_borrow(Clone::clone)
}

/// Runs changes to several documents as one undo step, named by the first of its edits. A group inside another one
/// joins it. When the changes are refused, the steps they made are reverted.
pub fn group<T>(changes: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
   let outer = current_group();
   let open = outer.clone().unwrap_or_default();
   let mark = open.made.borrow().len();
   OPEN_GROUP.set(Some(open.clone()));
   let result = changes();
   OPEN_GROUP.set(outer.clone());

   if result.is_err() {
      open.roll_back(mark);
   }

   if outer.is_none() {
      open.commit();
   }

   result
}

impl EditGroup {
   /// Notes a step a document made inside the group.
   pub fn record(&self, document: &DocumentRef, step: u64) {
      if !self.members().iter().any(|member| Rc::ptr_eq(member, document)) {
         self.members.borrow_mut().push(Rc::downgrade(document));
      }

      if !self
         .was_dirty
         .borrow()
         .iter()
         .any(|(known, _)| Rc::ptr_eq(known, document))
      {
         self
            .was_dirty
            .borrow_mut()
            .push((document.clone(), document.is_dirty()));
      }

      self.made.borrow_mut().push(Made {
         document: document.clone(),
         step,
      });
   }

   /// The documents with a step in the group.
   pub fn members(&self) -> Vec<DocumentRef> {
      self.members.borrow().iter().filter_map(Weak::upgrade).collect()
   }

   /// Undoes (or redoes) the group in every member. Tells whether a document changed.
   pub fn step(self: &Rc<Self>, forward: bool) -> bool {
      let mut members = self.members();

      for member in &members {
         // Steps this member made after the group's come off first: they are newer, so the walk ends.
         while member
            .history(forward)
            .borrow()
            .iter()
            .any(|step| step.is_in(self))
            && !member.is_next(forward, self)
         {
            if !(if forward { member.redo() } else { member.undo() }) {
               break;
            }
         }
      }

      if !forward {
         members.reverse();
      }

      let mut any_changed = false;

      for member in &members {
         let mut changed = false;

         // A member may hold several steps of the group (one per edit): all of them go.
         while member.is_next(forward, self) {
            member.swap_step(forward);
            changed = true;
         }

         if changed {
            member.set_state(true);
            any_changed = true;
         }
      }

      if any_changed {
         self.call(if forward { When::Redone } else { When::Undone });
      }

      any_changed
   }

   fn call(&self, when: When) {
      let wanted: Vec<Hook> = self
         .hooks
         .borrow()
         .iter()
         .filter(|(own, ..)| *own == when)
         .map(|(.., hook)| hook.clone())
         .collect();
      wanted.iter().for_each(|hook| hook());
   }

   /// Settles the history of every member once the outermost group ends.
   fn commit(&self) {
      let mut settled: Vec<DocumentRef> = Vec::new();

      for made in self.made.take() {
         if !settled
            .iter()
            .any(|document| Rc::ptr_eq(document, &made.document))
         {
            made.document.settle();
            settled.push(made.document);
         }
      }

      self.was_dirty.take();
   }

   /// Reverts the steps made since a mark, newest first, as if they had not happened.
   fn roll_back(&self, mark: usize) {
      let undone = self.made.borrow_mut().split_off(mark);
      let mut reverted: Vec<DocumentRef> = Vec::new();

      for made in undone.into_iter().rev() {
         let is_new = !reverted
            .iter()
            .any(|document| Rc::ptr_eq(document, &made.document));

         if made.document.revert_step(made.step) && is_new {
            reverted.push(made.document);
         }
      }

      let has_step = |document: &DocumentRef| {
         self
            .made
            .borrow()
            .iter()
            .any(|made| Rc::ptr_eq(&made.document, document))
      };
      self
         .members
         .borrow_mut()
         .retain(|member| member.upgrade().is_some_and(|found| has_step(&found)));

      // What was given after the mark belongs to the part reverted; the newest goes first.
      let (kept, late): (Vec<_>, Vec<_>) = self
         .hooks
         .take()
         .into_iter()
         .partition(|(when, at, _)| *when != When::RolledBack || *at <= mark);
      self.hooks.replace(kept);
      late.iter().rev().for_each(|(.., hook)| hook());

      for document in reverted {
         // A document left without a step in the group is unsaved only if it was before its first one.
         let before = self
            .was_dirty
            .borrow()
            .iter()
            .any(|(known, dirty)| *dirty && Rc::ptr_eq(known, &document));
         let stays = has_step(&document);

         if !stays {
            self
               .was_dirty
               .borrow_mut()
               .retain(|(known, _)| !Rc::ptr_eq(known, &document));
         }

         document.set_state(stays || before);
      }
   }
}

/// Drops groups from their members' histories, each whole, with every step below it: those would bring back a part of
/// the group. The groups of the steps dropped with them go the same way.
pub(super) fn drop_through(forward: bool, groups: Vec<Rc<EditGroup>>) {
   let mut pending = groups;
   let mut done: Vec<Rc<EditGroup>> = Vec::new();

   while let Some(group) = pending.pop() {
      if done.iter().any(|seen| Rc::ptr_eq(seen, &group)) {
         continue;
      }

      for member in group.members() {
         let mut steps = member.history(forward).borrow_mut();

         if let Some(last) = steps.iter().rposition(|step| step.is_in(&group)) {
            pending.extend(steps.drain(..=last).filter_map(|step| step.group));
         }
      }

      done.push(group);
   }
}
