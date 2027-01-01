/// @file
/// See script_language.h.
#include "scripts/script_language.h"

#include <algorithm>
#include <cstdint>
#include <limits>

namespace jasper
{

namespace
{

const std::set<std::string> kWords = {
   "flag", "var", "const", "native", "script", "map_scripts", "when", "game", "not", "goto", "call", "of", "return",
   "end", "if", "else", "while", "switch", "case", "default", "set", "clear", "random", "msg", "msgbox", "wait_button",
   "close_msg", "yesno", "choice", "cancel", "delay", "yes", "no", "true", "false", "waits", "value", "move", "face",
   "hide", "show", "self", "player", "route", "wait_moves", "input_number", "wait_key", "msg_pos", "warp", "place",
   "scroll", "tint", "flash", "shake", "timer", "encounters", "pos_x", "pos_y", "facing", "map_index", "steps",
   "vehicle", "role_get", "role_set"};

/// Every kind of plot statement from this one on answers, except for the visit.
constexpr const char* kFirstPlotAnswer = "pick";
constexpr const char* kPlotVisit = "visit";

} // namespace

const std::map<std::string, ScriptLanguage::Type> ScriptLanguage::kTypes = {
   {"u8", {sizeof(uint8_t), std::numeric_limits<uint8_t>::max()}},
   {"u16", {sizeof(uint16_t), std::numeric_limits<uint16_t>::max()}},
   {"u32", {sizeof(uint32_t), std::numeric_limits<int32_t>::max()}}};
const std::set<std::string> ScriptLanguage::kConditionTriggers = {"on_frame", "on_warp_into"};
const ScriptLanguage::Words ScriptLanguage::kDirections = {"down", "up", "left", "right"};
const ScriptLanguage::Words ScriptLanguage::kFaces = {"player", "self", "opposite_player", "encounter"};
const ScriptLanguage::Words ScriptLanguage::kMessageBoxes = {"npc", "sign", "yesno", "autoclose"};
const ScriptLanguage::Words ScriptLanguage::kMessagePositions = {"bottom", "middle", "top"};
const std::set<std::string> ScriptLanguage::kAssignments = {"=", "+=", "-=", "*=", "/=", "%=", "|=", "&="};
const std::set<std::string> ScriptLanguage::kLevels = {"world", "region", "subregion"};
const std::set<std::string> ScriptLanguage::kSelfSwitches = {"A", "B", "C", "D"};
const ScriptLanguage::Words ScriptLanguage::kFieldStatements = {
   "lock", "release", "wait_msg", "remove", "visible", "set_template", "door", "weather", "fade", "set_metatile",
   "respawn", "set_warp", "sound", "wait_sound", "mart", "wait_state", "override", "prop", "order", "menu", "name",
   "counter", "stat", "set_metatiles", "flicker_metatile"};

ScriptLanguage::ScriptLanguage(ScriptMachine table)
   : machine(std::move(table)),
     compares(machine.words("Compare")),
     lifetimes(machine.words("Lifetime")),
     triggers(machine.words("TriggerKind")),
     transitions(machine.words("Transition")),
     queries(machine.values("Query", "object")),
     warp_slots(machine.words("WarpSlot")),
     encounter_kinds(machine.words("EncounterOp")),
     encounter_fields(machine.words("EncounterField")),
     encounter_sides({{"a", machine.constant("kEncounterSideA")}, {"b", machine.constant("kEncounterSideB")},
                      {"c", machine.constant("kEncounterSideC")},
                      {"current", machine.constant("kEncounterSideCurrent")}}),
     encounter_texts({{"intro", machine.constant("kEncounterHasIntro")},
                      {"defeat", machine.constant("kEncounterHasDefeat")},
                      {"cannot", machine.constant("kEncounterHasCannot")}}),
     encounter_bits({{"pair", machine.constant("kEncounterPair")}, {"rematch", machine.constant("kEncounterRematch")},
                     {"no_music", machine.constant("kEncounterNoMusic")}}),
     party_kinds(machine.words("PartyOp")),
     dex_kinds(machine.words("DexOp")),
     plot_kinds(machine.words("PlotOp")),
     member_fields(machine.words("MemberField")),
     message_flags({{"nowait", machine.constant("kMessageNoWait")}, {"instant", machine.constant("kMessageInstant")},
                    {"autoscroll", machine.constant("kMessageAutoScroll")}}),
     object_words({{"camera", machine.constant("kObjectCamera")}, {"last", machine.constant("kObjectLast")},
                   {"selected", machine.constant("kObjectSelected")},
                   {"encounter", machine.constant("kObjectEncounter")}}),
     keywords(kWords)
{
   plot_answers.insert(std::ranges::find(plot_kinds, kFirstPlotAnswer), plot_kinds.end());
   plot_answers.erase(kPlotVisit);
   std::map<std::string, json::Value> operands = machine.values("SoundOp", "operands");

   for (const std::string& word : machine.words("SoundOp"))
   {
      sounds.emplace_back(word, static_cast<int>(operands[word].whole().value_or(0)));
   }

   keywords.insert(lifetimes.begin(), lifetimes.end());

   for (const auto& [name, type] : kTypes)
   {
      keywords.insert(name);
   }
}

} // namespace jasper
