/// @file
/// Answers calls of single functions of the core: one JSON request a line in, one JSON answer a line out. The scripts
/// in tests/parity use it; it is no part of the application.
#include <iostream>
#include <map>
#include <string>

#include "calls.h"
#include "errors.h"
#include "json/json_text.h"

namespace jasper::probe
{

json::Value answer(const json::Object& request)
{
   using Call = json::Value (*)(const json::Object&);
   static const std::map<std::string, Call> kCalls = {
      {"tileset", edit_tileset},
      {"audio.assemble", assemble_song},
      {"audio.decode", decode_song},
      {"audio.dpcm", compress_levels},
      {"audio.sample", convert_sample},
      {"audio.midi", convert_midi},
      {"audio.check", check_audio},
      {"audio.compile", compile_audio},
      {"audio.edits", edit_audio},
      {"audio.envelope", draw_envelope},
      {"audio.view", view_song},
      {"audio.preview", make_preview},
      {"audio.pair", play_pair},
      {"build.command", build_command},
      {"build.plans", build_plans},
      {"audio.listen", listen_to_sound},
      {"audio.listen_pair", listen_to_pair},
      {"world edit", edit_world},
      {"world.overrides", edit_overrides},
      {"plugins.satisfies", check_version},
      {"plugins.manifest", read_plugin},
      {"plugins.all", list_plugins},
      {"plugins.block", check_block},
      {"plugins.ask", ask_plugins},
      {"plugins.data", edit_plugin_data},
      {"page", describe_page},
      {"encode", encode_text},
      {"parse", parse_script},
      {"scripts", compile_scripts},
      {"scripts.compile", compile_game},
      {"scripts.outcome", compile_outcome},
      {"sequence", compile_sequence},
      {"section", compile_section},
      {"locations", compile_locations},
      {"encounters", compile_encounters},
      {"events", compile_events},
      {"tree", read_tree},
      {"scripts page", use_scripts_page},
      {"field", edit_field},
      {"code page", edit_code_page},
      {"game texts", read_game_texts},
      {"build settings", edit_build_settings},
      {"build usage", read_build_usage},
      {"build memory", read_build_memory},
      {"game", make_game},
      {"add world", add_world},
      {"assets.compile", compile_assets},
      {"assets.expand", expand_assets},
      {"assets.edits", edit_assets},
      {"fonts.edits", edit_font},
      {"boxes.edits", edit_boxes},
      {"boxes.settings", list_box_settings},
      {"boxes.type", type_text},
      {"boxes.menu", run_menu},
      {"boxes.keys", parse_keys},
      {"screens.graphics", edit_screen_graphics},
      {"screens.plan", edit_screen_plan},
      {"screens.entry", parse_map_entry},
      {"screens.entry_text", show_map_entry},
      {"screens.fade", run_fade},
      {"screens.fields", list_plan_fields},
      {"screens.files", create_plan},
      {"doors.edits", edit_doors},
      {"text_tables.edit", edit_text_table},
      {"text_tables.names", name_markup},
      {"text_tables.screens", draw_box_screens},
      {"images.fit", fit_image},
      {"anim.assemble", assemble_animation},
      {"anim.read", read_animation},
      {"anim.run", run_animation},
      {"anim.affine", run_affine},
      {"anim.scanline", run_scanline},
      {"anim.scenes", list_scenes},
      {"vm.load", load_vm_extensions},
      {"texts.context", find_writing},
      {"texts.preview", preview_text},
      {"page.use", use_page}, {"battle.page", walk_battle_page},
      {"ruleset.compile", compile_ruleset},
      {"ruleset.pipeline", run_pipeline},
      {"effect.parse", parse_logic},
      {"effect.format", format_logic},
      {"effect.compile", compile_logic},
      {"effect.point", run_point},
      {"battle.compile", compile_battle},
      {"battle.steps", edit_battle},
      {"renames.run", rename_everywhere},
      {"logic.check", check_logic},
      {"logic.catalog", list_logic},
      {"logic.owner", show_logic_owner},
      {"bestiary.compile", compile_bestiary},
      {"bestiary.names", name_bestiary},
      {"bestiary.uses", find_bestiary_uses},
      {"bestiary.edits", edit_bestiary},
      {"bestiary.create", create_bestiary},
      {"bestiary.texts", read_bestiary_texts},
      {"bestiary.percent", show_bestiary_share},
      {"logic.edits", edit_logic},
      {"battle.derived", derive_record},
      {"battle.transfer", transfer_record},
      {"battle.combine", preview_combination},
      {"battle.call", preview_call},
      {"battle.party", preview_party},
      {"battle.damage", trace_damage},
      {"bench.check", check_scenario},
      {"bench.start", start_scenario},
      {"bench.cells", scenario_rows},
      {"bench.choices", read_scenario_choices},
      {"bench.answers", read_scenario_answers},
      {"bench.texts", write_scenario_texts},
      {"bench.difference", compare_bench_texts},
      {"bench.generators", read_generators},
      {"bench.records", read_bench_records},
      {"bench.run", run_bench},
      {"save.steps", edit_save},
      {"save.image", build_save_image},
      {"save.problems", check_save},
      {"save.report", report_save},
      {"save.create", create_save},
      {"save.shapes", list_save_shapes},
      {"save.record", record_save_shapes},
   };

   if (auto call = kCalls.find(request.text_or("call", "")); call != kCalls.end())
   {
      return call->second(request);
   }

   throw DocumentError("unknown call");
}

} // namespace jasper::probe

int main()
{
   using namespace jasper;

   for (std::string line; std::getline(std::cin, line);)
   {
      json::Object answer;

      try
      {
         json::Value request = json::parse(line);
         answer.set("ok", probe::answer(request.object() != nullptr ? *request.object() : json::Object()));
      }
      catch (const std::exception& e)
      {
         answer.set("error", e.what());
      }

      std::cout << json::format_flat(answer) << '\n';
   }

   return 0;
}
