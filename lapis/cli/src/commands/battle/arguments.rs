//! What the commands take.

use super::*;

pub(super) fn register_files(group: &mut Parser) {
   let command = group.command(
      "new",
      "create battle.json, structure.json and ruleset.json from the built-in Blank template, or (--template) copy a \
       template's files into FILE's folder",
   );
   command.argument("--template").metavar("NAME").help(
      "a battle data template (capsule-studio template list), e.g. blank or starter; FILE must be its battle \
       manifest's name",
   );
   command.run(new);

   let command = group.command(
      "split",
      "split older single-file battle data into FILE + its structure manifest (the engine's battle_split tool; \
       values unchanged)",
   );
   command
      .argument("--check")
      .flag()
      .help("only report what would move");
   command.run(split_file);
   group
      .command("info", "counts, record size and formula ranges")
      .run(info);

   let command = group.command("list", "names of one kind");
   command.argument("kind").choices(Kind::ALL.map(Kind::key));
   command.run(list);

   let command = group.command("show", "one entry as JSON");
   command.argument("kind").choices(Kind::ALL.map(Kind::key));
   command.argument("name");
   command.run(show);

   let command = group.command(
      "stats",
      "a creature's stats at a level, as the engine computes them",
   );
   command.argument("species");
   command.argument("level").whole();

   for (name, what) in [
      ("--genes", "gene"),
      ("--training", "training"),
      ("--awaken", "awakening"),
   ] {
      let help = format!("{what} value for every stat");
      command.argument(name).whole().default(0).help(help);
   }

   command.argument("--trait").help("trait name");
   command.run(stats);
}

pub(super) fn register_entries(group: &mut Parser) {
   let command = group.command(
      "set",
      "set one field of an entry to a JSON value (null removes it)",
   );
   command.argument("kind").choices(Kind::ALL.map(Kind::key));
   command.argument("name");
   command.argument("key");
   command
      .argument("value")
      .help(r#"JSON, e.g. 40, "Flame", ["contact"]; bare words are strings"#);
   command.run(set);

   let command = group.command("add", "add an entry");
   command.argument("kind").choices(Kind::ALL.map(Kind::key));
   command.argument("name");
   command.argument("--from").dest("copy_of").help("copy this entry");
   command.run(add);

   let command = group.command("rename", "rename an entry and every reference to it");
   command.argument("kind").choices(Kind::ALL.map(Kind::key));
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = group.command("remove", "remove an entry nothing refers to");
   command.argument("kind").choices(Kind::ALL.map(Kind::key));
   command.argument("name");
   command.run(remove);
}

pub(super) fn register_members(group: &mut Parser) {
   let command = group.command("learn", "add a learnset entry");
   command.argument("species");
   command.argument("level").whole();
   command.argument("move");
   command.run(learn);

   let command = group.command(
      "teachable",
      "the moves `teach` may give a species: SPECIES [add|remove MOVE]",
   );
   command.argument("species");
   command.argument("action").optional().choices(["add", "remove"]);
   command.argument("move").optional();
   command.run(teachable);

   let command = group.command(
      "unowned-items",
      "the items a species' creatures met without an owner hold: SPECIES [set ITEM CHANCE | remove ITEM | up ITEM | \
       down ITEM]",
   );
   command.argument("species");
   command
      .argument("action")
      .optional()
      .choices(UNOWNED_ACTIONS.map(|(action, _)| action));
   command
      .argument("args")
      .any()
      .help("ITEM, and for set its CHANCE (5%, 1/20)");
   command.run(unowned_items);

   let command = group.command(
      "unowned-roll",
      "the draw a battle's start makes for the unowned held items (structure unowned_item_roll)",
   );
   command.argument("--out-of").help(format!(
      "the draw's outcomes, or {}: the chances' least common multiple",
      repr_text(DEFAULT_OUTCOMES)
   ));
   command
      .argument("--empty")
      .help("where the share of no item lies: last (default) or first");
   command
      .argument("--explain")
      .flag()
      .help("also explain the draw: its outcomes and each species' ranges (the Unowned held items page)");
   command.run(unowned_roll);

   let command = group.command("forget", "remove a move from a learnset");
   command.argument("species");
   command.argument("move");
   command.argument("--level").whole();
   command.run(forget);

   let command = group.command(
      "party",
      "party members: PARTY add SPECIES LEVEL | PARTY remove INDEX",
   );
   command.argument("party");
   command.argument("action").choices(["add", "remove"]);
   command.argument("args").some();
   command.argument("--moves").help("comma-separated move names");
   command.argument("--item");
   command
      .argument("--passive")
      .help("passive slot of the species: its name or index (Structure > Passive slots)");
   command
      .argument("--genes")
      .whole()
      .help("gene value of every stat (up to the record layout's stat_genes width)");
   command.argument("--trait");
   command.run(party);

   let command = group.command(
      "presenter",
      "the presenters a party shows: PARTY attach|detach NAME",
   );
   command.argument("party");
   command.argument("action").choices(["attach", "detach"]);
   command.argument("name").help("presenter name");
   command.run(presenter);
}

pub(super) fn register_words(group: &mut Parser) {
   let command = group.command(
      "terms",
      format!(
         "the game's words: list them, show one (CONCEPT), or set one (CONCEPT ONE [MANY]; ONE {TERM_RESET} puts the \
          default back)"
      ),
   );
   command.argument("concept").optional();
   command.argument("one").optional().help("the word");
   command
      .argument("many")
      .optional()
      .help("its plural (default: derived by the plural rule)");
   command.argument("--plural").help(format!(
      "set the plural rule of words given without a plural (the engine's PLURAL_RULES; {TERM_RESET}: the default)"
   ));
   command.run(terms);

   let command = group.command(
      "intro",
      "what a party's intro shows: presenters entering, speaking and leaving",
   );
   command.argument("party");
   command
      .argument("--format")
      .help("format (where presenters stand; default the first)");
   command.run(intro);

   let command = group.command(
      "presenter-track",
      "how a presenter's sprite moves for a cue, one line per frame: FRAME X Y ALPHA (top-left corner; alpha 0 hidden)",
   );
   command.argument("name").help("presenter name");
   command
      .argument("--format")
      .help("format (where presenters stand; default the first)");
   command
      .argument("--side")
      .whole()
      .default(FOE_SIDE)
      .help("side of the presenter's party");
   command
      .argument("--cue")
      .choices(TRACK_CUES)
      .default(TRACK_CUES[0]);
   command
      .argument("--size")
      .exactly(2)
      .whole()
      .metavar("W H")
      .help("sprite size (default: the sprite's size in the game's asset manifest)");
   command.run(track);

   let command = group.command(
      "chart",
      "set a type chart cell: ATTACKER DEFENDER TIER (a tier name, or a multiplier equal to one tier's factor; `tier \
       list` shows them)",
   );
   ["attacker", "defender", "value"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(chart);

   let command = group.command(
      "rule",
      "change or add a formula: NAME [--expr TEXT] [--range LO HI] [--args A,B,...] (a name that is not an engine \
       slot or stat formula is a named formula)",
   );
   command.argument("slot");
   command.argument("--expr");
   command.argument("--range").exactly(2).whole().metavar("LO HI");
   command
      .argument("--args")
      .help("a named formula's arguments, comma-separated (input names)");
   command
      .argument("--remove")
      .flag()
      .help("remove the named formula (nothing may call it)");
   command.run(rule);
}
