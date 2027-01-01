//! What a button or a tool is for, so that each desktop shows its own icon and keys for it.

/// What a command does, where desktops have an icon for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
   /// Something else: it shows its text.
   #[default]
   None,
   /// Adds an entry to a list.
   Add,
   /// Adds a copy of an entry.
   Duplicate,
   /// Gives an entry another name.
   Rename,
   /// Takes an entry away.
   Remove,
   /// Moves an entry towards the start.
   Up,
   /// Moves an entry towards the end.
   Down,
   /// Empties a value.
   Clear,
   /// Chooses a file.
   Browse,
   /// Starts a playback.
   Play,
   /// Ends a playback.
   Stop,
   /// Goes to the first frame.
   First,
   /// Goes a frame back.
   Previous,
   /// Goes a frame on.
   Next,
   /// Paints.
   Paint,
   /// Paints a rectangle.
   Rectangle,
   /// Fills an area.
   Fill,
   /// Empties cells.
   Empty,
   /// Takes paint away.
   Erase,
   /// Picks up what is under the mouse.
   Pick,
   /// Marks areas of a map.
   Area,
   /// Places events.
   Event,
   /// Places objects.
   Object,
   /// Paints what replaces a part of a map.
   Override,
}

/// The tools of the map, by their ids.
const TOOLS: [(&str, Role); 10] = [
   ("tool:paint", Role::Paint),
   ("tool:rectangle", Role::Rectangle),
   ("tool:fill", Role::Fill),
   ("tool:clear", Role::Empty),
   ("tool:erase", Role::Erase),
   ("tool:pick", Role::Pick),
   ("tool:encounters/area", Role::Area),
   ("tool:events/events", Role::Event),
   ("tool:objects/objects", Role::Object),
   ("tool:overrides/overrides", Role::Override),
];

/// Whole labels.
const LABELS: [(&str, Role); 22] = [
   ("New", Role::Add),
   ("Add", Role::Add),
   ("+", Role::Add),
   ("Copy", Role::Duplicate),
   ("Duplicate", Role::Duplicate),
   ("Rename", Role::Rename),
   ("Delete", Role::Remove),
   ("Remove", Role::Remove),
   ("Remove selected", Role::Remove),
   ("-", Role::Remove),
   ("Up", Role::Up),
   ("Down", Role::Down),
   ("Clear", Role::Clear),
   ("Clear value", Role::Clear),
   ("Choose", Role::Browse),
   ("Browse", Role::Browse),
   ("...", Role::Browse),
   ("Play", Role::Play),
   ("Stop", Role::Stop),
   ("|<", Role::First),
   ("<", Role::Previous),
   (">", Role::Next),
];

/// First words of labels that name what is added or taken away.
const VERBS: [(&str, Role); 4] = [
   ("Add ", Role::Add),
   ("New ", Role::Add),
   ("Remove ", Role::Remove),
   ("Delete ", Role::Remove),
];

/// What a button or a tool is for, by its id and its label.
pub fn role_of(id: &str, label: &str) -> Role {
   let own = id.rsplit('\u{1D}').next().unwrap_or(id);
   let tool = TOOLS.iter().find(|(name, _)| *name == own);
   // "..." tells that a question follows, unless it is all there is.
   let plain = label
      .strip_suffix("...")
      .filter(|plain| !plain.is_empty())
      .unwrap_or(label);
   let whole = || LABELS.iter().find(|(name, _)| *name == plain);
   tool.or_else(whole).map_or(Role::None, |(_, role)| *role)
}

/// What a button below a list does to the list: its label may also name what it adds or takes away.
pub(super) fn list_role_of(id: &str, label: &str) -> Role {
   let verb = || VERBS.iter().find(|(verb, _)| label.starts_with(verb));

   match role_of(id, label) {
      Role::None => verb().map_or(Role::None, |(_, role)| *role),
      role if role.is_of_list() => role,
      _ => Role::None,
   }
}

impl Role {
   /// Whether it changes the entries of a list.
   pub fn is_of_list(self) -> bool {
      matches!(
         self,
         Self::Add | Self::Duplicate | Self::Rename | Self::Remove | Self::Up | Self::Down
      )
   }
}
