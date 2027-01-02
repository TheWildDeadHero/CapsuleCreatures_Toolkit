# Example plugins

Plugins a game can list in its `reference/project.json` (`"plugins": ["plugins/NAME"]`, relative to the game
folder: copy the folder into the game). Each is a `capsule.plugin/1` folder; see `editor/README.md` "Extensions".

- `bestiary_sample/` (plugin API 4): the Bestiary page's points: a CSV importer of entry values (the page's
  Import menu, `capsule-studio bestiary PROJECT import csv_values FILE.csv`), a validator (its findings show under
  the page and in `bestiary PROJECT check`), a Summary tab, and `capsule-studio example.bestiary_sample summary
  PROJECT` (what the tab shows: command-line parity).
- `opponents_sample/` (plugin API 4): a native panel, described as data and drawn by the editor: the Battle page's
  Opponents lists every party with its highest level and reward, changes rewards and escapes and raises every reward
  by a percentage. `capsule-studio --project PROJECT example.opponents_sample list PROJECT` and `... raise PROJECT
  PERCENT` do the same.
