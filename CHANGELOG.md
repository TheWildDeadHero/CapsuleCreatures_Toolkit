# Changelog

All notable changes to the CapsuleCreatures Toolkit. Versions are calendar
versions, `YYYY.MM.DD.MMMM` (the UTC date and the minutes since midnight).

## Unreleased

- **Simpler build controls** in every editor, in both of their views: one list
  for the build type (Build, Release build, Build and test), one for the
  target, and Start, in place of Build and Build and Debug with a menu each.
  Build now makes the debug preset, and Release build the release preset; the
  Debug preset switch is gone. A release build can be made for all targets at
  once. Ctrl+B starts the chosen build and F5 still builds and starts the game.
  The emulators are chosen in the Build menu, under Emulators.
- **Target packages** ([format](peridot/README.md)): a build target can be a
  folder with a `target.json`: its toolchain, limits, outputs and, for
  everything but a PC, its emulators, which a package may carry.
  `peridot/targets` holds today's targets in this form (GBA, Dreamcast, Linux,
  macOS, Windows, and Haiku for ProjectJasper). `python3 peridot/peridot.py`
  lists, checks and shows packages. The Python editor builds and runs games from
  them, and checks a game's data against their limits; it has no build list of
  its own any more. A game can bring packages of its own (`"target_packages"` in
  its `project.json`); the Python editor asks before it first builds with one.
  ProjectJade, ProjectAgate, ProjectLapis and ProjectCarnelian have the packages
  built in and take their targets, emulators and limits from them; ProjectJasper
  and ProjectTurquoise still have their own lists.
- **Extensions use the Extension API only** (plugin API 4): a plugin
  describes its panels, its Bestiary tabs and the settings of its map tools
  as data (`ctx.add_native_panel()`, `ctx.add_bestiary_tab()`,
  `MapTool.options()`, `capsule_studio.plugins.native`), and each editor
  draws them with its own system's controls. The Python editor, ProjectLapis
  and ProjectCarnelian do so now; the other native editors open them in a
  Python editor window for now. A plugin that imports PySide6, PyQt or the
  Studio's own windows is refused in every editor, with a message naming the
  file. `examples/plugins/opponents_sample` and `bestiary_sample` show how.
- **ProjectLapis and ProjectCarnelian** (`lapis/`, `carnelian/`): the Studio
  as native Linux applications for KDE and GNOME, with every page and
  command of the Python editor on the same files. They share one core in
  Rust; `studio-native` is its command line. In the source only: there are no
  downloads yet.
- **Native views in ProjectLapis and ProjectCarnelian**: both applications now
  look and work like the other applications of their desktop: a sidebar with
  every page and a search, tools above the page, panels (KDE) or panes
  (GNOME) at its sides, and a list's actions in its context menu and on keys.
  The Python editor's layout stays as the other view. The first start asks
  which one to use, with the desktop's own chosen, and the settings change it
  at any time.
- **Native editors with a Python of their own**: ProjectJade, ProjectAgate (on
  Windows 10 and later) and ProjectTurquoise come with Python 3.14, so
  extensions and game builds need no installed one.
  `packaging/complete_editor.py` puts it beside the program, with the code
  that runs plugins and the engine. The Flatpaks of ProjectLapis and
  ProjectCarnelian have one already.
- **Flatpaks of ProjectLapis and ProjectCarnelian** ([how](packaging/flatpak/README.md)):
  `packaging/build_flatpak.py` packs both for x86_64 and ARM64 computers, with
  the engine, Python and the tools that build a game for the computer inside.
  Needs an engine with `tools/flatpak_game.py`, which packs games the same way.
- **Native view in ProjectJade**: the program now looks and works like other
  Windows 11 applications: every page and a search at the left and in the
  title bar, builds as buttons, panes that can be closed and resized, and a
  list's actions as icons, in its context menu and on keys. The Python
  editor's layout stays as the other view. The first start asks which one to
  use, and the settings change it at any time. Plugins for plugin API 4 load.
- **Classic Windows view in ProjectAgate**: the program now looks and works
  like other programs for older Windows: a toolbar, a tree of every page,
  panes that can be closed and resized, a list's actions above it, in its
  context menu and on keys, and a status bar. The Python editor's layout
  stays as the other view. The first start asks which one to use, and
  Tools > Options changes it at any time.
- The Field frame's Steps page names the hook run as a script releases the
  field, and the hooks that translate a game's own metatile and movement type
  numbers for a script's map edits. Needs an engine with D-36 §3.2 F4c.
- **Fixed**: map tools shared their options between windows. Choosing
  **Take cells out of the set** (or another event kind, object action or
  encounter slot) in one window's tool changed the same tool in every
  other map window of the program, and the next one opened with it. Each
  window now has its own map tools (`Registry.copy()`), so a tool starts as
  loaded. The doors and overrides test that failed only in the full suite
  (`test_override_sets_tab`: the tool still erasing after an earlier test)
  passes in any order.

- **Fixed**: the Studio kept what it closed. Opening another game left the
  start page, the documents and the last compile of every page the new game
  has no file for, and a closed code page window of the battle editor stayed
  in memory. All of it is freed now, and a refresh that was still waiting no
  longer runs on a page that is gone.

- **Tests**: windows a test opens are deleted when it ends
  (`tests/qt_test_case.py`: `QtTestCase`), so the whole suite in one process
  no longer collects over a million widgets, about 9 GB, and minutes of
  cleaning up at exit. The build buttons test, which timed out in such a
  process, waits for the build itself and reports what a hung one was doing.

- **Worlds, regions and subregions**: the World page's **Regions** tab
  edits the world's worlds tree (add, rename and remove worlds, regions
  and subregions; move maps between subregions; build the tree from the
  map groups) and the rules each level gives its maps (field rules,
  encounters, battle rules, presentation), showing for a level each rule's
  value and the level it comes from, and for a map every value it
  resolves to with its source. The Map tab's list follows the tree (drop
  a map on a subregion to move it), a new map goes into the start map's
  subregion, one map previews with its levels' values, and renaming a map
  tag, map kind or location follows into the levels' rules. The Bestiary's
  habitat has a **By level** view (and `bestiary PROJECT habitat ENTRY`
  a "lives in" line). Command line: `regions show|explain|rules|add|
  rename|remove|move|set|clear|from-groups`, `map new --subregion`.
- **Advanced configuration** on the Regions tab (a section folded away by
  default): **Shown names may repeat** lets two locations, or two levels
  of a kind, show the same name (the world's `"advanced":
  {"duplicate_display_names": true}`); for a chosen map, its own flight
  menu scope, warp transition and fade rules (kept out of the map's main
  rules table). A chosen level gets a **Shown name** (its `label`). A
  change the engine refuses is undone and its message shown. Renaming a
  map kind follows into maps' own fade rules. Command line: `regions
  label`, `regions advanced [--duplicate-display-names on|off]`, `regions
  map-set|map-clear`.
- **ProjectAgate** (`agate/`): a version of the Studio for older Windows
  (tested on XP, 7 and 10) and ReactOS, in C# with plain Win32 controls,
  as one small program that needs no .NET. It is built on ProjectJade's
  core and has the same pages (World, Assets, Scripts, Battle, Project and
  Audio), so it saves the same files; `agate/README.md` lists what
  differs. In the source only.
- **ProjectTurquoise** (`turquoise/`): the Studio as a native macOS
  application for Intel and Apple processors, written in Swift. It has every
  page of the Python editor (World, Assets, Scripts, Battle, Bestiary,
  Audio, Project and Plugins) and saves the same files byte for byte. A
  plugin's own windows still open in the Python editor. What differs, how to
  build it and how it is compared with the Python editor is in
  `turquoise/README.md`.
- **Native view in ProjectTurquoise**: the application now looks and works
  like other Mac applications: a sidebar with every page and a search, a
  toolbar with back, forward and the builds, an inspector for what is
  chosen, and a list's actions below it, in its context menu and on keys.
  The Python editor's layout stays as the other view. The first start asks
  which one to use, with the Mac view chosen, and Settings changes it at any
  time.
- **ProjectJade has every page of the Studio** (`jade/`): World (Regions
  included), Assets, Scripts, Battle, Project and Audio, with new games,
  builds, samples, upgrades and plugins, as a native Windows program.
  The engine's compilers it needs are ported too. Data forms of plugins
  show in Jade; a plugin's own panels, map tools and overlays open in the
  Python editor. The `capsule-studio` command line stays with the Python
  editor. `jade/tests/parity/run_all.py` compares both editors. A map
  border made smaller no longer keeps a phase of 0, 0 in the file.

- **Contacts and calls**: a new page, Structure > Contacts, edits the
  structure manifest's `calls`: contact lists (how many creatures each
  holds, what it accepts) and call methods (the list one reaches, who
  calls, the condition, odds, fee, arrival, rest and what a call writes into
  the contact's record), with the scripts that start when a call rings and
  when a contact arrives or is lost. A line previews a call to one species.
  Renames of roles, species fields, stats, step effects, scripts, flags and
  variables follow into the section; what it names is not removed. The
  game's scripts (`contact ...`) follow a rename of a list or a method.
  Command line: `battle FILE calls show`, `add-list`, `add-method`,
  `set-list`, `set-method`, `change`, `script`, `preview`, .... Needs the
  engine of the same release.

- **Several nurseries**: Structure > Nursery's **Nurseries** box adds,
  removes, renames and orders nurseries, each with its own method, step
  effect, slots, odds scale, experience and fee. **Experience** and **Fee**
  take the nursery's own expression instead of the ruleset's pipeline. The
  first **Add** turns the one nursery into the first of a list, so scripts
  that name none and older saves still mean it. The game's scripts
  (`in NAME`) follow a rename, renames of fields, roles, methods and step
  effects follow into every nursery, and a nursery that a script names is
  not removed. The Test save page fills each nursery. Command line:
  `nursery add NAME METHOD CHECK`, `remove`, `rename`, `move`,
  `nursery set KEY VALUE --in NAME`, `nursery fee ... --in NAME`,
  `testsave nursery ... --in NAME`. Needs the engine of the same release.

- **Combination inputs from the boxes**: Structure > Combination's
  **Method** tab has **Inputs may come out of the storage boxes**. Command
  line: `combine set NAME from_boxes on`. Needs the engine of the same
  release.

- **Choosable inheritance**: Structure > Combination's **Moves** tab has a
  second page, **Other lists**: up to four lists of the creatures' record
  that the result inherits besides its moves (a custom role of several
  elements, `stat_genes`, ...). Each has who picks (ordered, random,
  player), a limit, the one input it reads, the role of the amounts beside
  its values, an expression for how much of an entry carries over
  (`entry.best`, `entry.sum`, ...), whether the result's own entries stay,
  and what menus call the entries. The preview shows what each list offers.
  Renames of slot and record roles follow into them, and a record role a
  list uses is not removed. Command line: `combine lists NAME add ROLE`,
  `set ROLE --limit N --amount EXPR ...`, `move`, `remove`. Needs the engine
  of the same release.

- **Several combination results**: Structure > Combination's **Rules** tab
  has **Results** (first, player, random, best): the first rule that matches
  gives the result, or every match is offered and the player, a draw by
  weight or the highest weight picks one. Each rule has a **Weight**, and a
  table's pick may give `every` member. The preview lists the results with
  their fees and weights. Renames follow into weights and into the scripts'
  `combine options NAME` and `combine option NAME`. Command line:
  `combine set NAME result_chooser WHO`, `combine rule NAME weight K EXPR`,
  `combine rule NAME add ... --weight EXPR`, `--choose every`. Needs the
  engine of the same release.

- **Combination ingredients**: Structure > Combination's **Slots** tab has
  **Items**, **Quantity** and **Afterwards** for each slot: a slot takes a
  creature or a quantity of an item from the bag, and says what happens to
  its own input (kept, consumed, changed). The **Method** tab has **Their
  held items** (lost, bag, result) and takes one input or more; recipes take
  `item=ITEM`; the preview's item inputs have the item and how many the bag
  holds. Item renames follow into slots, recipes and quantities, a slot's
  and a method's into `field.combine_item(ROLE)`, and removals are refused
  while one is read. Command line:
  `combine slot NAME K --item ITEM,... --quantity N --afterwards WHAT`
  (`--record` for a creature again), `combine set NAME held_items WHERE`,
  `combine preview NAME ... item=ITEM:HELD`. Needs the engine of the same
  release.
- **Fixed**: the effect logic page reported `input.METHOD.ROLE` as unknown,
  though the engine takes it.

- **Combination conditions**: Structure > Combination's **Rules** tab has
  **Chance** and **Out of** for each result rule, recipes take `any` and
  `when=CONDITION` inputs, and the preview has a line for context values,
  flags and variables; it says when a chance may change the result.
  Renames of moves, passives, stats, roles, types, fields, flags and
  variables follow into every condition (after a slot's role too), and
  removals are refused while one reads them. Command line:
  `combine rule NAME add ... --chance EXPR --out-of N`,
  `combine rule NAME chance K EXPR`,
  `combine preview ... --context flag.NAME=V`. Needs the engine of the same
  release.

- **Every effect item excludable**: with the engine's cut points for every
  effect op, read and hook, the Build usage panel's effect items table lists
  them all (some 200): a filter by name, kind and state (used, not used,
  excluded, can be excluded) with a count of the rows shown, sorting by any
  column (the choice follows each row's item), and a Core column marking the
  ops nearly every effect program needs. Command line: `exclude PROJECT
  --find TEXT --kind op|read|hook --state used|unused|excluded|suggested`
  lists the matching items after a count per kind.
- **Sample copies keep the whole effect VM**: a sample whose exclusion
  manifest leaves out effect items (the Starter Battle now leaves out the
  ones its logic does not use) is copied without those lists, so the new
  game's logic may use any item; the build's suggestion offers the unused
  ones again.
- **Bestiary research**: a **Research** tab edits the bestiary's research
  function: tasks (an event the engine counts, a save counter of the
  entry, steps giving points, an optional move and entries) and the
  levels, with a preview of an entry's points and level at counter
  values; reveal rules take `research_level>=N` and the Reveal preview a
  research entry. Parameter and entry renames follow into the tasks, and a
  battle move rename follows into their moves. Command line:
  `bestiary PROJECT research list|add|remove|set|move|levels|preview`,
  `function add NAME --kind research`, `reveal preview --entry`.
- **Scripts name the bestiary**: the script editor's check gives the
  compiler the game's bestiary (as the build does), so the dex statements
  may name entries, parameters, areas and dexes.

- **Bestiary**: spawn-rarity tiers on the Habitat tab (the Tiers view edits
  them; the table's Rarity column shows each method's tier and share) and
  the **Map** view: every map of the world as a small picture, those of the
  chosen entry's habitat tinted by its tier there (drawn on demand, one map
  at a time, and cached). A **Reveal** tab edits the reveal rules (what an
  entry shows once seen, caught or counted) with a preview. Command line:
  `bestiary PROJECT habitat-tiers ...`, `bestiary PROJECT reveal ...`,
  `function add NAME --kind reveal`; `show` and `habitat` print the tiers.
- **Unowned held items**: Battle > Species has a **Held items (unowned)**
  row: the items a creature of the species met without an owner holds,
  each with its chance, in the order of the draw a battle's start makes
  (Set, Remove, Up, Down), checked by the engine's battle compiler; an item
  rename follows into the lists. Commands `battle FILE unowned-items
  SPECIES [set ITEM CHANCE | remove ITEM | up ITEM | down ITEM]` and
  `battle FILE unowned-roll [--out-of N|default] [--empty last|first]`.
- **Bestiary**: a read-only **Held items** tab (each entry's unowned held
  items with their chances and shares of the draw) and **Add held items
  function**; `bestiary GAME held [ENTRY]`, `function add NAME --kind
  held_items`.

- **Battle context** (Structure > Battle context; `battle FILE context show|set|clear|from-world|check`): the
  engine's new `battle_context` names (encounter methods and map kinds copied from and checked against a world,
  battle kinds, the clock's periods), which effect logic's new reads compare with; the Logic page's names and
  catalog take them, and its ref picker the engine's new reads (`field.encounter_method`, `holder.caught`,
  `holder.base(STAT)`, `holder.transforms_with(ITEM)`, ...), `keep_item` and the `recruited` hook.
- **Recruit**: the preview's **Rate bonus** (the pipeline's new `rate_bonus` input; an item's own
  `recruit holder BONUS rate N` fills it); `recruit item ITEM BONUS --rate N`; the items list and `recruit show`
  name each item's rate addend.
- **Battle context renames**: a name changed in its place on Structure > Battle context (or `battle FILE context
  rename LIST OLD NEW`) rewrites the effect logic that compares with it and, through the plugins' rename hooks
  (`RenameChange.kind` is the list, `map_kinds` for example), their data; a name still in use cannot be taken out
  (the message says where; `context uses LIST NAME`). A rename hook now also gets the battle data's own
  `--project` manifest as `project_path`.
- **Unowned held items page** (Structure > Unowned held items): the structure's `unowned_item_roll` (the draw
  size or Default, where the share of no item lies) with the effective draw explained; `unowned-roll --explain`.
- **Build usage**: the excludable effect VM items (engine: ops, reads and hooks the battle module compiles out)
  with how often the game's battle logic uses each and an Excluded box; Save and `exclude --write` keep them in
  the manifest (an older manifest's are kept when none are chosen).
- **Panel guards**: a panel can no longer set an attribute that hides one of
  `EditorPanel`'s methods (`self.stop = ...` hid `stop()` and broke Save
  all); it is refused at once with `HiddenMethodError`, naming both. A
  plugin panel whose hooks raise (`refresh()`, `extra_documents()`, `stop()`
  ...) is reported in the status bar and the plugin's errors, and its page
  goes on.
- **Text, text tables and credits editors**: their typing debouncer hid
  `commit()`; it is `typing` now, and `commit()` writes pending typing as
  hosts expect.

## 2026.12.28.1297

- **Upgrade prompt**: a game made with an older release is offered an
  upgrade when the Studio opens it. The changes are listed first, and the
  originals are copied to the game's `upgrade-backups/`.
- **ProjectJade** (`jade/`): the start of a native Windows version of the
  Studio, in C# with WinUI 3. Its first version has the map editor; it edits
  the same files as the Python editor and saves them the same (see
  `jade/README.md`). An early version, in the source only: this release
  has no download of it.
- **Plugin panels**: a panel that needs a file names the suffixes it opens
  (`add_panel(..., needs="file", suffixes=(".acme",))`); `plugin-panel
  PANEL_ID FILE` hands it such a file (`EditorPanel.open_file()`), and
  `--list` shows what each opens; `--plugin FOLDER` loads a plugin no game
  lists. The plugin-panel window's Save and close
  question now cover the panel's current document (the file Undo and Redo
  act on), which they used to leave out.
- **Plugin data**: the engine's `bestiary` and `area` attach points (the
  bestiary's own block and each area's) are edited like the others; the
  blocks are saved into the bestiary file.
- **Plugin packages**: a plugin's top-level packages import each other
  relatively (`from ..rules import shape`), so an extension can share the
  Qt-free package its connector lives in. A plugin id loaded again from
  another folder (a second game's copy) gets its own modules, not the first
  copy's (it used to fail with "No module named ..." for modules only the
  first copy had imported).
- **Plugin data**: decimal fields are decimal boxes (a whole value stays
  whole) and free-form JSON fields JSON boxes; the `battle` attach point's
  one record is the battle data itself. Needs an engine with connector
  number / json fields and the battle attach point.
- **Plugins on every page**: the Assets, Battle (its navigator's **Plugins**
  group), Project and Audio pages, and their standalone tools, show the
  open game's plugin panels (`scene-editor`, `battle-editor`,
  `project-settings` and `audio-editor` hosts). Each page's Save, unsaved
  mark and close question cover the files its plugin panels edit; the World
  page's do too now.
- **Shared files**: the pages of the Studio share one Document per file of
  the open game (`core.workspace`), so the World page's tabs and plugins
  edit the Battle page's `battle.json` and `project.json` instead of a copy,
  and saving one page no longer overwrites another's unsaved changes.
- **Renames follow into plugins**: renaming a battle entry renames it in
  the game's connector blocks (removing it is refused while a block names
  it) and in plugins' own data through `ctx.add_rename_hook()` (plugin API
  3), in the same undo step; the Battle page and `capsule-studio --project
  ... battle` run them.
- **plugin-panel**: opens one plugin panel on its own, with only what it
  declares it needs (`add_panel(..., needs="world" | "game" | "file" |
  "nothing")`): no Studio, and no world unless it needs one.
- The Field frame's Warp page names the hook told each warp a script or a
  warp slot starts (where a game plays its warp music and sounds). With an
  older engine it stays read only.
- **Bestiary** (the engine's bestiary module): a World page tab and the
  `bestiary-editor` tool for a game's bestiary (`capsule.bestiary/1`, named
  by `reference/project.json` `"bestiary"`): **Entries** (one column per
  parameter, each edited with its kind's field), **Dexes** (any number, each
  its own order), **Parameters** (the fields the game declares, with their
  storage and defaults), **Areas** (groups of the world's maps; maps with
  encounter tables in no area are marked) and **Habitat** (what the world's
  encounter tables give per area, the entry's overrides, the result).
  **New bestiary...** makes one for a game. Every change is checked with the
  engine's bestiary compiler and refused when it would stop compiling; a
  species renamed in the battle data follows. `capsule-studio bestiary GAME
  ...` does everything the page does.
- **Plugin API 3**: plugins can add tabs, importers and validators to the
  Bestiary page (`ctx.add_bestiary_tab()`, `ctx.add_bestiary_importer()`,
  `ctx.add_bestiary_validator()`); `examples/plugins/bestiary_sample` shows
  all three. Plugins written for API 1 and 2 load as before.
- The Field frame edits a profile's **parts**: lists of items the frame runs
  with a part item, and which the game's screens can run on their own (the
  Edit chooser, New part, Remove part, Run part). It also names the
  **intent hook** (the walker's input the field takes), and the Steps page
  names the scripts' **stop** condition (a game native ending a script).
  With an older engine these stay read only.
- A **Steps** page in the Field frame: the step events in order (a spotter,
  an on-frame trigger, a finished step's hook, a check such as an encounter
  check, the field's event or the game's own, the expiry messages and the
  triggers), the behaviour kinds a step does not count on, and the field
  scripts' start and end hooks and the spotters' sight. The Warp page gains
  **The field runs in every phase**.
- **Fade** and **Warp** pages in the Field frame: the style of the warps'
  fades and of the script fade op (the runner's own, a linear fade of N
  frames, or a stepped palette fade with its step, hold and switches), and
  the warp's phases (how the walker enters and leaves a door, the game's
  hooks as the screen covers, while it stays covered and once it shows, the
  covered frames, the game's own load, a slow fade-in and the game's own
  exit). **Map kinds** and **fade rules** on the World page's Field tab: a
  map's kind, and which warps fade white by the kinds of the maps they leave
  and enter (a rename of a kind follows the maps and the rules); the
  `map-field` command does the same (`map-kind`, `rule`, `map MAP kind`).
- **Field frame** in the project settings: the order of the overworld's
  frame (the engine's field profile, `capsule.field/1`) as a tree to edit
  with undo: stages, the game's own hooks, choices and their conditions,
  checked as the build checks it; a game without one starts from the
  engine's default.
- **Plugin data and plugin API 3**: plugins with a connector load (through
  the engine's `tools/connectors.py`); while a game has one, the World page
  and the map editor show a **Plugin data** tab, an inspector built from the
  connector's schemas with the records of each attach point, the
  connectors' checks, previews and Import... / Export... with the plugin's
  file formats; the checks also show under the map and in `world validate`.
  New registration points: designer systems, file formats and previews.
  `capsule-studio ext ...` does everything the tab does.
- **Build** and **Build and Debug** in the Studio: a toolbar and Build menu
  that build the open game for this computer, the GBA, the Dreamcast or
  every target (each button's drop-down picks), save every page first and
  show the output in a Build log; Build and Debug starts the result (the
  program, the ROM in mGBA or No$GBA, the disc image in Flycast).
  `capsule-studio build GAME [--target ID|all] [--debug] [--run]` does the
  same on the command line.
- **Battle animation tools** in the scene editor and the Studio's
  Assets page: **Anim scripts** (an animation bank's scripts stepped
  frame by frame as the engine's player runs them, with a timeline of
  sprites, tasks, sound and background), **Affine anims** (an editor for
  affine sprite animations with an exact preview, saved as
  `capsule.affine-anims/1` and exported as C++), **Scanline effects** (a
  preview of per-line tables: the engine's wave, weight ramps, windows)
  and **Anim scenes** (the engine sandbox's scenes through its
  `capsule_anim_view`).
- **VM extensions** in the scene editor and the Studio's
  Assets page: a game's VM extension manifests with the engine's checks,
  each command table's progress (aliases against natives), the opcodes
  with their reasons, owners, usage and GBA sizes, and a copyable report.
- Fixed: limits the studio reads from the engine's headers (screen size, blend levels, sprite and step counts)
  now read any C++ integer literal; one written in hex (`0x40`) used to read as 0.

## 2026.10.31.1347: first public release

The first public release of the toolkit, licensed under the Mozilla Public
License 2.0.

- **The Studio**: every editor in one window, on one game, with the World,
  Assets, Scripts, Battle, Project and Audio pages, **New game...** from
  the Starter or Blank template, and **Add world to game...** (the map
  sandbox's world or any other, imported into the game when it is outside
  it; `capsule-studio project add-world` on the command line). Every new
  game, from any template and from the Studio, the start window or
  `capsule-studio new`, gets a small world that builds: one tileset of
  simple shapes (ground, path, wall) and the map `start`; the Studio opens
  it on the World page. It also gets a first scene, so it builds and runs at
  once (the umbrella's `./build PRESET --game FOLDER`): `src/game.cpp`, where
  the player walks the start map with the D-pad and a text box names the
  game, the player's sprite in `data/assets.json`, and `"sources"` and a ROM
  header in `reference/project.json`; the game's name keeps the letters,
  digits and `_` a build target can hold. A game without a world (made before) shows **This
  game has no world yet** on its World page, with **Create a new world**
  (an empty `data/world.json`) and **Add an existing world...**.
  **Open a sample...** (start window and Studio menu; `capsule-studio sample
  list | copy | check`) copies the engine's Starter Battle or Map Sandbox
  into a folder of the user's as a game of its own, with its own copy of
  the Starter data and a build-safe name, and opens it.
- **Editors**, each also on its own: the map editor (maps, tilesets, map
  groups, importing from another world) and the world tools (levels,
  movement modes, field, behaviors, doors and draw order, interactions,
  encounters, events, locations, objects, override sets); the scene editor
  (sprites and animations, texts, credits, fonts, text boxes, menus, screen
  graphics and screen plans); the script editor; the battle editor (content,
  structure and logic, with a damage calculator and the battle bench); the
  project settings (build settings, GBA memory, code page); the audio editor
  (songs, instruments, samples, MIDI import, sound effects).
- **Panels that fit any window**: in the Studio and every editor, panels
  side by side or stacked (lists, forms, canvases, previews, the Studio's
  page list and the battle navigator) are split by handles the user drags
  to resize them, and a panel whose content does not fit shows scroll bars
  instead of being squashed or cut off, so every window can be made as
  small as 800 x 540 (a small laptop screen) and still reaches everything.
- **The command line**: `capsule-studio` does everything the editors do,
  without a display.
- **Extensions**: pure-Python plugins that add panels, map tools, overlays,
  commands, validators and battle templates.
- **Paths the same on every system**: manifests and the command line write
  paths with `/` on Windows too; a manifest path is refused as absolute when
  any system would read it so (`/x`, `C:\x`, `\\server\share`); a folder
  reached through a link or a Windows short name gives the same relative
  paths as its real place; a file on another drive than the manifest
  (Windows) is refused with a message.
- **The toolkit environment**: one pinned Python environment
  (`toolkit/.venv`), created on first use, with offline installs from wheel
  files.
- **Installers** for Linux (Arch-based, Debian-based, Fedora family), macOS,
  Windows and Haiku (desktop only): devkitPro's GBA toolchain, the desktop
  tools, mGBA and the environment. They have not yet run against the real
  package servers on every system.
- **Prebuilt downloads** of the Studio for Linux x86_64, Windows x64 and
  macOS universal2: one folder each, with Python, Qt and a copy of the
  engine inside.
- Documentation: the [user guide](docs/USER_GUIDE.md); `LICENSE` (MPL-2.0)
  and `THIRD_PARTY_NOTICES.md`.
