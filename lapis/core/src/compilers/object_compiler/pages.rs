//! The pages of an object: what it is under which conditions.

use super::*;

impl<'a> ObjectCompiler<'a> {
   /// Compiles an object's pages; answers whether one uses self switches.
   pub(super) fn pages(
      &mut self,
      source: &Json,
      motion: Motion,
      own: (usize, i64),
      place: &str,
   ) -> Outcome<bool> {
      let pages = match source.get("pages") {
         None => &[][..],
         Some(Json::Array(pages)) if pages.len() <= MAX_OBJECT_PAGES => pages,
         Some(_) => refuse!("{place}: pages must be a list of at most {MAX_OBJECT_PAGES}"),
      };
      let mut uses_self = false;

      for (i, source) in pages.iter().enumerate() {
         let at = format!("{place} page {}", i + 1);
         check_keys(Some(source), PAGE_KEYS, &at)?;
         let page = self.page(source, motion, &at)?;
         uses_self |= page.self_mask != 0;
         uses_self |= page.fields & page_fields::HIDDEN == 0 && self.uses_self(source);
         let replaces = |field: i64| page.fields & field != 0;
         let trigger = if replaces(page_fields::TRIGGER) {
            page.trigger
         } else {
            own.0
         };
         let script = if replaces(page_fields::SCRIPT) {
            page.script
         } else {
            own.1
         };

         if !replaces(page_fields::HIDDEN) {
            check_runs(trigger, script, &at)?;
         }

         self.out.pages.push(page);
      }

      Ok(uses_self)
   }

   pub(super) fn count_parallel(&mut self, trigger: usize, first_page: usize, place: &str) -> Outcome<()> {
      let name = repr_text(self.map);
      let pages = &self.out.pages;
      let turns_parallel =
         |page: &ObjectPage| page.fields & page_fields::TRIGGER != 0 && page.trigger == PARALLEL;

      if trigger == PARALLEL || pages[first_page..].iter().any(turns_parallel) {
         self.parallel += 1;

         if self.parallel > MAX_PARALLEL {
            refuse!(
               "{place}: map {name} has more than {MAX_PARALLEL} objects that can be parallel \
                (overworld::kMaxParallel)"
            );
         }
      }

      if pages.len() > MAX_PAGES {
         refuse!("map {name}: {} object pages; at most {MAX_PAGES}", pages.len());
      }

      Ok(())
   }

   /// An object's switches are the next bits of the world's set.
   pub(super) fn take_self_switches(&mut self) -> Outcome<i64> {
      let base = *self.self_bits;
      *self.self_bits += SELF_SWITCHES.len() as i64;

      if *self.self_bits > MAX_SELF_BITS {
         refuse!("too many objects with self switches in the world");
      }

      Ok(base)
   }

   pub(super) fn page(&mut self, source: &Json, base: Motion, place: &str) -> Outcome<ObjectPage> {
      let mut page = self.conditions(source, place)?;
      let Some(is_hidden) = source.get("hidden").map_or(Some(false), Json::as_bool) else {
         refuse!("{place}: hidden must be true or false");
      };

      if is_hidden {
         let entries = source.as_object().into_iter().flat_map(|entries| entries.keys());
         let mut extra: Vec<&str> = entries.map(String::as_str).collect();
         extra.retain(|key| !["when", "hidden"].contains(key));
         extra.sort_unstable();

         if !extra.is_empty() {
            refuse!("{place}: a hidden page sets nothing else ({})", extra.join(", "));
         }

         page.fields = page_fields::HIDDEN;
         return Ok(page);
      }

      if let Some(named) = source.get("sprite") {
         page.sprite_key = sprite(Some(named), place)?;
         page.fields |= page_fields::SPRITE;
      }

      if let Some(script) = source.get("script") {
         page.script = self
            .names
            .scripts
            .script(Some(script), &format!("{place} script"))?;
         page.fields |= page_fields::SCRIPT;
      }

      if ["movement", "range", "route", "movement_args"]
         .iter()
         .any(|key| source.has(key))
      {
         page.motion = self.motion(source, place, Some(base))?;
         page.fields |= page_fields::MOVEMENT;
      }

      if let Some(facing) = source.get("facing") {
         page.facing = read_facing(facing, &format!("{place} facing"))?;
         page.fields |= page_fields::FACING;
      }

      if let Some(trigger) = source.get("trigger") {
         page.trigger = read_trigger(trigger, &format!("{place} trigger"))?;
         page.fields |= page_fields::TRIGGER;
      }

      if source.has("speed") || source.has("frequency") {
         page.pace = read_pace(source, place)?;
         page.fields |= page_fields::MOTION;
      }

      if let Some(options) = source.get("options") {
         page.options = read_options(Some(options), place)?;
         page.fields |= page_fields::OPTIONS;
      }

      if page.fields == 0 {
         refuse!("{place}: changes nothing (give a field to replace, or hidden)");
      }

      Ok(page)
   }

   /// A page that replaces nothing yet, with its conditions.
   fn conditions(&self, source: &Json, place: &str) -> Outcome<ObjectPage> {
      let scripts = self.names.scripts;
      let Some(when) = source.given("when") else {
         refuse!("{place}: needs conditions (\"when\"); the object's own fields are the page without any");
      };
      let at = format!("{place} when");
      check_keys(Some(when), WHEN_KEYS, &at)?;
      let flag = match when.get("flag") {
         Some(flag) => scripts.flag(Some(flag), &format!("{at} flag"))?,
         None => NO_CONDITION,
      };
      let (mut variable, mut value, mut condition) = (NO_CONDITION, 0, 0);

      if when.has("var") {
         let known = scripts.variable(when.get("var"), &format!("{at} var"))?;
         value = integer(when.get("value"), MIN_VALUE, MAX_VALUE, &format!("{at} value"))?;
         let Some(equal) = when.get("equal").map_or(Some(false), Json::as_bool) else {
            refuse!("{at}: equal must be true or false");
         };
         let (lowest, highest) = (known.lowest, known.highest);

         if value > highest || equal && value < lowest {
            refuse!(
               "{at}: {} ({lowest}..{highest}) can never {} {value}",
               when.text("var").unwrap_or_default(),
               if equal { "equal" } else { "reach" }
            );
         }

         variable = known.id;
         condition = if equal { VARIABLE_EQUAL } else { 0 };
      } else if when.has("value") || when.has("equal") {
         refuse!("{at}: value and equal need var");
      }

      let letter = |value: &Json| word(Some(value), &SELF_SWITCHES);
      let switches: Option<Vec<usize>> = match when.get("self") {
         None => Some(Vec::new()),
         Some(Json::Array(letters)) => letters.iter().map(letter).collect(),
         Some(one) => letter(one).map(|at| vec![at]),
      };
      let Some(switches) = switches else {
         refuse!("{at}: self takes A, B, C or D (or a list of them)");
      };
      let self_mask = switches.iter().fold(0, |mask, at| mask | 1 << at);

      if flag == NO_CONDITION && variable == NO_CONDITION && self_mask == 0 {
         refuse!("{at}: give a flag, a var or self switches");
      }

      Ok(ObjectPage {
         flag,
         variable,
         value,
         condition,
         self_mask,
         script: NO_CONDITION,
         pace: DEFAULT_SPEED | DEFAULT_FREQUENCY << HIGH_HALF_SHIFT,
         options: DEFAULT_OPTIONS,
         ..ObjectPage::default()
      })
   }
}
