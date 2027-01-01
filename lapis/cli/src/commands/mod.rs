//! The commands of `capsule-studio`, one module per area.

pub mod asset_manifest;
pub mod assets;
pub mod audio;
pub mod audio_renders;
pub mod audio_samples;
pub mod audio_songs;
pub mod audio_voices;
pub mod battle;
pub mod battle_ai;
pub mod battle_bench;
pub mod battle_calls;
pub mod battle_checks;
pub mod battle_combine;
pub mod battle_conditions;
pub mod battle_context;
pub mod battle_effects;
pub mod battle_field;
pub mod battle_generation;
pub mod battle_growth;
pub mod battle_items;
pub mod battle_messages;
pub mod battle_nursery;
pub mod battle_passive_slots;
pub mod battle_pipelines;
pub mod battle_record;
pub mod battle_recruiting;
pub mod battle_resources;
pub mod battle_species_fields;
pub mod battle_stages;
pub mod battle_step_effects;
pub mod battle_storage;
pub mod battle_test_saves;
pub mod battle_turn;
pub mod behaviors;
pub mod bestiary;
pub mod bestiary_parts;
pub mod build;
pub mod code_page;
pub mod common;
pub mod door;
pub mod door_binding;
pub mod draw_order;
pub mod encounters;
pub mod events;
pub mod ext;
pub mod field_rules;
pub mod font;
pub mod games;
pub mod gba_memory;
pub mod grid;
pub mod interactions;
pub mod locations;
pub mod map;
pub mod map_field;
pub mod objects;
pub mod overrides;
pub mod project;
pub mod regions;
pub mod screen_graphics;
pub mod screen_plan;
pub mod script;
pub mod sprite;
pub mod text;
pub mod text_box;
pub mod text_table;
pub mod tile_animation;
pub mod tileset;
pub mod usage;
pub mod world;

use crate::parser::Parser;

/// The order the help lists the commands in.
const ORDER: &str = "validate sprite text credits world map tileset levels modes battle script project new template \
                     map-field behaviors text-table font text-box manifest door door-binding draw-order screen-gfx \
                     screen-plan gba-memory interactions audio sample usage exclude build bestiary regions \
                     encounters events locations objects overrides ext";

/// Adds every area's commands.
pub fn register(top: &mut Parser) {
   script::register(top);
   assets::register(top);
   sprite::register(top);
   text::register(top);
   text_table::register(top);
   font::register(top);
   text_box::register(top);
   asset_manifest::register(top);
   screen_graphics::register(top);
   screen_plan::register(top);
   door::register(top);
   gba_memory::register(top);
   world::register(top);
   map::register(top);
   tileset::register(top);
   field_rules::register(top);
   map_field::register(top);
   behaviors::register(top);
   interactions::register(top);
   door_binding::register(top);
   draw_order::register(top);
   encounters::register(top);
   events::register(top);
   locations::register(top);
   objects::register(top);
   overrides::register(top);
   battle::register(top);
   bestiary::register(top);
   regions::register(top);
   project::register(top);
   usage::register(top);
   games::register(top);
   audio::register(top);
   build::register(top);
   ext::register(top);
   top.in_order(ORDER);
}
