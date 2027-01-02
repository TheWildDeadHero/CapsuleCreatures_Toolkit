# Porting a part of the Studio to Jade

How the parts of the Python editor (`editor/capsule_studio`, ProjectOnyx) and of the engine's compilers come over to
C#, so that every part is made the same way.

## The four pieces of a part

1. **Core** (`src/Jade.Core`): the port of `core/*.py` and of the engine tool it calls. The same input gives the same
   file, the same compiled result and the same refusal, word for word (`JsonText.repr` writes a value as Python does).
2. **Panel**: what `ui/editors/*.py` shows, as a `PagePanel` whose `view()` returns nodes (`Panels/Nodes.cs`). It is in
   Jade.Core too, knows nothing about a window, and is shown by Jade and ProjectAgate with their own controls. It keeps
   every field, button, tooltip, message and check of the Python panel; its layout may use the nodes' own means.
3. **Probes** (`src/Jade.Cli/Probes`): functions `jade serve` offers to the comparison.
4. **Comparison** (`tests/parity/compare_*.py`) with `both.check(...)`: the engine's sample games, random edits and
   damaged manifests (`both.damage`), and written files byte for byte. A panel also gets a few unit tests in
   `tests/Jade.Core.Tests` that press its controls through `NodeSearch` with a `SilentHost`.

A part is done when its comparison has 0 mismatches, its tests pass, and every feature of the Python panel is there.
A port of a compiler reads the engine's Python as its specification; it never runs Python.

## Where things are

| Need | Use |
|---|---|
| JSON values, Python's `repr`, file layouts | `Json/JsonText`, `JsonObject`, `JsonArray`, `JsonValues`, `JsonLayout` |
| A file with undo; an edit across files | `Documents/Document.edit`, `EditGroup.run`; a schema's empty file: `EmptyDocuments` |
| Files shared by pages | `Documents/Workspace` (`StudioPage.workspace`) |
| Manifest checks (`check_keys`, names, paths) | `Compilers/Manifests`; the error is `ManifestError` |
| Refused edits | `DocumentError` |
| Paths as manifests write them | `Documents/PathText` |
| Code-point order, Python's `int()` | `Text/PythonText` |
| Code page, encoding of texts | `Text/CodePage`, `TextRules` |
| PNG files, pictures, palettes | `Compilers/PngFile`, `PixelImage` and their neighbours |
| The engine's folder, header constants | `Engine/EngineFolder` |
| Pages, tabs, the open game | `Pages/StudioPage`, `TabbedPage`, `PagePanel`, `Studio`; a page joins in `StudioPages` |
| Questions, files, timers, sound, clipboard | `Panel.host` (`IPanelHost`) |

In a panel, run each change through `attempt(...)`: a refusal becomes a line in the status bar. Work that takes longer
than a moment goes through `host.background` with copies of the data. Derived data is dropped in `documents_changed`.

## The Windows view

ProjectJade shows each panel in two views (`Pages/Native`). Nothing has to be written for it: `PageArranger` takes the
panes, toolbars and list buttons out of the panel's own nodes. After a change to a panel, check its place there:

- The sides of a horizontal `Split` become panes; their titles are in `PageArranger`'s table, by panel and side.
- Buttons beside a list move into its `actions`; `ActionRoles` names what each does from its text, for icon and key.
- `NativeViewTests` fails when a control of a panel is missing in the Windows view.

## Style

- 3 spaces, no tabs; braces on their own line; members and functions `like_this`, types `LikeThis`, constants `LIKE_THIS`.
- No unexplained numbers: constants with a name. A comment says what is not obvious, in plain words.
- XML documentation on everything public (a missing one is a build error); warnings are errors.
- Group related lines, leave blank lines around blocks, keep functions short; one subject per file.
- Current C#: records, pattern matching, primary constructors, collection expressions, generated regular expressions.
- Jade.Core stays plain `net10.0`, safe for native compilation: no reflection, no run-time code. ProjectAgate runs it on
  older systems too: slow work only through `host.background`, repeats through `host.repeat`, programs only through
  `Engine/Programs`; never the shared thread pool.
- No internal package or work codes in names, texts or comments. Texts for the user are the Python editor's.
- Python (comparisons): annotated, PEP 8 with 3 spaces, Doxygen comments like the rest of the repository.

## Commands (from `jade/`)

```
dotnet test tests/Jade.Core.Tests --filter ClassName
dotnet build src/Jade.Core -p:IsAotCompatible=true
dotnet build src/Jade.App -t:Compile
dotnet build src/Jade.Cli -c Release
python3 tests/parity/run_all.py --engine ENGINE --toolkit .. --jade "dotnet src/Jade.Cli/bin/Release/net10.0/jade.dll" [NAME...]
```
