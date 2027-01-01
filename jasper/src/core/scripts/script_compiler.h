/// @file
/// Compiles a game's scripts (the engine's tools/script_compiler.py) for checks: every error and warning a build would
/// give, and the sizes.
///
/// Its parts: script_compiler.cpp holds the run and the declarations, script_values.cpp values, conditions and texts,
/// script_writers.cpp the language's own statements, script_field_writers.cpp and script_game_writers.cpp the other
/// statements, and script_banker.cpp the finished bank.
#pragma once

#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "game_text/code_page.h"
#include "json/value.h"
#include "ordered_map.h"
#include "scripts/script_bank.h"
#include "scripts/script_battle.h"
#include "scripts/script_bestiary.h"
#include "scripts/script_code.h"
#include "scripts/script_language.h"
#include "scripts/script_parser.h"
#include "scripts/script_placeholders.h"
#include "scripts/script_settings.h"
#include "scripts/script_world.h"

namespace jasper
{

class ScriptCompiler
{
public:
   using Declarations = OrderedMap<ScriptNode>;
   using Ids = std::map<std::string, int>;

   /// What a compile reads besides the manifest.
   struct Inputs
   {
      /// Reads a source by its path in the manifest; throws StudioError.
      std::function<std::string(const std::string& path)> source;
      std::shared_ptr<const CodePage> page;

      /// The kinds of the game's assets by key, or nothing without an asset manifest.
      std::optional<std::map<uint32_t, std::string>> assets = {};
      std::optional<ScriptWorld> world = {};

      /// Reads the game's battle manifest; it is asked only when the manifest names one.
      std::function<ScriptBattle()> battle = [] { return ScriptBattle(); };

      /// Reads the game's bestiary, or gives nothing without one.
      std::function<std::optional<ScriptBestiary>()> bestiary = [] { return std::nullopt; };
      /// Checks the shapes of older builds' saves; throws ScriptError when their file is wrong.
      std::function<void()> save_history = [] {};
   };

   /// Compiles a game's scripts.
   /// @param manifest  the scripts manifest
   /// @param language  must outlive this
   ScriptCompiler(const json::Object& manifest, const ScriptLanguage& language, Inputs inputs);

   ScriptCompiler(const ScriptCompiler&) = delete;
   ScriptCompiler& operator=(const ScriptCompiler&) = delete;

   /// All errors and warnings, in the order they were found.
   const std::vector<ScriptDiagnostic>& diagnostics() const;
   bool has_errors() const;

   /// The compiled scripts, or nothing when the manifest itself is wrong. With errors its content means nothing.
   const std::optional<ScriptBank>& bank() const;

   /// How often each command was written.
   const std::map<std::string, int>& operation_counts() const;

   /// The bytes flags, variables and name slots take in a save.
   int save_bytes() const;

   /// @name The declarations by name
   ///@{
   const Declarations& flags() const;
   const Declarations& variables() const;
   const Declarations& constants() const;
   const Declarations& natives() const;
   const Declarations& scripts() const;
   const Declarations& maps() const;
   const Declarations& movements() const;
   const Declarations& marts() const;
   const Declarations& route_steps() const;
   ///@}

private:
   using Statements = std::vector<const ScriptNode*>;

   /// A script, or a trigger's condition, while its statements are written.
   struct Body
   {
      ScriptCode code;
      std::set<std::string> calls = {};
      std::set<std::string> jumps = {};   ///< Scripts it goes on in without a call.
      bool waits = false;
      bool uses_self_switches = false;
   };

   /// Writes one statement.
   using Writer = void (ScriptCompiler::*)(Body& body, const ScriptNode& node);
   using Writers = std::map<std::string, Writer>;

   /// The code of all scripts, and what is known about each.
   struct Program
   {
      std::map<std::string, std::vector<uint8_t>> code;
      std::map<std::string, std::set<std::string>> calls;
      std::map<std::string, std::set<std::string>> jumps;
      std::set<std::string> waiting;
      std::set<std::string> using_self_switches;
   };

   /// A piece of code in the bank.
   struct Part
   {
      std::string name;
      std::vector<uint8_t> code;
      bool waits;
   };

   /// @name Limits several parts share
   ///@{
   static constexpr int kMaxWord = 0xFFFF;
   static constexpr int kMaxByte = 0xFF;

   /// Marks a variable among the dependencies of triggers; so there are at most as many flags, and variables.
   static constexpr int kVariableMark = 0x8000;
   ///@}

   /// @name Diagnostics
   ///@{
   void error(const std::string& reason);
   void error(const std::string& reason, const ScriptNode& node);
   void warn(const std::string& reason, const ScriptNode& node);
   ///@}

   /// @name The run (script_compiler.cpp)
   ///@{
   void run();
   std::optional<std::vector<ScriptNode>> parse(const std::string& path);
   std::vector<ScriptNode> declarations(const std::string& source, const std::string& file) const;

   /// The variables, flags and scripts that come with field effects, actions, flight points, eggs and calls.
   std::vector<std::vector<ScriptNode>> implicit_declarations(bool uses_darkness);
   std::vector<std::string> field_declarations(bool is_dark) const;

   /// How messages name where field actions and flight points stand.
   std::string field_action_file() const;

   /// A manifest's name as messages show it.
   std::string manifest_name(const char* key) const;

   /// The flags and variables that requirements of field actions and other expressions read.
   std::vector<ScriptName> requirements() const;

   /// The part of a "when" that this game takes.
   Statements chosen(const ScriptNode& node);
   bool is_chosen(const ScriptNode& node);
   void declare(const Statements& items);

   /// Declares the triggers of a map. Maps' names are apart from all others.
   void declare_map(const ScriptNode& item);
   void declare_name(const ScriptNode& item);
   void declare_variable(const std::string& name, ScriptNode item);

   /// Numbers the flags lifetime by lifetime, everything else in order.
   void number_declarations();

   /// The flags of a lifetime.
   std::vector<std::string> flags_lasting(const std::string& lifetime) const;
   ///@}

   /// @name Values (script_values.cpp)
   ///@{
   /// A number at a statement's place.
   static ScriptNode number(int64_t value, const ScriptNode& node);

   /// An operand of a node, or 0 where it has none.
   static const ScriptNode& operand(const ScriptNode& node, const char* key);

   /// An operand's value, or nothing when only the running script knows it.
   std::optional<int64_t> value_of(const ScriptNode& node);
   int map_index(const std::string& name, const ScriptNode& node);
   int level_index(const std::string& name, const ScriptNode& node);

   /// The key of a "kind:NAME" reference.
   uint32_t key(const std::string& reference, const std::string& where, const ScriptNode& node);

   /// The key of an asset that must be of a kind, as far as the game's own assets say.
   /// @param problem  what the message says before "is a KIND, not a KIND"
   uint32_t key_of_kind(const std::string& reference, const std::string& where, const std::string& kind,
                        const ScriptNode& node, const std::string& problem);

   /// The kind of an asset, or null when the game's assets are not known or lack it.
   const std::string* asset_kind(uint32_t key) const;

   /// Checks a map object's number.
   void check_object(const ScriptNode& object, const ScriptNode& node, bool allows_last = false);
   int variable_id(const std::string& name, const ScriptNode& node);
   int flag_id(const std::string& name, const ScriptNode& node);

   /// A script's number, noted as used and among the ones a body reaches.
   int script_id(const std::string& name, const ScriptNode& node, std::set<std::string>& reached);

   /// Writes the variable a field of a node names, or that there is none.
   void write_variable(Body& body, const ScriptNode& node, const char* key = "result");
   void write_operand(Body& body, const ScriptNode& node);
   void write_query(Body& body, const ScriptNode& node);

   /// Writes the operands of fields that may be missing.
   void write_operands(Body& body, const ScriptNode& node, std::initializer_list<const char*> keys);
   void write_operand_list(Body& body, const ScriptNode& node, const char* key);

   /// The number of a node's word in a kind of the machine.
   int index(const ScriptNode& node, const char* key, const char* kind) const;
   int constant(const char* name) const;

   /// Checks that a variable holds all a statement may store.
   void check_span(const ScriptNode& node, const char* key, int64_t lowest, int64_t highest, const std::string& what);
   void check_range(const std::string& name, const ScriptNode& node, std::optional<int64_t> value);
   void write_text(Body& body, const ScriptNode& node);
   CodePage::Codes text_codes(const ScriptNode& node);

   /// The place of a text's codes in the bank; equal texts share one.
   int place_of(const CodePage::Codes& codes);

   /// The place of a name shown to the player.
   int label_place(const std::string& label, const std::string& where);

   /// What a condition reads that changes without a flag or variable.
   std::set<std::string> dynamic_parts(const ScriptNode& condition) const;

   /// The flags and variables a condition reads.
   std::set<ScriptName> dependencies(const ScriptNode& condition) const;

   /// Writes a jump taken when a condition holds, or when it does not.
   void jump(Body& body, const ScriptNode& condition, const std::string& label, bool holds);
   void compare(Body& body, const ScriptNode& condition, const std::string& label, bool holds);

   /// The number of an object's switch, A to D.
   static int self_switch(const ScriptNode& node);
   ///@}

   /// @name The language's own statements (script_writers.cpp)
   ///@{
   /// Writes statements.
   /// @return whether the script can go on after them
   bool write(Body& body, const Statements& statements);
   bool write(Body& body, const ScriptNode& node);

   /// Writes a statement that decides what comes next.
   /// @return whether the script can go on after it, or nothing when it is no such statement
   std::optional<bool> write_flow(const std::string& kind, Body& body, const ScriptNode& node);
   bool write_if(Body& body, const ScriptNode& node);
   void write_switch(Body& body, const ScriptNode& node);
   void write_call_table(Body& body, const ScriptNode& node);
   static const Writers& language_writers();
   void write_set_flag(Body& body, const ScriptNode& node);
   void write_set_self(Body& body, const ScriptNode& node);
   void write_assignment(Body& body, const ScriptNode& node);
   void write_random(Body& body, const ScriptNode& node);
   void write_message(Body& body, const ScriptNode& node);
   void write_close_message(Body& body, const ScriptNode& node);
   void write_message_position(Body& body, const ScriptNode& node);
   void write_wait_button(Body& body, const ScriptNode& node);
   void write_yes_no(Body& body, const ScriptNode& node);
   void write_choice(Body& body, const ScriptNode& node);
   void write_delay(Body& body, const ScriptNode& node);
   void write_number_input(Body& body, const ScriptNode& node);
   void write_wait_key(Body& body, const ScriptNode& node);
   void write_move(Body& body, const ScriptNode& node);
   void write_face(Body& body, const ScriptNode& node);
   void write_show_object(Body& body, const ScriptNode& node);
   void write_route(Body& body, const ScriptNode& node);
   void write_wait_moves(Body& body, const ScriptNode& node);
   void write_native(Body& body, const ScriptNode& node);
   void write_warp_to(Body& body, const ScriptNode& node);
   void write_warp(Body& body, const ScriptNode& node);
   void write_place(Body& body, const ScriptNode& node);
   void write_scroll(Body& body, const ScriptNode& node);
   void write_tint(Body& body, const ScriptNode& node);
   void write_shake(Body& body, const ScriptNode& node);
   void write_timer(Body& body, const ScriptNode& node);
   void write_encounters(Body& body, const ScriptNode& node);

   /// The number of a direction, or of keeping the one there is.
   int direction_index(const ScriptNode& node, const char* key = "facing") const;

   /// Writes the map and the cell of a warp.
   void write_map(Body& body, const ScriptNode& node);
   void write_transition(Body& body, const ScriptNode& node);
   ///@}

   /// @name Statements of imported event scripts (script_field_writers.cpp)
   ///@{
   static const Writers& field_writers();
   void write_lock(Body& body, const ScriptNode& node);
   void write_wait(Body& body, const ScriptNode& node);
   void write_object_change(Body& body, const ScriptNode& node);
   void write_order(Body& body, const ScriptNode& node);
   void write_door(Body& body, const ScriptNode& node);
   void write_weather(Body& body, const ScriptNode& node);
   void write_fade(Body& body, const ScriptNode& node);
   void write_metatile(Body& body, const ScriptNode& node);
   void write_metatiles(Body& body, const ScriptNode& node);
   void write_respawn(Body& body, const ScriptNode& node);
   void write_override(Body& body, const ScriptNode& node);
   void write_set_warp(Body& body, const ScriptNode& node);
   void write_sound(Body& body, const ScriptNode& node);
   void write_wait_sound(Body& body, const ScriptNode& node);
   void write_mart(Body& body, const ScriptNode& node);
   void write_menu(Body& body, const ScriptNode& node);
   void write_prop(Body& body, const ScriptNode& node);
   void write_counter(Body& body, const ScriptNode& node);
   void write_stat(Body& body, const ScriptNode& node);
   void write_stat_get(Body& body, const ScriptNode& node);

   /// The place of the statistic a statement names, or -1 after an error.
   int place_of_stat(const ScriptNode& node);
   void write_name(Body& body, const ScriptNode& node);
   ///@}

   /// @name Statements about what a game is made of (script_game_writers.cpp)
   ///@{
   static const Writers& game_writers();
   void write_item_command(Body& body, const ScriptNode& node);

   /// Writes an item: a value, or a name of the battle manifest. Items count from 1.
   void write_item(Body& body, const ScriptNode& item, const ScriptNode& node);
   void write_box_command(Body& body, const ScriptNode& node);
   void write_box_query(Body& body, const ScriptNode& node);
   void write_transform(Body& body, const ScriptNode& node);
   void write_open_bag(Body& body, const ScriptNode& node);
   void write_time_of_day(Body& body, const ScriptNode& node);
   void write_shop(Body& body, const ScriptNode& node);
   void write_boxes(Body& body, const ScriptNode& node);
   void write_party(Body& body, const ScriptNode& node);
   void write_member(Body& body, const ScriptNode& node);
   void write_battle_setup(Body& body, const ScriptNode& node);
   void write_battle(Body& body, const ScriptNode& node);
   void write_unowned(Body& body, const ScriptNode& node);

   /// Writes that a script reads or changes a role of a party member.
   void write_role(Body& body, const ScriptNode& node);

   /// Reads some of a role's bits.
   /// @param id     the role's number
   /// @param width  its bits
   void write_role_bits(Body& body, const ScriptNode& node, int id, int width);

   /// The role a statement names by name, by a constant or by number: its number, and the role if it is known.
   std::pair<int, const ScriptBattle::Role*> role_of(const ScriptNode& node);

   /// Writes an "encounter" statement.
   /// @return whether the script can go on after it
   bool write_encounter(Body& body, const ScriptNode& node);
   void write_encounter_side(Body& body, const ScriptNode& node);
   void write_field_effect(Body& body, const ScriptNode& node);
   void write_field_action(Body& body, const ScriptNode& node);
   void write_nursery(Body& body, const ScriptNode& node);
   void write_contact(Body& body, const ScriptNode& node);
   void write_combination(Body& body, const ScriptNode& node);
   void write_members(Body& body, const ScriptNode& node, const std::string& where,
                      const ScriptBattle::CombineMethod* method);
   void write_darkness(Body& body, const ScriptNode& node);
   void write_map_view(Body& body, const ScriptNode& node);
   void write_animation(Body& body, const ScriptNode& node);
   void write_camera(Body& body, const ScriptNode& node);
   void write_picture(Body& body, const ScriptNode& node);
   void write_screen(Body& body, const ScriptNode& node);
   void write_vehicle(Body& body, const ScriptNode& node);
   void write_clock(Body& body, const ScriptNode& node);
   void write_save(Body& body, const ScriptNode& node);
   void write_dex(Body& body, const ScriptNode& node);
   void write_plot(Body& body, const ScriptNode& node);
   void write_flight(Body& body, const ScriptNode& node);
   void write_escape(Body& body, const ScriptNode& node);

   /// Writes an operand that may name something of the world. Constants come first; an unknown name stays, and writing
   /// it reports it.
   /// @param first  the number of the first name
   void write_world_name(Body& body, const ScriptNode& node, const std::vector<std::string>& names, int first);

   /// An operand that may name something of the bestiary.
   ScriptNode bestiary_operand(const ScriptNode& value, std::optional<ScriptBestiary::Space> space,
                               const std::string& where, const ScriptNode& node);
   ///@}

   /// @name The bank (script_banker.cpp)
   ///@{
   /// Compiles all scripts and lays out the bank.
   void build_bank();
   Body new_body();
   Program compile_scripts();

   /// Fills in where a script's jumps go.
   void set_targets(Body& body, const ScriptNode& node);
   void check_depths(const Program& program);

   /// Marks the scripts that wait, or use their object's switches, because one they call or jump to does.
   static void inherit(Program& program);

   /// Lays the code of scripts one after the other; equal code is stored once.
   void lay_out_code(const std::vector<Part>& parts, ScriptBank& bank);

   /// Lists the maps' triggers.
   /// @return the scripts of their conditions
   std::vector<Part> compile_triggers(const Program& program, ScriptBank& bank);
   void add_trigger(const ScriptNode& trigger, const std::string& map, const Program& program, ScriptBank& bank,
                    std::vector<Part>& conditions, std::map<std::string, int>& counts);

   /// A script that says whether a condition holds.
   std::vector<uint8_t> compile_condition(const ScriptNode& condition);

   /// The numbers of the flags and variables that decide about a trigger.
   std::vector<int> trigger_dependencies(const ScriptNode& condition, const ScriptNode& trigger);
   void warn_unused(ScriptName::Kind kind, const Declarations& declared);

   /// Gives flags a bit and variables bytes among those of their lifetime.
   void lay_out_storage(ScriptBank& bank);
   void resolve_placeholders(ScriptBank& bank);
   ScriptBank::Record record_of(const ScriptBattle::FieldEffect& effect);
   ScriptBank::Record record_of(const ScriptBattle::StepEffect& effect);
   ScriptBank::Record record_of(const ScriptBattle::FieldAction& action);
   ScriptBank::Record record_of(const FlightPoint& point);

   /// The number of a script the battle manifest names, with an error when the scripts do not have it.
   /// @param before  what the message says before the name
   int declared_script(const std::optional<std::string>& name, const std::string& before);
   int target_number(const ScriptBattle::FieldAction& action, const std::string& where);

   /// The numbers of the flags and variables requirements read.
   std::vector<std::pair<ScriptName, int>> requirement_records();
   std::optional<ScriptBank::Record> hatch_record();
   std::optional<ScriptBank::Record> call_record();

   /// A declared variable's number, or the one that stands for none.
   int variable_or_none(const std::string& name) const;
   ///@}

   const ScriptLanguage& language_;
   Inputs inputs_;
   json::Object manifest_;
   std::vector<ScriptDiagnostic> diagnostics_;
   std::optional<ScriptBank> bank_;
   std::map<std::string, int> operation_counts_;

   Declarations flags_;
   Declarations variables_;
   Declarations constants_;
   Declarations natives_;
   Declarations scripts_;
   Declarations maps_;
   Declarations movements_;
   Declarations marts_;
   Declarations route_steps_;

   std::optional<ScriptSettings> settings_;
   ScriptBattle battle_;
   std::optional<ScriptBestiary> bestiary_;
   std::optional<ScriptPlaceholders> placeholders_;
   std::set<ScriptName> used_;

   Ids flag_ids_;
   Ids variable_ids_;
   Ids native_ids_;
   Ids script_ids_;

   std::vector<int> texts_;
   std::map<CodePage::Codes, int> text_places_;

   /// Where each name was declared, as written and in capitals: "file:line", with the name in capitals' case.
   std::map<std::string, std::string> places_;
   std::map<std::string, std::pair<std::string, std::string>> capital_names_;
};

/// Helpers the parts of the compiler share.
namespace script_nodes
{

/// The names of the variables and flags that the engine's own features bring.
///@{
inline constexpr const char* kStepMember = "step_effect_member";
inline constexpr const char* kStepOutcome = "step_effect_outcome";
inline constexpr const char* kActionMember = "field_action_member";
inline constexpr const char* kActionAnswer = "field_action_answer";
inline constexpr const char* kDarkness = "map_darkness";
inline constexpr const char* kFlightFlag = "flight_";
///@}

/// The kind of a node.
std::string kind_of(const ScriptNode& node);

/// Whether a field of a node is set.
bool is_set(const ScriptNode& node, const char* key);

/// The whole numbers in a node's list.
std::vector<int64_t> numbers(const ScriptNode& node, const char* key);

/// Names as messages list them.
std::string listed(const std::vector<std::string>& names, const std::string& none = "none");

/// The names of a list of things that have one.
template <typename Things>
std::vector<std::string> names_of(const Things& things)
{
   std::vector<std::string> names;

   for (const auto& thing : things)
   {
      names.push_back(thing.name);
   }

   return names;
}

} // namespace script_nodes

} // namespace jasper
