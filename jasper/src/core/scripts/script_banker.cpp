/// @file
/// See script_compiler.h. This part makes the bank: all scripts' code, the maps' triggers, the layout of flags and
/// variables, and the engine's records.
#include <algorithm>
#include <cstdint>

#include "json/json_text.h"
#include "scripts/script_call_graph.h"
#include "scripts/script_compiler.h"
#include "sequences/sequence_format.h"
#include "text.h"

namespace jasper
{

using namespace script_nodes;

namespace
{

constexpr size_t kMaxEntries = 0xFFFF;
constexpr int kMaxBytes = 0xFFFF;
constexpr int kMaxMapEntries = 255;
constexpr size_t kCodeAlignment = 2;
constexpr int kFlagsPerByte = 8;

/// The bytes that hold a name slot's length.
constexpr int kNameLengthBytes = 1;

/// Triggers whose script must run to its end at once.
const std::set<std::string> kImmediateTriggers = {"on_transition", "on_load", "on_resume",
                                                  "on_warp_into",  "on_dive", "on_return"};

/// Flags and variables of this lifetime are in no save.
constexpr const char* kSession = "session";

/// A field action's bit when it asks first.
constexpr int kAsks = 1;

int size_of(const auto& things)
{
   return static_cast<int>(things.size());
}

} // namespace

void ScriptCompiler::build_bank()
{
   ScriptBank bank;
   resolve_placeholders(bank);
   Program program = compile_scripts();
   check_depths(program);
   inherit(program);
   std::vector<Part> conditions = compile_triggers(program, bank);

   if (settings_->warns_unused)
   {
      warn_unused(ScriptName::Kind::Flag, flags_);
      warn_unused(ScriptName::Kind::Variable, variables_);
   }

   lay_out_storage(bank);
   std::vector<Part> parts;

   for (const auto& [name, node] : scripts_)
   {
      parts.push_back({name, program.code[name], program.waiting.contains(name)});
   }

   parts.insert(parts.end(), conditions.begin(), conditions.end());
   lay_out_code(parts, bank);
   bank.script_count = size_of(scripts_);
   bank.natives = natives_.names();
   bank.self_switch_users = program.using_self_switches;

   // Their texts go into the bank in this order.
   for (const ScriptBattle::FieldEffect& effect : battle_.field_effects)
   {
      bank.field_effects.push_back(record_of(effect));
   }

   for (const ScriptBattle::FieldAction& action : battle_.field_actions)
   {
      bank.field_actions.push_back(record_of(action));
   }

   bank.requirements = requirement_records();

   for (const FlightPoint& point : inputs_.world ? inputs_.world->flight_points : std::vector<FlightPoint>())
   {
      bank.flight_points.push_back(record_of(point));
   }

   for (const ScriptBattle::StepEffect& effect : battle_.step_effects)
   {
      bank.step_effects.push_back(record_of(effect));
   }

   bank.hatch = hatch_record();
   bank.calls = call_record();
   bank.texts = texts_;
   bank_ = std::move(bank);
}

// -- code -------------------------------------------------------------------------------------------------------------

ScriptCompiler::Body ScriptCompiler::new_body()
{
   return {ScriptCode(language_.machine, [this](const std::string& name) { operation_counts_[name]++; })};
}

ScriptCompiler::Program ScriptCompiler::compile_scripts()
{
   Program program;

   for (const auto& [name, node] : scripts_)
   {
      Body body = new_body();

      // Falling off its end ends a script.
      if (write(body, node.objects("body")))
      {
         body.code.operation("End");
      }

      set_targets(body, node);

      if (size_of(body.code.bytes()) > kMaxBytes)
      {
         error(message("script ", name, " is ", body.code.bytes().size(), " bytes; the limit is 65,535"), node);
      }

      program.code[name] = body.code.bytes();
      program.calls[name] = body.calls;
      program.jumps[name] = body.jumps;

      if (body.waits)
      {
         program.waiting.insert(name);
      }

      if (body.uses_self_switches)
      {
         program.using_self_switches.insert(name);
      }
   }

   return program;
}

void ScriptCompiler::set_targets(Body& body, const ScriptNode& node)
{
   for (const ScriptCode::Jump& jump : body.code.jumps())
   {
      auto place = body.code.labels().find(jump.label);
      auto script = script_ids_.find(jump.label);

      if (place != body.code.labels().end())
      {
         body.code.set_target(jump, static_cast<int64_t>(place->second));
      }
      else if (jump.is_goto && script != script_ids_.end())
      {
         // A goto to another script: nothing comes back from there.
         operation_counts_["Goto"]--;
         body.code.replace_operation(jump.at - 1, "Jump");
         body.code.set_target(jump, script->second);
         used_.insert({ScriptName::Kind::Script, jump.label});
         body.jumps.insert(jump.label);
      }
      else
      {
         error("unknown label " + json::repr(jump.label), jump.node ? *jump.node : node);
      }
   }
}

void ScriptCompiler::check_depths(const Program& program)
{
   ScriptCallGraph::Result result = ScriptCallGraph(scripts_.names(), program.calls, program.jumps).check();

   for (const std::vector<std::string>& cycle : result.cycles)
   {
      error(message("recursion: ", join(cycle, " -> "), " (scripts may not call themselves, directly or indirectly; "
                    "a goto to a script adds no depth)"), scripts_.at(cycle.front()));
   }

   for (const auto& [name, node] : scripts_)
   {
      if (int depth = result.depths[name]; depth > settings_->stack_depth)
      {
         error(message("script ", name, " calls ", depth, " deep; the VM stack holds ", settings_->stack_depth,
                       " (stack_depth)"), node);
      }
   }
}

void ScriptCompiler::inherit(Program& program)
{
   // Who calls or jumps to each script.
   std::map<std::string, std::vector<std::string>> users;

   for (const auto* reached : {&program.calls, &program.jumps})
   {
      for (const auto& [name, targets] : *reached)
      {
         for (const std::string& target : targets)
         {
            users[target].push_back(name);
         }
      }
   }

   for (std::set<std::string>* marked : {&program.waiting, &program.using_self_switches})
   {
      std::vector<std::string> open(marked->begin(), marked->end());

      while (!open.empty())
      {
         std::string name = open.back();
         open.pop_back();

         for (const std::string& user : users[name])
         {
            if (marked->insert(user).second)
            {
               open.push_back(user);
            }
         }
      }
   }
}

void ScriptCompiler::lay_out_code(const std::vector<Part>& parts, ScriptBank& bank)
{
   // By the bytes as a text, which compares faster than a vector.
   std::map<std::string, int> places;

   for (const Part& part : parts)
   {
      std::string bytes(part.code.begin(), part.code.end());
      auto place = places.find(bytes);

      if (place == places.end())
      {
         bank.code.resize((bank.code.size() + kCodeAlignment - 1) / kCodeAlignment * kCodeAlignment);
         place = places.emplace(bytes, size_of(bank.code)).first;
         bank.code.insert(bank.code.end(), part.code.begin(), part.code.end());
      }

      bank.scripts.push_back({part.name, place->second, size_of(part.code), part.waits});
   }

   if (bank.scripts.size() > kMaxEntries)
   {
      error("too many scripts (65,535 at most)");
   }
}

// -- triggers ---------------------------------------------------------------------------------------------------------

std::vector<ScriptCompiler::Part> ScriptCompiler::compile_triggers(const Program& program, ScriptBank& bank)
{
   std::vector<Part> conditions;

   for (const auto& [map, node] : maps_)
   {
      int first = size_of(bank.triggers);
      std::map<std::string, int> counts;

      for (const ScriptNode* trigger : node.objects("entries"))
      {
         add_trigger(*trigger, map, program, bank, conditions, counts);
      }

      int most = constant("kMaxTriggers");
      int count = size_of(bank.triggers) - first;

      if (counts["on_frame"] > most)
      {
         error(message("map ", map, " has ", counts["on_frame"], " on_frame triggers; at most ", most), node);
      }

      if (count > kMaxMapEntries)
      {
         error(message("map ", map, " has ", count, " entries; at most ", kMaxMapEntries), node);
      }

      bank.maps.push_back({map, key("map:" + map, "map", node), first, count});
   }

   if (std::max(bank.triggers.size(), bank.dependencies.size()) > kMaxEntries)
   {
      error("too many map triggers or trigger dependencies in the bank (65,535 at most)");
   }

   // The engine looks maps up by their keys.
   std::stable_sort(bank.maps.begin(), bank.maps.end(),
                    [](const ScriptBank::Map& a, const ScriptBank::Map& b) { return a.key < b.key; });
   return conditions;
}

void ScriptCompiler::add_trigger(const ScriptNode& trigger, const std::string& map, const Program& program,
                                 ScriptBank& bank, std::vector<Part>& conditions, std::map<std::string, int>& counts)
{
   std::string target = trigger.text_or("script", "");
   std::string kind = trigger.text_or("kind", "");
   auto script = script_ids_.find(target);

   if (script == script_ids_.end())
   {
      error("unknown script " + json::repr(target), trigger);
      return;
   }

   used_.insert({ScriptName::Kind::Script, target});

   if (kImmediateTriggers.contains(kind) && program.waiting.contains(target))
   {
      error(message(kind, " script ", target, " waits (messages, menus, delays or waiting natives); it must run to its "
                    "end at once"), trigger);
   }

   int first = size_of(bank.dependencies);
   int condition = ScriptBank::kNoScript;

   if (ScriptLanguage::kConditionTriggers.contains(kind))
   {
      const ScriptNode& decision = operand(trigger, "cond");
      condition = size_of(scripts_) + size_of(conditions);
      conditions.push_back({message(map, ".", kind, ".", ++counts[kind]), compile_condition(decision), false});
      std::vector<int> read = trigger_dependencies(decision, trigger);
      bank.dependencies.insert(bank.dependencies.end(), read.begin(), read.end());
   }

   bank.triggers.push_back({script->second, condition, first, size_of(bank.dependencies) - first,
                            std::max(index_of(language_.triggers, kind), 0)});
}

std::vector<uint8_t> ScriptCompiler::compile_condition(const ScriptNode& condition)
{
   Body body = new_body();
   std::string otherwise = body.code.new_label();
   jump(body, condition, otherwise, false);
   body.code.operation("TriggerTrue");
   body.code.place(otherwise);
   body.code.operation("End");

   for (const ScriptCode::Jump& jump : body.code.jumps())
   {
      body.code.set_target(jump, static_cast<int64_t>(body.code.labels().at(jump.label)));
   }

   return body.code.bytes();
}

std::vector<int> ScriptCompiler::trigger_dependencies(const ScriptNode& condition, const ScriptNode& trigger)
{
   bool is_on_frame = trigger.get("kind").is("on_frame");
   std::set<std::string> dynamic = dynamic_parts(condition);
   std::vector<int> read;

   // Flags come first, each kind by name.
   for (const ScriptName& name : dependencies(condition))
   {
      bool is_flag = name.kind == ScriptName::Kind::Flag;
      const Ids& ids = is_flag ? flag_ids_ : variable_ids_;

      if (auto id = ids.find(name.name); id != ids.end())
      {
         read.push_back(is_flag ? id->second : kVariableMark | id->second);
      }
   }

   int most = constant("kMaxTriggerDeps");

   if (!dynamic.empty() && is_on_frame)
   {
      error(message("on_frame conditions are re-checked only when flags and variables change, so they cannot read ",
                    join({dynamic.begin(), dynamic.end()}, ", "), "; use a parallel object instead"), trigger);
   }

   if (size_of(read) > most)
   {
      error(message("a trigger condition reads at most ", most, " flags and variables"), trigger);
   }

   if (read.empty() && is_on_frame)
   {
      warn("this condition reads no flag or variable: it is decided once, on entry", trigger);
   }

   return read;
}

// -- flags and variables ----------------------------------------------------------------------------------------------

void ScriptCompiler::warn_unused(ScriptName::Kind kind, const Declarations& declared)
{
   for (const auto& [name, node] : declared)
   {
      if (!used_.contains({kind, name}))
      {
         warn(message(ScriptName::word_of(kind), " ", name, " is never used"), node);
      }
   }
}

void ScriptCompiler::lay_out_storage(ScriptBank& bank)
{
   std::map<std::string, int> places;

   for (const std::string& lifetime : language_.lifetimes)
   {
      std::vector<std::string> kept = flags_lasting(lifetime);
      int flag_bytes = (size_of(kept) + kFlagsPerByte - 1) / kFlagsPerByte;
      bank.first_flags.push_back(size_of(bank.flags));
      bank.flags.insert(bank.flags.end(), kept.begin(), kept.end());

      std::vector<std::pair<std::string, int>> sized;

      for (const auto& [name, node] : variables_)
      {
         if (node.get("lifetime").is(lifetime))
         {
            sized.emplace_back(name, static_cast<int>(node.integer("width", 1)));
         }
      }

      // The widest first, so nothing is lost to their alignment.
      std::stable_sort(sized.begin(), sized.end(), [](const auto& a, const auto& b) { return a.second > b.second; });
      int end = 0;

      for (const auto& [name, bytes] : sized)
      {
         places[name] = end;
         end += bytes;
      }

      bank.flag_bytes.push_back(flag_bytes);
      bank.variable_bytes.push_back(end);

      if (std::max(end, flag_bytes) > kMaxBytes)
      {
         error(message("the ", lifetime, " bank is larger than 64 KB"));
      }
   }

   bank.first_flags.push_back(size_of(bank.flags));

   for (const auto& [name, node] : variables_)
   {
      bank.variables.push_back({name, node.integer("lo", 0), node.integer("hi", 0), places[name],
                                std::max(index_of(language_.lifetimes, node.text_or("lifetime", "")), 0),
                                static_cast<int>(node.integer("width", 1))});
   }
}

int ScriptCompiler::save_bytes() const
{
   int kept = index_of(language_.lifetimes, kSession);

   if (!bank_ || kept < 0)
   {
      return 0;
   }

   int bytes = bank_->name_bytes;

   for (size_t i = 0; i < static_cast<size_t>(kept); i++)
   {
      bytes += bank_->flag_bytes[i] + bank_->variable_bytes[i];
   }

   return bytes;
}

// -- placeholders -----------------------------------------------------------------------------------------------------

void ScriptCompiler::resolve_placeholders(ScriptBank& bank)
{
   using Kind = ScriptPlaceholders::Kind;

   for (const ScriptPlaceholders::Binding& binding : placeholders_->bindings())
   {
      ScriptBank::Placeholder made = {binding.name, static_cast<int>(binding.kind), 0, 0, 0};
      std::string value = binding.value.text() != nullptr ? *binding.value.text() : "";

      switch (binding.kind)
      {
      case Kind::Name:
         made.slot = static_cast<int>(*binding.value.integer());
         made.text = bank.name_bytes;
         bank.name_bytes += kNameLengthBytes + made.slot;
         break;

      case Kind::Variable:
         if (auto found = variable_ids_.find(value); found != variable_ids_.end())
         {
            made.id = found->second;
            used_.insert({ScriptName::Kind::Variable, value});
         }
         else
         {
            error(message("placeholder {", binding.name, "}: unknown variable ", json::repr(value)));
         }

         break;

      case Kind::Term:
         made.text = place_of(placeholders_->term_codes(binding));
         break;

      case Kind::Record:
      {
         const ScriptBattle::Role* role = battle_.role(value);
         made.slot = static_cast<int>(binding.fields.integer("slot", 0));
         made.id = role != nullptr ? role->id : 0;
         made.text = role != nullptr ? ScriptPlaceholders::text_codes(*role) : 0;
         break;
      }
      }

      bank.placeholders.push_back(made);
   }

   if (bank.name_bytes > kMaxBytes)
   {
      error("the name slots take more than 64 KB");
   }
}

// -- the engine's records ---------------------------------------------------------------------------------------------

int ScriptCompiler::variable_or_none(const std::string& name) const
{
   auto found = variable_ids_.find(name);
   return found != variable_ids_.end() ? found->second : constant("kNoVar");
}

ScriptBank::Record ScriptCompiler::record_of(const ScriptBattle::FieldEffect& effect)
{
   int label = label_place(effect.label, message(manifest_name("battle"), ": field_effects: ", effect.name));
   auto script = script_ids_.find(effect.end_script());
   return {label,
           variable_ids_[effect.variable()],
           script != script_ids_.end() ? script->second : ScriptBank::kNoScript,
           effect.unit,
           effect.stacking,
           effect.flags};
}

ScriptBank::Record ScriptCompiler::record_of(const ScriptBattle::StepEffect& effect)
{
   std::string where = message(manifest_name("battle"), ": step_effects: ", effect.name);
   int label = label_place(effect.label, where);
   int script = declared_script(effect.script, where + ": its script ");
   ScriptBank::Record record = {label, variable_ids_[effect.variable()], effect.every, script, effect.damage};
   record.insert(record.end(), effect.messages.begin(), effect.messages.end());
   return record;
}

int ScriptCompiler::declared_script(const std::optional<std::string>& name, const std::string& before)
{
   if (!name)
   {
      return ScriptBank::kNoScript;
   }

   auto found = script_ids_.find(*name);

   if (found == script_ids_.end())
   {
      error(message(before, json::repr(*name), " is not declared"));
      return ScriptBank::kNoScript;
   }

   return found->second;
}

ScriptBank::Record ScriptCompiler::record_of(const ScriptBattle::FieldAction& action)
{
   std::string where = message(field_action_file(), ": ", action.name);
   int label = label_place(action.label, where);
   int target = target_number(action, where);
   int script = declared_script(action.script, where + ": its script ");

   if (action.question)
   {
      auto asking = script_ids_.find(action.asking_script());
      script = asking != script_ids_.end() ? asking->second : ScriptBank::kNoScript;
   }

   return {label, script, static_cast<int>(action.target), target, action.question ? kAsks : 0};
}

int ScriptCompiler::target_number(const ScriptBattle::FieldAction& action, const std::string& where)
{
   using Target = ScriptBattle::FieldAction::Target;

   if (action.target == Target::None)
   {
      return 0;
   }

   size_t kind = static_cast<size_t>(action.target);
   std::string list = ScriptBattle::FieldAction::kLists[kind];
   std::string target = message(where, ": its target ", ScriptBattle::FieldAction::kTargets[kind], " ",
                                json::repr(action.target_name));

   if (!inputs_.world)
   {
      error(target + " needs the manifest's world");
      return 0;
   }

   const std::vector<std::string>& names = inputs_.world->lists.at(list);
   int found = index_of(names, action.target_name);

   if (found < 0)
   {
      error(message(target, " is not one of the world's ", list, " (", listed(names), ")"));
      return 0;
   }

   // Object kinds count from 1; 0 is an object without one.
   return found + (action.target == Target::Object ? 1 : 0);
}

std::vector<std::pair<ScriptName, int>> ScriptCompiler::requirement_records()
{
   std::vector<std::string> expressions;

   for (const ScriptBattle::FieldAction& action : battle_.field_actions)
   {
      expressions.push_back(action.requirement);
   }

   std::vector<ScriptName> of_actions = ScriptBattle::references(expressions);
   std::vector<std::pair<ScriptName, int>> records;

   for (const ScriptName& name : requirements())
   {
      const Ids& ids = name.kind == ScriptName::Kind::Flag ? flag_ids_ : variable_ids_;
      auto id = ids.find(name.name);

      if (id == ids.end())
      {
         bool is_action = std::find(of_actions.begin(), of_actions.end(), name) != of_actions.end();
         error(message(is_action ? field_action_file() : manifest_name("battle") + ": combine_methods",
                       ": a requirement reads ", ScriptName::word_of(name.kind), ".", name.name,
                       ", which the scripts do not declare"));
      }

      records.emplace_back(name, id != ids.end() ? id->second : 0);
   }

   return records;
}

ScriptBank::Record ScriptCompiler::record_of(const FlightPoint& point)
{
   int label = label_place(point.label, message(field_action_file(), ": flight point ", point.name));
   uint32_t map = sequence_values::asset("map:" + point.map, "flight point");
   return {label, map, point.cell.x, point.cell.y, flag_ids_[kFlightFlag + point.name], point.facing};
}

std::optional<ScriptBank::Record> ScriptCompiler::hatch_record()
{
   if (!battle_.eggs.has_eggs)
   {
      return std::nullopt;
   }

   int script = declared_script(battle_.eggs.hatch_script, "eggs: the hatch script ");
   return ScriptBank::Record{script, variable_or_none(ScriptBattle::Eggs::kMember)};
}

std::optional<ScriptBank::Record> ScriptCompiler::call_record()
{
   if (battle_.calls.lists.empty())
   {
      return std::nullopt;
   }

   ScriptBank::Record record;

   for (const char* event : ScriptBattle::Calls::kEvents)
   {
      auto script = battle_.calls.scripts.find(event);
      record.push_back(declared_script(script != battle_.calls.scripts.end() ? std::optional(script->second)
                                                                              : std::nullopt,
                                       message("calls: the ", event, " script ")));
   }

   record.push_back(variable_or_none(ScriptBattle::Calls::kMethod));
   record.push_back(variable_or_none(ScriptBattle::Calls::kContact));
   return record;
}

} // namespace jasper
