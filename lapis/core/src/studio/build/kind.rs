//! The build types: what a build makes, and whether the game starts after it.

/// An entry of the list of build types.
#[derive(Debug, PartialEq, Eq)]
pub struct BuildType {
   /// Its name in the settings and in commands.
   pub id: &'static str,
   /// What the list and messages call it.
   pub title: &'static str,
   /// What it does.
   pub tip: &'static str,
   /// Whether it makes the debug preset, and not the release preset.
   pub is_debug: bool,
   /// Whether it starts the result.
   pub starts: bool,
   /// Whether it can be made for all targets at once.
   pub takes_all_targets: bool,
}

/// Makes the debug preset.
pub const BUILD_ONLY: BuildType = BuildType {
   id: "build",
   title: "Build",
   tip: "Build the debug preset",
   is_debug: true,
   starts: false,
   takes_all_targets: false,
};

/// Makes the release preset, for one target or all.
pub const RELEASE_BUILD: BuildType = BuildType {
   id: "release",
   title: "Release build",
   tip: "Build the release preset",
   is_debug: false,
   starts: false,
   takes_all_targets: true,
};

/// Makes the debug preset, then starts the game.
pub const BUILD_AND_TEST: BuildType = BuildType {
   id: "test",
   title: "Build and test",
   tip: "Build the debug preset and start it",
   is_debug: true,
   starts: true,
   takes_all_targets: false,
};

/// Every build type in the order of the list; the first is the default.
pub static BUILD_TYPES: [BuildType; 3] = [BUILD_ONLY, RELEASE_BUILD, BUILD_AND_TEST];

/// The build type with a name.
pub fn build_type(id: &str) -> Option<&'static BuildType> {
   BUILD_TYPES.iter().find(|known| known.id == id)
}
