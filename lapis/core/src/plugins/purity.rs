//! The rule that plugins hold Python code only: no native libraries, no packages for one system, no modules that load
//! native code. Nor do they open windows with Qt: they describe their pages with the Extension API. The Python editor checks it with Python's own grammar; here the import lines are read as text.

use std::path::{Path, PathBuf};

use super::manifest::{ConnectorInfo, PluginInfo};
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// Ends of native files.
const NATIVE_ENDS: [&str; 7] = [".so", ".pyd", ".dylib", ".dll", ".a", ".lib", ".o"];

/// Ends of the native files the engine's build refuses.
const NATIVE_IN_BUILDS: [&str; 4] = ["so", "pyd", "dll", "dylib"];

/// What is inside the name of a versioned native library.
const VERSIONED_LIBRARY: &str = ".so.";

/// The end of a package that runs on every system.
const PURE_PACKAGE: &str = "-py3-none-any.whl";

/// The folder of a plugin's packages.
const PACKAGES_FOLDER: &str = "wheels";

/// Folders of what Python made itself.
const CACHE_FOLDER: &str = "__pycache__";

/// Modules that load native code.
const NATIVE_LOADERS: [&str; 4] = ["ctypes", "_ctypes", "cffi", "_cffi_backend"];

/// Packages that open windows of their own.
const WINDOW_PACKAGES: [&str; 4] = ["PySide6", "shiboken6", "PyQt5", "PyQt6"];

/// The Python editor's own windows.
const STUDIO_WINDOWS: &str = "capsule_studio.ui";

/// Why a plugin may not use either.
const WINDOWS_REASON: &str = "plugins describe their pages with the Extension API (capsule_studio.plugins.native), which \
                              every editor draws with its own controls";

/// Modules a connector may not use: a game is built without windows.
const REFUSED_IN_CONNECTORS: [&str; 6] = ["ctypes", "cffi", "PySide6", "shiboken6", "PyQt5", "PyQt6"];

/// Calls that import the module a text names.
const IMPORT_CALLS: [&str; 2] = ["import_module(", "__import__("];

/// The quotes of a text.
const QUOTES: [char; 2] = ['"', '\''];

/// Every file below a folder, in order.
fn files_below(folder: &Path) -> Vec<PathBuf> {
   let mut found = Vec::new();
   let mut folders = vec![folder.to_path_buf()];

   while let Some(folder) = folders.pop() {
      for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
         let path = entry.path();

         if !path.is_dir() {
            found.push(path);
         } else {
            folders.push(path);
         }
      }
   }

   found.sort();
   found
}

/// A module's name at the start of a text.
fn module_at(text: &str) -> &str {
   text
      .trim_start()
      .split([' ', '#', ';', ','])
      .next()
      .unwrap_or_default()
      .trim_end()
}

/// The outermost package of a module.
fn package_of(module: &str) -> &str {
   module.split('.').next().unwrap_or_default()
}

/// The names a list of imports holds, without comments and brackets.
fn names_in(list: &str) -> impl Iterator<Item = &str> {
   let list = list.split('#').next().unwrap_or_default();
   list
      .split(',')
      .map(|name| module_at(name.trim_start_matches([' ', '('])))
}

/// The name of the Python editor's windows when a module is one of them, or the package when it is one with windows.
fn windows_in(module: &str) -> Option<&str> {
   let package = package_of(module);
   let is_own = module
      .strip_prefix(STUDIO_WINDOWS)
      .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));

   if is_own {
      Some(STUDIO_WINDOWS)
   } else {
      WINDOW_PACKAGES.contains(&package).then_some(package)
   }
}

/// The modules a line of Python imports: "import a, b", "from a import b" (a, and a.b, which may be one), and
/// import_module("a") as well.
fn imported(line: &str) -> Vec<String> {
   let start = line.trim_start();

   if let Some(rest) = start.strip_prefix("from ") {
      let module = module_at(rest);
      let names = rest.split_once(" import ").map_or("", |(_, names)| names);
      let inside = names_in(names)
         .filter(|name| !name.is_empty())
         .map(|name| format!("{module}.{name}"));
      return std::iter::once(module.to_string()).chain(inside).collect();
   }

   if let Some(names) = start.strip_prefix("import ") {
      return names_in(names).map(str::to_string).collect();
   }

   let named = IMPORT_CALLS.iter().filter_map(|call| {
      let (_, given) = line.split_once(call)?;
      let given = given.trim_start();
      let quote = given.chars().next().filter(|quote| QUOTES.contains(quote))?;
      given[1..].split(quote).next().map(str::to_string)
   });
   named.collect()
}

/// Every module a file imports, with the line.
fn imports_of(file: &Path) -> Vec<(String, usize)> {
   let text = std::fs::read_to_string(file).unwrap_or_default();
   let lines = (1..).zip(text.lines());
   lines
      .flat_map(|(number, line)| imported(line).into_iter().map(move |module| (module, number)))
      .collect()
}

fn is_python(file: &Path) -> bool {
   file.extension().is_some_and(|end| end == "py")
}

/// Refuses a plugin that holds more than Python code.
pub fn check(plugin: &PluginInfo) -> Outcome<()> {
   let id = &plugin.id;
   let is_cached = |file: &Path| file.iter().any(|part| part == CACHE_FOLDER);
   let files: Vec<PathBuf> = files_below(&plugin.folder)
      .into_iter()
      .filter(|file| !is_cached(file))
      .collect();
   let shown = |file: &Path| {
      file
         .strip_prefix(&plugin.folder)
         .unwrap_or(file)
         .display()
         .to_string()
   };

   for file in &files {
      let name = file
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .to_lowercase();

      if NATIVE_ENDS.iter().any(|end| name.ends_with(end)) || name.contains(VERSIONED_LIBRARY) {
         refuse!(
            "plugin {id}: {} is a native binary; plugins are pure Python only",
            shown(file)
         );
      }

      if name.ends_with(".whl") && !name.ends_with(PURE_PACKAGE) {
         refuse!(
            "plugin {id}: {} is not a py3-none-any wheel; plugins take pure-Python packages only",
            shown(file)
         );
      }
   }

   for file in files.iter().filter(|file| is_python(file)) {
      for (module, number) in imports_of(file) {
         let package = package_of(&module);

         if NATIVE_LOADERS.contains(&package) {
            refuse!(
               "plugin {id}: {}:{number} imports {package}; plugins may not load native code",
               shown(file)
            );
         }

         if let Some(windows) = windows_in(&module) {
            refuse!(
               "plugin {id}: {}:{number} imports {windows}; {WINDOWS_REASON}",
               shown(file)
            );
         }
      }
   }

   for package in &plugin.wheels {
      if !package.ends_with(PURE_PACKAGE) || !plugin.folder.join(PACKAGES_FOLDER).join(package).is_file() {
         refuse!(
            "plugin {id}: pure_python_deps {} must be a py3-none-any wheel in wheels/",
            repr_text(package)
         );
      }
   }

   Ok(())
}

/// Refuses a connector the engine's build would refuse: it runs without windows, and holds Python code only.
pub fn check_connector(connector: &ConnectorInfo) -> Outcome<()> {
   let id = &connector.id;
   let folder = &connector.folder;
   let files = files_below(folder);
   let shown = |file: &Path| file.strip_prefix(folder).unwrap_or(file).display().to_string();

   for file in &files {
      let end = file
         .extension()
         .unwrap_or_default()
         .to_string_lossy()
         .to_lowercase();

      if NATIVE_IN_BUILDS.contains(&end.as_str()) {
         refuse!(
            "plugin {id}: {} is native code; plugins are pure Python",
            shown(file)
         );
      }
   }

   if let Some(package) = connector.wheels.iter().find(|own| !own.ends_with(PURE_PACKAGE)) {
      refuse!("plugin {id}: wheel {package} is not py3-none-any");
   }

   let top = folder.join(package_of(&connector.module));
   let single = top.with_extension("py");
   let is_source = |file: &&PathBuf| is_python(file) && (file.starts_with(&top) || **file == single);

   for file in files.iter().filter(is_source) {
      for (module, number) in imports_of(file) {
         if REFUSED_IN_CONNECTORS.contains(&package_of(&module)) {
            refuse!(
               "plugin {id}: {}:{number} imports {module}; connectors are pure Python and run in headless builds",
               shown(file)
            );
         }
      }
   }

   Ok(())
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn import_lines_name_their_modules() {
      assert_eq!(
         imported("   import os.path, ctypes as c  # both"),
         ["os.path", "ctypes"]
      );
      assert_eq!(
         imported("from PySide6.QtCore import (Qt,"),
         ["PySide6.QtCore", "PySide6.QtCore.Qt"]
      );
      assert_eq!(imported("from . import moods"), [".", "..moods"]);
      assert_eq!(imported("x = importlib.import_module('cffi')"), ["cffi"]);
      assert!(imported("important = 1").is_empty());
   }

   #[test]
   fn modules_with_windows_are_known() {
      let of_line = |line: &str| {
         imported(line)
            .iter()
            .find_map(|module| windows_in(module).map(str::to_string))
      };
      assert_eq!(
         of_line("   from PySide6 import QtWidgets").as_deref(),
         Some("PySide6")
      );
      assert_eq!(of_line("import PyQt6.QtCore as q").as_deref(), Some("PyQt6"));
      assert_eq!(
         of_line("from capsule_studio.ui.panel import EditorPanel").as_deref(),
         Some(STUDIO_WINDOWS)
      );
      assert_eq!(
         of_line("from capsule_studio import core, ui").as_deref(),
         Some(STUDIO_WINDOWS)
      );
      assert_eq!(
         of_line("from capsule_studio.plugins import native, registry"),
         None
      );
      assert_eq!(of_line("import capsule_studio.uid"), None);
   }
}
