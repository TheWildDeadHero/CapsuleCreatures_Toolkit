//! The Assets page: everything an asset manifest holds, one tab per kind.

mod affine_animations;
mod animation;
mod animation_script;
mod asset_keys;
mod assets_page;
mod code_page;
mod credits;
mod desk;
mod doors;
mod fonts;
mod manifest_panel;
mod markup;
mod menu_styles;
mod picture_view;
mod playback;
mod sandbox_scenes;
mod scanline_effects;
mod screen_graphics;
mod screen_plans;
mod script_timeline;
mod session;
mod settings;
mod sprite_grid;
mod sprite_import;
mod text_boxes;
mod text_languages;
mod text_tables;
mod texts;

use std::rc::Rc;

use super::page::Page;
use super::scripts::ExtensionsPage;
use super::{GameRef, plugins};
use desk::Tab;

pub use assets_page::AssetsPage;
pub use code_page::CodePagePage;
pub use session::AssetSession;

/// The tabs for a manifest, in order.
fn tabs(session: &Rc<AssetSession>) -> Vec<Box<dyn Page>> {
   let mut tabs: Vec<Box<dyn Page>> = vec![
      Box::new(Tab(animation::AnimationPanel::new(session))),
      Box::new(Tab(animation_script::AnimationScriptPanel::new(session))),
      Box::new(Tab(affine_animations::AffineAnimationsPanel::new(session))),
      Box::new(Tab(scanline_effects::ScanlineEffectsPanel::new(session))),
      Box::new(Tab(sandbox_scenes::SandboxScenesPanel::new(session))),
      Box::new(ExtensionsPage::default()),
      Box::new(Tab(doors::DoorsPanel::new(session))),
      Box::new(Tab(texts::TextsPanel::new(session))),
      Box::new(Tab(credits::CreditsPanel::new(session))),
      Box::new(Tab(text_tables::TextTablesPanel::new(session))),
      Box::new(Tab(fonts::FontsPanel::new(session))),
      Box::new(Tab(text_boxes::TextBoxesPanel::new(session))),
      Box::new(Tab(menu_styles::MenuStylesPanel::new(session))),
      Box::new(Tab(screen_graphics::ScreenGraphicsPanel::new(session))),
      Box::new(Tab(screen_plans::ScreenPlansPanel::new(session))),
      Box::new(Tab(manifest_panel::ManifestPanel::new(session))),
   ];
   tabs.extend(plugins::tabs_for(&session.game, &[plugins::ASSETS_HOST]));
   tabs
}

/// The Assets page of a game.
pub fn assets_page(game: &GameRef) -> AssetsPage {
   AssetsPage::new(game, tabs)
}
