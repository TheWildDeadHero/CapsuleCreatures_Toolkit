//! Checks how deep scripts call one another.

use std::collections::{HashMap, HashSet, VecDeque};

use super::Compiler;

/// The scripts each script reaches in one way.
pub(super) type Reached = HashMap<String, HashSet<String>>;

/// Finds the groups of scripts that reach one another, each after the groups it reaches. Without recursion, so a long
/// chain of scripts is no problem.
struct Groups<'g> {
   edges: &'g [Vec<usize>],
   index: Vec<Option<usize>>,
   low: Vec<usize>,
   is_open: Vec<bool>,
   open: Vec<usize>,
   next: usize,
   found: Vec<Vec<usize>>,
}

impl<'g> Groups<'g> {
   fn find(edges: &'g [Vec<usize>]) -> Vec<Vec<usize>> {
      let count = edges.len();
      let mut groups = Self {
         edges,
         index: vec![None; count],
         low: vec![0; count],
         is_open: vec![false; count],
         open: Vec::new(),
         next: 0,
         found: Vec::new(),
      };

      for root in 0..count {
         if groups.index[root].is_none() {
            groups.walk(root);
         }
      }

      groups.found
   }

   fn enter(&mut self, script: usize) {
      self.index[script] = Some(self.next);
      self.low[script] = self.next;
      self.next += 1;
      self.open.push(script);
      self.is_open[script] = true;
   }

   fn walk(&mut self, root: usize) {
      let edges = self.edges;
      let mut work = vec![(root, 0)];
      self.enter(root);

      while let Some((script, at)) = work.pop() {
         if let Some(&next) = edges[script].get(at) {
            work.push((script, at + 1));

            match self.index[next] {
               None => {
                  self.enter(next);
                  work.push((next, 0));
               }
               Some(index) if self.is_open[next] => self.low[script] = self.low[script].min(index),
               Some(_) => {}
            }

            continue;
         }

         if self.index[script] == Some(self.low[script]) {
            self.close(script);
         }

         if let Some(&(parent, _)) = work.last() {
            self.low[parent] = self.low[parent].min(self.low[script]);
         }
      }
   }

   fn close(&mut self, first: usize) {
      let mut group = Vec::new();

      while let Some(script) = self.open.pop() {
         self.is_open[script] = false;
         group.push(script);

         if script == first {
            break;
         }
      }

      self.found.push(group);
   }
}

/// The way back from a script to another inside a group: the scripts on it, the first one included.
fn way_back(edges: &[Vec<usize>], members: &HashSet<usize>, from: usize, to: usize) -> Vec<usize> {
   let mut before: HashMap<usize, Option<usize>> = HashMap::from([(from, None)]);
   let mut waiting = VecDeque::from([from]);

   while !before.contains_key(&to)
      && let Some(current) = waiting.pop_front()
   {
      for &next in edges[current].iter().filter(|next| members.contains(next)) {
         before.entry(next).or_insert_with(|| {
            waiting.push_back(next);
            Some(current)
         });
      }
   }

   let mut way = Vec::new();
   let mut current = before.get(&to).copied().flatten();

   while let Some(script) = current {
      way.push(script);
      current = before.get(&script).copied().flatten();
   }

   way.reverse();
   way
}

impl Compiler<'_> {
   /// Reports scripts that call themselves and scripts that call deeper than the stack. A script that goes on in
   /// another leaves its frame to it: that adds no depth, and a circle of such scripts is no recursion.
   pub(super) fn check_calls(&mut self, calls: &Reached) {
      let scripts = &self.declarations.scripts;
      let names: Vec<String> = scripts.keys().cloned().collect();
      let numbers = |reached: Option<&HashSet<String>>| -> Vec<usize> {
         let found = reached.into_iter().flatten();
         let mut sorted: Vec<&String> = found.collect();
         sorted.sort_unstable();
         sorted
            .into_iter()
            .filter_map(|name| scripts.get_index_of(name))
            .collect()
      };
      let called: Vec<Vec<usize>> = names.iter().map(|name| numbers(calls.get(name))).collect();
      let followed: Vec<Vec<usize>> = names.iter().map(|name| numbers(self.jumps.get(name))).collect();
      let edges: Vec<Vec<usize>> = names
         .iter()
         .map(|name| {
            let both: HashSet<String> = [calls.get(name), self.jumps.get(name)]
               .into_iter()
               .flatten()
               .flatten()
               .cloned()
               .collect();
            numbers(Some(&both))
         })
         .collect();
      let mut depth = vec![0; names.len()];

      for group in Groups::find(&edges) {
         let members: HashSet<usize> = group.iter().copied().collect();

         if group.len() > 1 || edges[group[0]].contains(&group[0]) {
            self.report_recursion(&names, &called, &edges, &group, &members);
         }

         let deepest = group
            .iter()
            .flat_map(|&script| {
               let called = called[script].iter().map(|&next| (next, 1));
               called.chain(followed[script].iter().map(|&next| (next, 0)))
            })
            .filter(|(next, _)| !members.contains(next))
            .map(|(next, more)| depth[next] + more)
            .fold(1, i64::max);

         for script in group {
            depth[script] = deepest;
         }
      }

      let most = self.inputs.settings.stack_depth;

      for (name, depth) in names.iter().zip(depth) {
         if depth > most {
            let place = self.declarations.scripts[name].place.clone();
            self.error(
               &place,
               format!("script {name} calls {depth} deep; the VM stack holds {most} (stack_depth)"),
            );
         }
      }
   }

   /// Reports a circle of scripts when one of its ways is a call.
   fn report_recursion(
      &mut self,
      names: &[String],
      called: &[Vec<usize>],
      edges: &[Vec<usize>],
      group: &[usize],
      members: &HashSet<usize>,
   ) {
      let mut sorted = group.to_vec();
      sorted.sort_unstable_by_key(|&script| &names[script]);
      let caller = sorted.iter().find_map(|&script| {
         Some((
            script,
            *called[script].iter().find(|next| members.contains(next))?,
         ))
      });
      let Some((script, inner)) = caller else {
         return;
      };
      let mut path = vec![script];
      path.extend(way_back(edges, members, inner, script));
      path.push(script);
      let path: Vec<&str> = path.into_iter().map(|script| names[script].as_str()).collect();
      let place = self.declarations.scripts[&names[script]].place.clone();
      self.error(
         &place,
         format!(
            "recursion: {} (scripts may not call themselves, directly or indirectly; a goto to a script adds no \
             depth)",
            path.join(" -> ")
         ),
      );
   }
}
