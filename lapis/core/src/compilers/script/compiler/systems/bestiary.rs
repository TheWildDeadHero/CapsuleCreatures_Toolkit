//! The names of the bestiary the dex statements take.

use super::*;

/// A kind of names of the bestiary.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Space {
   Entry,
   Parameter,
   Area,
   Dex,
   /// A parameter or a function.
   Subject,
   SaveParameter,
}

impl Space {
   fn word(self) -> &'static str {
      match self {
         Self::Entry => "entry",
         Self::Parameter => "parameter",
         Self::Area => "area",
         Self::Dex => "dex",
         Self::Subject => "parameter or function",
         Self::SaveParameter => "save parameter",
      }
   }
}

/// The names a kind of dex statement takes, by operand; an operand without any takes a number.
pub(super) const DEX_SPACES: [(&str, &[Space]); 13] = [
   ("param", &[Space::Entry, Space::Parameter]),
   ("area", &[Space::Entry, Space::Area]),
   ("number", &[Space::Dex, Space::Entry]),
   ("tier", &[Space::Entry, Space::Area]),
   ("shown", &[Space::Entry, Space::Subject]),
   ("held item", &[Space::Entry]),
   ("held chance", &[Space::Entry]),
   ("raise", &[Space::Entry, Space::SaveParameter]),
   ("research points", &[Space::Entry]),
   ("research level", &[Space::Entry]),
   ("in subregion", &[Space::Entry]),
   ("in region", &[Space::Entry]),
   ("in world", &[Space::Entry]),
];

impl Compiler<'_> {
   /// The number of a name in a kind of the bestiary's names, or the names there.
   fn bestiary_number(&self, space: Space, name: &str) -> Result<i64, Vec<String>> {
      let Some(bestiary) = &self.inputs.bestiary else {
         return Err(Vec::new());
      };
      let tables = match space {
         Space::Entry => vec![&bestiary.entries],
         Space::Parameter => vec![&bestiary.parameters],
         Space::Area => vec![&bestiary.areas],
         Space::Dex => vec![&bestiary.dexes],
         Space::Subject => vec![&bestiary.parameters, &bestiary.functions],
         Space::SaveParameter => vec![&bestiary.save_parameters],
      };

      match tables.iter().rev().find_map(|table| table.get(name)) {
         Some(number) => Ok(*number),
         None => {
            let mut names: Vec<String> = Vec::new();

            for name in tables.iter().flat_map(|table| table.keys()) {
               if !names.contains(name) {
                  names.push(name.clone());
               }
            }

            Err(names)
         }
      }
   }

   /// An operand of a dex statement: a name of the bestiary as its number; any other operand as it is.
   pub(super) fn dex_operand(
      &mut self,
      operand: &Operand,
      space: Option<Space>,
      kind: &str,
      place: &Place,
   ) -> Operand {
      let bestiary = self.inputs.bestiary.as_ref();
      let is_known = |name: &String| {
         self.declarations.constants.contains_key(name)
            || bestiary.is_some_and(|bestiary| bestiary.constants.contains_key(name))
      };
      let name = match &operand.value {
         Value::Bestiary(name) => name,
         Value::Constant(name) if bestiary.is_some() && !is_known(name) => name,
         _ => return operand.clone(),
      };
      let shown = repr_text(name);
      let number = match space {
         _ if bestiary.is_none() => Err(format!(
            "dex {kind}: {shown} names a bestiary id, but the compile knows no bestiary (the manifest's \
             \"bestiary\" or --bestiary)"
         )),
         None => Err(format!(
            "dex {kind}: this operand takes a number, not the name {shown}"
         )),
         Some(space) => self.bestiary_number(space, name).map_err(|known| {
            let known = names_or(&known, "the bestiary declares none");
            format!("dex {kind}: unknown {} {shown} ({known})", space.word())
         }),
      };
      let number = number.unwrap_or_else(|message| {
         self.error(place, message);
         0
      });
      Operand::number(&operand.place, number)
   }
}
