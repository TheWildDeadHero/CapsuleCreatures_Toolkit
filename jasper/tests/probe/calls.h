/// @file
/// Calls of single functions of the core, for the comparisons with the Python editor in tests/parity.
#pragma once

#include "compilers/world_names.h"
#include "compilers/assets/table_text_compiler.h"
#include "json/value.h"

namespace jasper::probe
{

/// Answers a call.
/// @param request  "call" names it; the rest are its arguments
json::Value answer(const json::Object& request);

/// Runs one change on a tileset file and gives the manifest after it.
json::Value edit_tileset(const json::Object& request);

/// Runs one change on a world and gives its files after it, what the changed part shows, and its problems.
json::Value edit_world(const json::Object& request);
json::Value edit_overrides(const json::Object& request);

/// @name Plugins and their data (plugin_calls.cpp)
///@{
json::Value check_version(const json::Object& request);
json::Value read_plugin(const json::Object& request);
json::Value list_plugins(const json::Object& request);
json::Value check_block(const json::Object& request);
json::Value ask_plugins(const json::Object& request);
json::Value edit_plugin_data(const json::Object& request);
///@}

/// The codes a code page's font needs.
json::Value describe_page(const json::Object& request);

/// Encodes a text, decodes it again and lists the characters its code page lacks.
json::Value encode_text(const json::Object& request);

/// The declarations of a script source.
json::Value parse_script(const json::Object& request);

/// Compiles a game's scripts: the errors and warnings, and the bank when there is no error.
json::Value compile_scripts(const json::Object& request);

/// Compiles a game's scripts as the Scripts page does, with all the manifests they name.
json::Value compile_game(const json::Object& request);

/// The same, for scripts whose messages are not compared: their bank, or an error.
json::Value compile_outcome(const json::Object& request);

/// Compiles a sequence.
json::Value compile_sequence(const json::Object& request);

/// Compiles one of a world's own sections.
json::Value compile_section(const json::Object& request);

/// Compiles a world's locations.
json::Value compile_locations(const json::Object& request);

/// Compiles a world's encounters.
json::Value compile_encounters(const json::Object& request);

/// Compiles a world's events, objects and step hooks.
json::Value compile_events(const json::Object& request);

/// Reads a world's tree of regions and gives every rule its maps come to.
json::Value read_tree(const json::Object& request);

/// What the Scripts page shows for a game, or its files after one change.
json::Value use_scripts_page(const json::Object& request);

/// Changes a field profile and reads it as the Field frame tab does.
json::Value edit_field(const json::Object& request);

/// Changes a code page.
json::Value edit_code_page(const json::Object& request);

/// A game's texts, the characters a page lacks for them, and what is wrong with the game's font for that page.
json::Value read_game_texts(const json::Object& request);

/// Changes a build setting and reads them all again.
json::Value edit_build_settings(const json::Object& request);

/// What a build folder says a game uses, and the exclusion manifest of chosen items.
json::Value read_build_usage(const json::Object& request);

/// The memory settings and programs of a build folder and a build log, and the folder's cache after changes.
json::Value read_build_memory(const json::Object& request);

/// Makes a new game or a copy of a sample, or gives the names a game's name comes to.
json::Value make_game(const json::Object& request);

/// Adds a world to a game, or makes it an empty one: what an import brings, and what was done.
json::Value add_world(const json::Object& request);

/// Uses a page of a game at random; see page_calls.cpp.
json::Value use_page(const json::Object& request);

/// Compiles an asset manifest: the C++ table, how the texts fit and what was read.
json::Value compile_assets(const json::Object& request);

/// Joins an asset manifest with those it includes.
json::Value expand_assets(const json::Object& request);

/// @name Edits of an asset manifest, a font and a text table, one after another (edit_run.h)
/// @{
json::Value edit_assets(const json::Object& request);
json::Value edit_font(const json::Object& request);
json::Value edit_text_table(const json::Object& request);
/// @}

/// The edits of a manifest's doors, and how each looks.
json::Value edit_doors(const json::Object& request);

/// @name Text box styles and menus: edits, settings, a text typed, a menu run, and keys read
/// @{
json::Value edit_boxes(const json::Object& request);
json::Value list_box_settings(const json::Object& request);
json::Value type_text(const json::Object& request);
json::Value run_menu(const json::Object& request);
json::Value parse_keys(const json::Object& request);
/// @}

/// What can stand in braces in a game's texts.
json::Value name_markup(const json::Object& request);

/// What a box without a frame shows each time a text waits.
json::Value draw_box_screens(const json::Object& request);

/// An imported image brought to a sprite's size.
json::Value fit_image(const json::Object& request);

/// The code page, scripts and placeholders of the game a file belongs to.
json::Value find_writing(const json::Object& request);

/// A text as the game's screen shows it, what is wrong with it, and the credits it holds.
json::Value preview_text(const json::Object& request);

/// The edits of a screen's tiles, maps and palettes, and of a screen plan.
///@{
json::Value edit_screen_graphics(const json::Object& request);
json::Value edit_screen_plan(const json::Object& request);
///@}

/// A map entry read from words, and one in words.
///@{
json::Value parse_map_entry(const json::Object& request);
json::Value show_map_entry(const json::Object& request);
///@}

/// A fade's calls, the fields of a plan's items, and a new plan beside a manifest.
///@{
json::Value run_fade(const json::Object& request);
json::Value list_plan_fields(const json::Object& request);
json::Value create_plan(const json::Object& request);
///@}

/// Animation scripts: a text assembled, a bank read, a script run.
///@{
json::Value assemble_animation(const json::Object& request);
json::Value read_animation(const json::Object& request);
json::Value run_animation(const json::Object& request);
///@}

/// Affine animations, scanline effects, and the scenes of the engine's sandbox.
///@{
json::Value run_affine(const json::Object& request);
json::Value run_scanline(const json::Object& request);
json::Value list_scenes(const json::Object& request);
///@}

/// The commands of virtual machines some manifests declare, with what is known about them.
json::Value load_vm_extensions(const json::Object& request);

/// @name A battle's rules: a ruleset compiled, a pipeline run
///@{
json::Value compile_ruleset(const json::Object& request);
json::Value run_pipeline(const json::Object& request);
///@}

/// @name Effect logic: read, written again, compiled, and a point handler run
///@{
json::Value parse_logic(const json::Object& request);
json::Value format_logic(const json::Object& request);
json::Value compile_logic(const json::Object& request);
json::Value run_point(const json::Object& request);

/// Compiles a whole battle: its C++ and the numbers of its names.
json::Value compile_battle(const json::Object& request);

/// Takes steps of editing in a battle.
json::Value edit_battle(const json::Object& request);

/// Renames in a game whose scripts and battle data are open together, saved once at the end or undone.
json::Value rename_everywhere(const json::Object& request);

/// What is wrong with a battle's logic and what its handlers need; what logic can be written with; an owner's
/// statements; changes of an owner's statements.
json::Value check_logic(const json::Object& request);
json::Value list_logic(const json::Object& request);
json::Value show_logic_owner(const json::Object& request);
json::Value edit_logic(const json::Object& request);

/// What a battle's data makes of something: a record's computed roles, a record in another game, a combination, a
/// call, what a party can do, a hit.
json::Value derive_record(const json::Object& request);
json::Value transfer_record(const json::Object& request);
json::Value preview_combination(const json::Object& request);
json::Value preview_call(const json::Object& request);
json::Value preview_party(const json::Object& request);
json::Value trace_damage(const json::Object& request);

/// The test bench: a scenario checked, a new one, its tables and texts, and what a run printed.
json::Value check_scenario(const json::Object& request);
json::Value start_scenario(const json::Object& request);
json::Value scenario_rows(const json::Object& request);
json::Value read_scenario_choices(const json::Object& request);
json::Value read_scenario_answers(const json::Object& request);
json::Value write_scenario_texts(const json::Object& request);
json::Value compare_bench_texts(const json::Object& request);
json::Value read_generators(const json::Object& request);
json::Value read_bench_records(const json::Object& request);
json::Value run_bench(const json::Object& request);

/// Every panel of the Battle page.
json::Value walk_battle_page(const json::Object& request);

/// Test saves: edited, checked, made into an image; and the shapes of what scripts save.
json::Value edit_save(const json::Object& request);
json::Value build_save_image(const json::Object& request);
json::Value check_save(const json::Object& request);
json::Value report_save(const json::Object& request);
json::Value create_save(const json::Object& request);
json::Value list_save_shapes(const json::Object& request);
json::Value record_save_shapes(const json::Object& request);
///@}

/// The code page and placeholders a request names by their files.
table_texts::Writing read_writing(const json::Object& request);

/// The names table a request carries, as the engine's script compiler made it.
WorldNames read_names(const json::Object& request);

/// @name A game's bestiary: compiled, its names, what uses the battle's names, edited, started, and its fields' texts
///@{
json::Value compile_bestiary(const json::Object& request);
json::Value name_bestiary(const json::Object& request);
json::Value find_bestiary_uses(const json::Object& request);
json::Value edit_bestiary(const json::Object& request);
json::Value create_bestiary(const json::Object& request);
json::Value read_bestiary_texts(const json::Object& request);
json::Value show_bestiary_share(const json::Object& request);
///@}

/// @name The audio compiler: listings and bytes of songs, samples, MIDI files, manifests
///@{
json::Value assemble_song(const json::Object& request);
json::Value decode_song(const json::Object& request);
json::Value compress_levels(const json::Object& request);
json::Value convert_sample(const json::Object& request);
json::Value convert_midi(const json::Object& request);
json::Value check_audio(const json::Object& request);
json::Value compile_audio(const json::Object& request);

/// The audio editor: changes of a manifest, an envelope's curve, a song as the editor shows it.
json::Value edit_audio(const json::Object& request);
json::Value draw_envelope(const json::Object& request);
json::Value view_song(const json::Object& request);
///@}

/// @name Building a game
///@{
json::Value build_command(const json::Object& request);
json::Value build_plans(const json::Object& request);
///@}

/// @name Previews of sounds, and what is heard of them
///@{
json::Value make_preview(const json::Object& request);
json::Value play_pair(const json::Object& request);
json::Value listen_to_sound(const json::Object& request);
json::Value listen_to_pair(const json::Object& request);
///@}

} // namespace jasper::probe
