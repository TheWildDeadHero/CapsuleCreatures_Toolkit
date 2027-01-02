# ProjectAgate: the Studio for older Windows and ReactOS

The Studio (the Python editor in `editor/`, ProjectOnyx) as a small native program for systems that ProjectJade can't
run on: Windows XP and later, and ReactOS. It uses plain Win32 controls and draws its maps in memory. The goal is
everything the Python editor does. It is built on `Jade.Core`, so it edits, compiles and saves exactly as ProjectJade
does; only the controls are its own.

## What works

The pages of the Studio are written once, in `Jade.Core/Pages`, as descriptions of what they show (see
`../jade/PORTING.md`). ProjectAgate shows those descriptions with Win32 controls, so it has every page that is written
there; `../jade/README.md` lists them. The map editor is the exception: its views are ProjectAgate's own.

Compared with ProjectJade's map editor, the layers and the border are two tabs instead of one scrolling pane, and the
colors come from the system's color dialog.

## Two views

The first start asks how the program should look and work, and Tools > Options (Studio > Settings in the Python
editor's view) changes it at any time. What is open stays open, with its unsaved changes.

| View | What it is like |
|---|---|
| Windows (default) | older Windows programs: a toolbar below the menus, a tree of every page at the left, panes that can be closed and resized, a list's actions as small buttons above it, on its right-click menu and on keys, and a status bar |
| Python editor | the Python editor: the pages in a list, their parts in tabs, the buttons below each list |

Both show the same pages and make the same changes. `Jade.Core/Pages/Native` arranges a page for the Windows view, as it
does for ProjectJade. The keys of the Windows view: Ctrl+E goes to a page or command by its name, Alt+Left and Alt+Right
go back and forward, F1 explains the page, Ctrl+, opens the options; in a list F2 renames, Delete removes,
and Alt+Up and Alt+Down move.

The choice, the closed panes and their sizes are kept in `CapsuleCreatures/studio.json` in the user's local application
data folder.

As in ProjectJade, a world with scripts or a worlds tree, the Scripts page's checks and the engine's fonts need the
engine's files: a folder named `engine` beside the program, or the environment variable `CAPSULE_ENGINE`.

| System | Tried |
|---|---|
| ReactOS 0.4.16 (32-bit, live environment, virtual machine) | every page and tab; sound; dragging maps and tiles; the script editor's word list |
| Windows XP Professional (32-bit and x64), 7 Ultimate SP1 x64, 10 22H2 x64 | the same, in virtual machines |

Windows need 800 x 600 pixels; pages with four panes are cramped below 1024 x 768.

## Building

On Windows with the .NET 10 SDK and Visual Studio's C++ tools for x86:

```
dotnet publish src/Agate.App -c Release -o app
app/ProjectAgate.exe path/to/reference/project.json
```

The result is one 32-bit file that needs no installer and no .NET. Plugins and game builds run Python code; this puts a
Python of its own, that code and the engine beside the program (`../packaging/complete_editor.py`):

```
python ../packaging/complete_editor.py windows-x86 app
```

That Python runs on Windows 10 and later. On older systems and ReactOS the program leaves it alone and looks for an
installed Python, as it does without one of its own. On Linux and macOS the application's code can be
checked, but not linked or started:

```
dotnet test tests/Agate.Painting.Tests
dotnet build src/Agate.App
```

## How it runs on systems .NET 10 does not support

The program is compiled ahead of time (NativeAOT). Two packages, neither of them from Microsoft, stand in for what older
systems lack: **YY-Thunks** for system functions and **VC-LTL** for the C runtime. Try the program on ReactOS again
after an update of .NET or of one of these packages.

.NET looks most system functions up only when they are called, past YY-Thunks. A library with functions that older
systems lack therefore has to be named as a `DirectPInvoke` in `Agate.App.csproj`; `shell32` is there for the folders of
the user.

## Where things are

| Folder | Holds |
|---|---|
| `src/Agate.Painting` | the map, border, palette and pictures drawn into memory, the small pictures of the toolbars, and how a row, a column or panes share their space; knows nothing about windows |
| `src/Agate.App/Native` | the Windows functions, structures and numbers used |
| `src/Agate.App/Controls` | windows, the system's controls, lists, tables, the code box and its word list, dialogs, menus, the message loop, texts carried between controls (`Carrying`), and views that scroll a drawing |
| `src/Agate.App/Panels` | shows the pages of `Jade.Core`: one `Shown...` class for each kind of node, `PanelView` for a whole panel, `WindowHost` for what a panel asks of its window |
| `src/Agate.App/Maps` | the map editor |
| `src/Agate.App/Views` | the setting for the view, the question for it, what both views have in common, and the Python editor's layout |
| `src/Agate.App/Classic` | the Windows view: `ClassicLayout` fills the window, `PageFrame` shows a page between its panes, `DockArea` places and drags panes, `ActionBar` holds a list's actions |
| `src/Agate.App` | `Program`, `MainWindow` |
| `tests/Agate.Painting.Tests` | unit tests of the drawing |

Three habits of ReactOS shaped the controls. Windows inside windows inside windows are no longer told of their new size
once they nest too deep, so `Window` lays itself out after a move instead of waiting to be told. `PlaySound`
ends the program after a few sounds, so `WavPlayer` plays on the sound device itself. And the program ends without a
word when a .NET thread that has done some work ends, so `Worker` does all background work on one thread that lasts.
ReactOS' live environment can't write to the user's folder: there the question for the view comes at every start.

Windows XP shaped some more. Tips are windows of their own over the main one: made inside it, they took the keyboard
away from it. `TextBox` draws its hints itself, because XP's own ones lose the start of the first letter. .NET does
not clean memory up beside the running program (`ConcurrentGarbageCollection` in `Agate.App.csproj`), and `WavPlayer`
never frees samples a sound device still holds: both are likely, not proven, reasons for the program ending by itself
on XP. Panes beside each other scroll one by one, so a tall one does not push the ends of the others out of sight.

Windows 10 takes up to a tenth of a second to fill one drop-down list, so `ComboBox` holds only the chosen entry until
it is used. The arrow keys in an open list only look: Enter or closing the list takes the entry, Escape takes it back.
Windows XP restores the marked entry while it closes, so `ComboBox` closes the list itself on Escape. A list in a
table's cell opens when the button is up, and the second press of a double click is left out, as it would close the list.

A new kind of node in `Jade.Core/Panels` needs a class in `src/Agate.App/Panels` and a line in `Shown.make`.

Rules: what an action does belongs in `Jade.Core`, never here. A control raises events only for what the user does, not
for what the program shows in it. If the program ends with an error, the reason is in
`CapsuleCreatures/agate-errors.log` in the user's local application data folder.
