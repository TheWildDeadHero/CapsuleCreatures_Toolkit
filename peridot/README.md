# ProjectPeridot: target packages

A build target is a **package**: one folder with a `target.json` that says how
to build for it, what it can hold and how to start the result. A new target is
a new folder, not a change to the editors. Design and reasons: D-1.

```
peridot/
   peridot.py         command line: list, check, show, profile
   limits.json        every limit a package may set, and how targets combine
   target_packages/   reads and checks packages (Python, standard library only)
   targets/           the built-in packages
   template/          a package to copy
```

`target.json` is data only. An editor in any language reads it directly;
reading a package never runs anything in it.

## Where packages come from

- **Built in:** every folder below `targets/` with a `target.json`.
- **Imported:** every folder with a `target.json` in the person's own folder,
  which all editors share: `CapsuleCreatures/targets` in `%LOCALAPPDATA%`,
  `~/Library/Application Support`, `~/.local/share` (`XDG_DATA_HOME`), or
  Haiku's `~/config/settings`; `CAPSULE_TARGETS` names another one. The Build
  menu's Import build target... and `capsule-studio target import` check a
  package (a folder or a `.zip` file) and copy it there. Importing runs nothing;
  the first build asks. A package with a built-in one's `id` takes its place
  while its `version` is newer. Any other is one more target for every game,
  and a game's `"targets"` names it by its `id`. One that doesn't fit is
  reported and left out. Only the Python editor reads them so far.
- **From a game:** folders listed in its `reference/project.json`, relative to
  the game's folder: `"target_packages": ["targets/my-handheld"]`. An editor
  asks before it first builds with one, because that runs the programs it names
  (`capsule-studio build` needs `--own-packages`). Listing it and checking a
  game against its limits runs nothing, so neither asks. The game's `"targets"`
  names it by its `id`. A game's package can't replace a built-in one, and goes before an imported one. Only the
  Python editor reads them so far. Until packages carry CMake code, `presets`
  has to name presets the engine has.

## target.json

Paths are relative to the package, use `/` and stay inside it. Unknown keys are
errors, except `x-...` keys, which are notes.

| Key | Needed | Meaning |
|---|---|---|
| `schema` | yes | `capsule.target/1` |
| `id` | yes | lower-case words joined by `-`; what a game's `targets` lists |
| `name` | yes | shown to people |
| `version` | yes | `YYYY.MM.DD.MMMM`, UTC |
| `api` | yes | `1`; the package contract this was written for |
| `kind` | yes | `game` (a game can choose it), `base` (only extended), `support` (HAL parts others use), `check` (automatic checks only) |
| `extends` | | the id of a package to take everything from that this one doesn't say |
| `default_for_new_games` | | `true`: new games start with it |
| `order` | | a number: lower ones are listed first, after this computer's own target |
| `docs` | | the package's README |
| `platform` | game, check | the engine's `CAPSULE_PLATFORM` |
| `hosts` | game, check | systems that can build it: `linux`, `macos`, `windows`, `haiku` |
| `presets` | game, check | the engine's CMake presets: `debug` and `release` |
| `toolchain` | | below |
| `hal` | | `api` (1), `sources`, `uses` (support packages), `provides` |
| `input` | | the input map file |
| `outputs` | game | files a build makes: `kind`, `suffix` after `capsule_NAME`, and `run` on the ones that start, the preferred one first |
| `run` | game | below |
| `limits` | | values by key of `limits.json` |
| `licenses` | | libraries in the result: `name`, `license`, `notice`, `url` |

With `extends`, objects combine key by key; lists and single values are
replaced whole. `schema`, `id`, `name`, `version`, `api`, `kind`, `docs`, `order` and
`default_for_new_games` are never taken over. A path keeps pointing into the
package that wrote it.

### toolchain

| Key | Meaning |
|---|---|
| `cmake`, `hooks` | the toolchain file, and the package's CMake hooks |
| `locations` | named folders or files: an environment variable (`env`), else the first usual place (`default`, by system or `any`) that exists; on Windows also when the variable's place doesn't exist |
| `path` | by system, `folders` put in front of `PATH` for the build, `unless` a program is on `PATH` already |
| `definitions` | by system or `any`, CMake variables to set |
| `requires` | parts that have to be there: any of `programs` (the one a variable `env` names first; `min_version` when it has to be new enough) or any of `files`; `hint` says what to do and may name places; `hosts` limits it to some systems |
| `setup` | by system, the script that installs it |

Places may hold `{package}`, `{home}`, `{workspace}` (the folder the
repositories are in) and the names in `locations`. A place whose name isn't known
on a computer is skipped. On Windows, `.exe` is tried too.

### run, and emulators

`run.kind` is one of:

- `native`: the program starts on this computer (Windows, macOS, Linux, Haiku).
- `emulator`: every other target. At least one entry in `emulators` is needed.
- `device`: no emulator exists. `note` then says how a game gets onto the
  device.

`run.env` names a variable with a whole command that replaces the search, such
as `CAPSULE_GBA_EMULATOR`; `run.note` is what to say when none is found. Each emulator, the preferred one first:

| Key | Meaning |
|---|---|
| `id`, `name` | needed |
| `homepage` | where to get it |
| `env` | a variable with the program's path |
| `bundled` | copies carried in the package, by system and processor (`linux-x86_64`, `windows-x86_64`, `macos-arm64`, ...) |
| `programs` | names looked for on `PATH` |
| `flatpak` | its Flatpak id |
| `places` | by system or `any`, where it is usually installed |
| `windows_program` | `true`: needs Wine on other systems |
| `arguments` | what follows the program; `{file}` is the game (the default is just that) |
| `firmware` | files it needs: `name`, `env`, `required`, `note` |
| `license`, `source` | needed with `bundled` |

An emulator is looked for in this order: `env`, `bundled`, `programs`,
`flatpak`, `places`. The bundled copy goes before an installed one because it is
the one the package was tested with.

**Bundling.** A package may carry an emulator whose licence allows passing it
on. `bundled` gives the program's path, and optionally a `url` with its
`sha256` for fetching it, so that the program itself stays out of the
repository. A copy that isn't there is skipped. Fetching isn't built yet.

**Firmware is never in a package.** A console's BIOS can't be passed on, so a
manifest only names the variable with the person's own copy. An emulator that
still misses a required one goes after those that can start.

## Limits

A game may use what **all** its targets hold. `limits.json` lists every limit
with its type:

| Type | Combined by |
|---|---|
| `number` | the smallest |
| `size` | the smallest width and the smallest height |
| `set` | what all have in common |
| `flag` | true when all are true |

A package that leaves one out gets the default, the strictest value in use, so
a forgotten limit never loosens a game.
