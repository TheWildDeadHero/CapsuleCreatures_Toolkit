//! Takes the target packages of ../../peridot into the program, so that no target is named in the code.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// The target packages' folder and the list of their limits, from this package's folder.
const PACKAGES: &str = "../../peridot/targets";
const REGISTRY: &str = "../../peridot/limits.json";

/// A package's manifest in its folder.
const MANIFEST: &str = "target.json";

/// The file this writes for `src/packages`.
const WRITTEN: &str = "target_packages.rs";

fn folder_in(variable: &str) -> PathBuf {
   PathBuf::from(env::var_os(variable).expect("cargo sets it"))
}

/// A text of a file, as an expression.
fn text_of(file: &Path) -> String {
   format!("include_str!({:?})", file.display().to_string())
}

fn main() -> io::Result<()> {
   let here = folder_in("CARGO_MANIFEST_DIR");
   let folder = here.join(PACKAGES);
   let mut manifests: Vec<PathBuf> = fs::read_dir(&folder)?
      .flatten()
      .map(|entry| entry.path().join(MANIFEST))
      .filter(|file| file.is_file())
      .collect();
   manifests.sort();
   let texts: Vec<String> = manifests.iter().map(|file| text_of(file)).collect();
   let code = format!(
      "/// The manifests of the target packages.\nconst MANIFESTS: &[&str] = &[{}];\n\n/// The list of every \
       limit.\nconst REGISTRY: &str = {};\n",
      texts.join(", "),
      text_of(&here.join(REGISTRY))
   );

   println!("cargo:rerun-if-changed={PACKAGES}");
   println!("cargo:rerun-if-changed={REGISTRY}");
   fs::write(folder_in("OUT_DIR").join(WRITTEN), code)
}
