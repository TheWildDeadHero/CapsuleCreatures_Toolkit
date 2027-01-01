/// @file
/// See script_compiler.h. This part writes the language's own statements.
#include <algorithm>
#include <cstdint>

#include "compilers/route_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "scripts/script_compiler.h"
#include "text.h"

namespace jasper
{

using namespace script_nodes;

namespace
{

/// @name Limits of statements
///@{
constexpr int kMaxCallTable = 255;
constexpr int kMaxRandom = 65536;
constexpr int kMaxKey = 10;
constexpr int kMaxDigits = 9;
constexpr int kMaxScrollSpeed = 4;
constexpr int kMaxChannel = 31;
constexpr int kMaxTint = 16;
constexpr int kMaxShake = 8;
constexpr int kMaxSeconds = 5999;
///@}

/// The direction that scrolls back to the player.
constexpr int kBack = 4;
constexpr int kDecimal = 10;

const std::map<std::string, std::string> kSimpleAssignments = {{"=", "SetVar"}, {"+=", "AddVar"}, {"-=", "SubVar"}};
const std::map<std::string, const char*> kFaces = {{"player", "kFacePlayer"},
                                                   {"self", "kFaceSelf"},
                                                   {"opposite_player", "kFaceOppositePlayer"},
                                                   {"encounter", "kFaceEncounter"}};

bool is_between(int64_t value, int64_t lowest, int64_t highest)
{
   return value >= lowest && value <= highest;
}

} // namespace

bool ScriptCompiler::write(Body& body, const Statements& statements)
{
   bool goes_on = true;

   for (const ScriptNode* statement : statements)
   {
      if (!goes_on && kind_of(*statement) != "label")
      {
         // Once for all that follow.
         warn("unreachable statement", *statement);
      }

      goes_on = write(body, *statement);
   }

   return goes_on;
}

bool ScriptCompiler::write(Body& body, const ScriptNode& node)
{
   std::string kind = kind_of(node);

   if (std::optional<bool> goes_on = write_flow(kind, body, node))
   {
      return *goes_on;
   }

   for (const Writers* writers : {&language_writers(), &game_writers(), &field_writers()})
   {
      if (auto found = writers->find(kind); found != writers->end())
      {
         (this->*found->second)(body, node);
         return true;
      }
   }

   error("internal: unknown statement " + kind, node);
   return true;
}

// -- flow -------------------------------------------------------------------------------------------------------------

std::optional<bool> ScriptCompiler::write_flow(const std::string& kind, Body& body, const ScriptNode& node)
{
   if (kind == "label")
   {
      std::string name = node.text_or("name", "");

      if (body.code.labels().contains(name))
      {
         error(message("label ", json::repr(name), " appears twice"), node);
      }

      body.code.place(name);
      return true;
   }

   if (kind == "goto")
   {
      body.code.operation("Goto");
      body.code.target(node.text_or("label", ""), node, true);
      return false;
   }

   if (kind == "return" || kind == "end")
   {
      body.code.operation(kind == "return" ? "Return" : "End");
      return false;
   }

   if (kind == "if")
   {
      return write_if(body, node);
   }

   if (kind == "while")
   {
      std::string top = body.code.new_label();
      std::string done = body.code.new_label();
      body.code.place(top);
      jump(body, operand(node, "cond"), done, false);
      write(body, node.objects("body"));
      body.code.operation("Goto");
      body.code.target(top, node);
      body.code.place(done);
      return true;
   }

   if (kind == "switch")
   {
      write_switch(body, node);
      return true;
   }

   if (kind == "call")
   {
      // A loose call becomes a jump when the stack is full, so it never adds to the depth.
      bool is_loose = is_set(node, "loose");
      int id = script_id(node.text_or("script", ""), node, is_loose ? body.jumps : body.calls);
      body.code.operation(is_loose ? "CallLoose" : "Call");
      body.code.word(id);
      return true;
   }

   if (kind == "calltable")
   {
      write_call_table(body, node);
      return true;
   }

   if (kind == "when")
   {
      return write(body, chosen(node));
   }

   return kind == "encounter" ? std::optional(write_encounter(body, node)) : std::nullopt;
}

bool ScriptCompiler::write_if(Body& body, const ScriptNode& node)
{
   std::string other = body.code.new_label();
   std::string done = body.code.new_label();
   jump(body, operand(node, "cond"), other, false);
   bool goes_on = write(body, node.objects("then"));

   if (node.array("other") == nullptr)
   {
      body.code.place(other);
      return true;
   }

   if (goes_on)
   {
      body.code.operation("Goto");
      body.code.target(done, node);
   }

   body.code.place(other);
   bool other_goes_on = write(body, node.objects("other"));
   body.code.place(done);
   return goes_on || other_goes_on;
}

void ScriptCompiler::write_switch(Body& body, const ScriptNode& node)
{
   std::string done = body.code.new_label();
   std::vector<std::pair<const ScriptNode*, std::string>> cases;
   std::set<int64_t> seen;

   for (const ScriptNode* part : node.objects("cases"))
   {
      cases.emplace_back(part, body.code.new_label());
   }

   for (const auto& [part, label] : cases)
   {
      for (const ScriptNode* given : part->objects("values"))
      {
         std::optional<int64_t> value = value_of(*given);

         if (!value)
         {
            error("case values are constants", *given);
            continue;
         }

         if (!seen.insert(*value).second)
         {
            error(message("case ", *value, " appears twice"), *given);
         }

         ScriptNode condition = number(0, *given);
         condition.set("k", "cmp");
         condition.set("op", "==");
         condition.set("a", node.get("value"));
         condition.set("b", number(*value, *given));
         jump(body, condition, label, true);
      }
   }

   write(body, node.objects("default"));
   body.code.operation("Goto");
   body.code.target(done, node);

   for (const auto& [part, label] : cases)
   {
      body.code.place(label);

      if (write(body, part->objects("body")))
      {
         body.code.operation("Goto");
         body.code.target(done, *part);
      }
   }

   body.code.place(done);
}

void ScriptCompiler::write_call_table(Body& body, const ScriptNode& node)
{
   body.code.operation("CallTable");
   write_operand(body, operand(node, "sel"));
   std::vector<std::string> targets = node.texts("targets");

   if (targets.size() > static_cast<size_t>(kMaxCallTable))
   {
      error(message("a call table names at most ", kMaxCallTable, " scripts"), node);
   }

   body.code.byte(static_cast<int64_t>(targets.size()));

   for (const std::string& target : targets)
   {
      body.code.word(script_id(target, node, body.calls));
   }
}

const ScriptCompiler::Writers& ScriptCompiler::language_writers()
{
   static const Writers kWriters = {
      {"setflag", &ScriptCompiler::write_set_flag},
      {"setself", &ScriptCompiler::write_set_self},
      {"assign", &ScriptCompiler::write_assignment},
      {"random", &ScriptCompiler::write_random},
      {"msg", &ScriptCompiler::write_message},
      {"close_msg", &ScriptCompiler::write_close_message},
      {"msg_pos", &ScriptCompiler::write_message_position},
      {"wait_button", &ScriptCompiler::write_wait_button},
      {"yesno", &ScriptCompiler::write_yes_no},
      {"choice", &ScriptCompiler::write_choice},
      {"delay", &ScriptCompiler::write_delay},
      {"input_number", &ScriptCompiler::write_number_input},
      {"wait_key", &ScriptCompiler::write_wait_key},
      {"move", &ScriptCompiler::write_move},
      {"face", &ScriptCompiler::write_face},
      {"showobj", &ScriptCompiler::write_show_object},
      {"route", &ScriptCompiler::write_route},
      {"wait_moves", &ScriptCompiler::write_wait_moves},
      {"native", &ScriptCompiler::write_native},
      {"warp_to", &ScriptCompiler::write_warp_to},
      {"warp", &ScriptCompiler::write_warp},
      {"place", &ScriptCompiler::write_place},
      {"scroll", &ScriptCompiler::write_scroll},
      {"tint", &ScriptCompiler::write_tint},
      {"flash", &ScriptCompiler::write_tint},
      {"shake", &ScriptCompiler::write_shake},
      {"timer", &ScriptCompiler::write_timer},
      {"encounters", &ScriptCompiler::write_encounters},
   };
   return kWriters;
}

// -- variables --------------------------------------------------------------------------------------------------------

void ScriptCompiler::write_set_flag(Body& body, const ScriptNode& node)
{
   body.code.operation(is_set(node, "on") ? "SetFlag" : "ClearFlag");
   body.code.word(flag_id(node.text_or("name", ""), node));
}

void ScriptCompiler::write_set_self(Body& body, const ScriptNode& node)
{
   body.code.operation("SelfSwitch");
   body.code.byte(self_switch(node));
   body.code.byte(is_set(node, "on"));
   body.uses_self_switches = true;
}

void ScriptCompiler::write_assignment(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("name", "");
   std::string sign = node.text_or("op", "");
   const ScriptNode& given = operand(node, "value");
   int id = variable_id(name, node);
   int computed = index_of(language_.machine.words("VarOpKind"), sign);

   if (computed >= 0)
   {
      if ((sign == "/=" || sign == "%=") && value_of(given) == 0)
      {
         error(sign + " 0 divides by zero", node);
      }

      body.code.operation("VarOp");
      body.code.byte(computed);
      body.code.word(id);
   }
   else
   {
      auto operation = kSimpleAssignments.find(sign);
      body.code.operation(operation != kSimpleAssignments.end() ? operation->second : "SetVar");
      body.code.word(id);

      if (sign == "=")
      {
         check_range(name, node, value_of(given));
      }
   }

   write_operand(body, given);
}

void ScriptCompiler::write_random(Body& body, const ScriptNode& node)
{
   int id = variable_id(node.text_or("name", ""), node);
   const ScriptNode& bound = operand(node, "bound");

   if (std::optional<int64_t> most = value_of(bound))
   {
      if (is_between(*most, 1, kMaxRandom))
      {
         check_span(node, "name", 0, *most - 1, message("random(", *most, ")"));
      }
      else
      {
         error(message("random(n) takes n from 1 to ", kMaxRandom), node);
      }
   }

   body.code.operation("Random");
   body.code.word(id);
   write_operand(body, bound);
}

// -- messages ---------------------------------------------------------------------------------------------------------

void ScriptCompiler::write_message(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   int64_t flags = node.integer("flags", 0);
   bool is_box = is_set(node, "box");
   int lock = constant(kind == "sign" ? "kLockAll" : "kLockSelf");

   if (kind == "npc" || kind == "sign")
   {
      body.code.operation("Lock");
      body.code.byte(lock);
   }

   if (kind == "npc")
   {
      body.code.operation("ObjectFace");
      write_operand(body, number(constant("kObjectSelf"), node));
      body.code.byte(constant("kFacePlayer"));
   }

   body.code.operation(flags == 0 ? "Message" : "MessageEx");

   if (flags != 0)
   {
      body.code.byte(flags);
   }

   write_text(body, operand(node, "text"));

   if (kind == "yesno")
   {
      body.code.operation("YesNo");
      write_variable(body, node);
      check_span(node, "result", 0, 1, "msgbox yesno");
   }
   else if (is_box)
   {
      body.code.operation("WaitButton");
   }

   if (!kind.empty() && kind != "yesno")
   {
      body.code.operation("Release");
      body.code.byte(lock);
   }

   body.waits = body.waits || is_box || (flags & constant("kMessageNoWait")) == 0;
}

void ScriptCompiler::write_close_message(Body& body, const ScriptNode&)
{
   body.code.operation("CloseMessage");
}

void ScriptCompiler::write_message_position(Body& body, const ScriptNode& node)
{
   body.code.operation("MessagePos");
   body.code.byte(std::max(index_of(ScriptLanguage::kMessagePositions, node.text_or("pos", "")), 0));
}

void ScriptCompiler::write_wait_button(Body& body, const ScriptNode&)
{
   body.code.operation("WaitButton");
   body.waits = true;
}

void ScriptCompiler::write_yes_no(Body& body, const ScriptNode& node)
{
   body.code.operation("YesNo");
   write_variable(body, node, "name");
   check_span(node, "name", 0, 1, "yesno");
   body.waits = true;
}

void ScriptCompiler::write_choice(Body& body, const ScriptNode& node)
{
   Statements options = node.objects("options");
   int count = static_cast<int>(options.size());
   int most = constant("kMaxChoices");
   const int64_t* cancel = node.get("cancel").integer();

   if (count > most)
   {
      error(message("a choice has at most ", most, " options"), node);
   }

   if (cancel != nullptr && !is_between(*cancel, 0, count - 1))
   {
      error(message("cancel must be an option index 0-", count - 1), node);
   }

   body.code.operation("Choice");
   write_variable(body, node, "name");
   check_span(node, "name", 0, count - 1, message("a choice of ", count));
   body.code.byte(cancel != nullptr ? *cancel : constant("kNoCancel"));
   body.code.byte(count);

   for (const ScriptNode* option : options)
   {
      write_text(body, *option);
   }

   body.waits = true;
}

void ScriptCompiler::write_delay(Body& body, const ScriptNode& node)
{
   body.code.operation("Delay");
   const ScriptNode& frames = operand(node, "frames");

   if (value_of(frames).value_or(0) < 0)
   {
      error("delay frames cannot be negative", node);
   }

   write_operand(body, frames);
   body.waits = true;
}

void ScriptCompiler::write_number_input(Body& body, const ScriptNode& node)
{
   int64_t given = node.integer("digits", 0);
   int digits = static_cast<int>(std::clamp<int64_t>(given, 1, kMaxDigits));

   if (digits != given)
   {
      error(message("input_number takes 1-", kMaxDigits, " digits"), node);
   }

   int id = variable_id(node.text_or("name", ""), node);
   int64_t beyond = 1;

   for (int i = 0; i < digits; i++)
   {
      beyond *= kDecimal;
   }

   check_span(node, "name", 0, beyond - 1, message(given, " digits"));
   body.code.operation("InputNumber");
   body.code.word(id);
   body.code.byte(digits);
   body.waits = true;
}

void ScriptCompiler::write_wait_key(Body& body, const ScriptNode& node)
{
   int id = variable_id(node.text_or("name", ""), node);
   check_span(node, "name", 1, kMaxKey, "a key code");
   body.code.operation("WaitKey");
   body.code.word(id);
   body.waits = true;
}

// -- objects ----------------------------------------------------------------------------------------------------------

int ScriptCompiler::direction_index(const ScriptNode& node, const char* key) const
{
   int found = index_of(ScriptLanguage::kDirections, node.text_or(key, ""));
   return found >= 0 ? found : constant("kKeepFacing");
}

void ScriptCompiler::write_move(Body& body, const ScriptNode& node)
{
   const ScriptNode& object = operand(node, "obj");
   const ScriptNode& steps = operand(node, "steps");
   bool is_checked = is_set(node, "checked");
   check_object(object, node);
   body.code.operation(is_checked ? "ObjectMoveChecked" : "ObjectMove");
   write_operand(body, object);
   body.code.byte(direction_index(node, "dir"));

   if (!is_between(value_of(steps).value_or(0), 0, kMaxWord))
   {
      error(message("move takes 0-", kMaxWord, " steps"), node);
   }

   write_operand(body, steps);

   if (is_checked)
   {
      write_variable(body, node);
   }

   body.waits = true;
}

void ScriptCompiler::write_face(Body& body, const ScriptNode& node)
{
   const ScriptNode& object = operand(node, "obj");
   std::string direction = node.text_or("dir", "");
   check_object(object, node);

   if (object.get("obj").is(direction))
   {
      error(direction + " cannot face itself", node);
   }

   body.code.operation("ObjectFace");
   write_operand(body, object);
   auto face = kFaces.find(direction);
   body.code.byte(face != kFaces.end() ? constant(face->second) : direction_index(node, "dir"));
}

void ScriptCompiler::write_show_object(Body& body, const ScriptNode& node)
{
   const ScriptNode& object = operand(node, "obj");
   check_object(object, node);

   if (object.get("obj").is("player"))
   {
      error("the player cannot be hidden or shown (only map objects)", node);
   }

   body.code.operation(is_set(node, "on") ? "ObjectShow" : "ObjectHide");
   write_operand(body, object);
}

void ScriptCompiler::write_route(Body& body, const ScriptNode& node)
{
   const ScriptNode& object = operand(node, "obj");
   bool repeats = is_set(node, "repeat");
   check_object(object, node);

   if (repeats && object.get("obj").is("player"))
   {
      error("the player cannot take a repeating route", node);
   }

   const ScriptNode* source = &node;

   if (const std::string* name = node.text("movement"))
   {
      if (const ScriptNode* movement = movements_.find(*name))
      {
         source = movement;
      }
      else
      {
         error("unknown movement " + json::repr(*name), node);
      }
   }

   route_compiler::Lookup lookup = {
      [&](const std::string& name) { return flag_id(name, node); },
      [&](const std::string& reference) { return key(reference, "route sprite", node); },
      [&](const std::string& name)
      {
         int found = index_of(route_steps_.names(), name);

         if (found < 0)
         {
            throw route_compiler::RouteError(message("unknown game route step ", json::repr(name),
                                                     " (declare it with 'step ", name, ";')"));
         }

         return found;
      }};

   std::vector<std::vector<std::string>> steps;

   if (const json::Array* listed = source->array("steps"))
   {
      for (const json::Value& step : *listed)
      {
         steps.push_back(step.array() != nullptr ? step.array()->texts() : std::vector<std::string>());
      }
   }

   std::vector<uint8_t> bytes = {0, 0};

   try
   {
      bytes = route_compiler::compile(steps, repeats, is_set(node, "skip"), lookup);
   }
   catch (const ManifestError& problem)
   {
      error(message("route: ", problem.what()), *source);
   }

   bool goes_on = is_set(node, "nowait");
   body.code.operation("Route");
   write_operand(body, object);
   body.code.byte(goes_on ? constant("kRouteNoWait") : 0);
   body.code.word(static_cast<int64_t>(bytes.size()));
   body.code.raw(bytes);
   body.waits = body.waits || !goes_on;
}

void ScriptCompiler::write_wait_moves(Body& body, const ScriptNode& node)
{
   if (const ScriptNode* object = node.child("obj"))
   {
      check_object(*object, node, true);
      body.code.operation("WaitObject");
      write_operand(body, *object);
   }
   else
   {
      body.code.operation("WaitMoves");
   }

   body.waits = true;
}

void ScriptCompiler::write_native(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("name", "");
   Statements values = node.objects("args");
   int id = 0;

   if (const ScriptNode* native = natives_.find(name))
   {
      id = native_ids_.at(name);
      used_.insert({ScriptName::Kind::Native, name});
      size_t count = native->texts("params").size();

      if (values.size() != count)
      {
         error(message(name, " takes ", count, " argument(s), not ", values.size()), node);
      }

      if (node.text("result") != nullptr && !is_set(*native, "returns"))
      {
         error(name + " returns no value", node);
      }

      body.waits = body.waits || is_set(*native, "waits");
   }
   else
   {
      error(message("unknown native ", json::repr(name), " (declare it with 'native ", name, "(...);')"), node);
   }

   body.code.operation("Native");
   body.code.word(id);
   body.code.byte(static_cast<int64_t>(values.size()));
   write_operand_list(body, node, "args");
   write_variable(body, node);
}

// -- places -----------------------------------------------------------------------------------------------------------

void ScriptCompiler::write_warp_to(Body& body, const ScriptNode& node)
{
   body.code.operation("WarpTo");
   body.code.byte(index(node, "kind", "WarpSlot"));
   write_transition(body, node);
   body.waits = true;
}

void ScriptCompiler::write_warp(Body& body, const ScriptNode& node)
{
   bool goes_on = is_set(node, "nowait");
   body.code.operation("Warp");
   write_map(body, node);
   body.code.byte(direction_index(node) | (goes_on ? constant("kWarpNoWait") : 0));
   write_transition(body, node);
   body.waits = body.waits || !goes_on;
}

void ScriptCompiler::write_place(Body& body, const ScriptNode& node)
{
   const ScriptNode& object = operand(node, "obj");
   check_object(object, node);

   if (object.get("obj").is("camera"))
   {
      error("place takes a map object or the player", node);
   }

   body.code.operation("Place");
   write_operands(body, node, {"obj", "x", "y"});
   body.code.byte(direction_index(node));
}

void ScriptCompiler::write_scroll(Body& body, const ScriptNode& node)
{
   int64_t speed = node.integer("speed", 0);
   int64_t allowed = std::clamp<int64_t>(speed, 1, kMaxScrollSpeed);

   if (speed != allowed)
   {
      error(message("scroll speed is 1-", kMaxScrollSpeed), node);
   }

   body.code.operation("Scroll");
   body.code.byte(node.get("dir").is("back") ? kBack : direction_index(node, "dir"));
   write_operands(body, node, {"cells"});
   body.code.byte(allowed);
   body.waits = true;
}

void ScriptCompiler::write_map(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("map", "");

   if (inputs_.world && !contains(inputs_.world->maps, name))
   {
      error(message(kind_of(node), ": ", json::repr(name), " is not a map of the world"), node);
   }

   body.code.long_word(key("map:" + name, "map", node));
   write_operands(body, node, {"x", "y"});
}

void ScriptCompiler::write_transition(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("transition", ScriptLanguage::kDefaultTransition);
   bool is_default = name == ScriptLanguage::kDefaultTransition;
   body.code.byte(is_default ? constant("kTransitionDefault") : std::max(index_of(language_.transitions, name), 0));
}

// -- effects ----------------------------------------------------------------------------------------------------------

void ScriptCompiler::write_tint(Body& body, const ScriptNode& node)
{
   std::string kind = kind_of(node);
   bool is_tint = kind == "tint";
   int fewest = is_tint ? 0 : 1;
   std::vector<int64_t> color = numbers(node, "rgb");
   int64_t strength = node.integer("strength", 0);
   int64_t frames = node.integer("frames", 0);

   if (std::any_of(color.begin(), color.end(), [](int64_t channel) { return !is_between(channel, 0, kMaxChannel); }))
   {
      error(message(kind, " colors are 0-", kMaxChannel, " (red, green, blue)"), node);
   }

   if (!is_between(strength, 0, kMaxTint))
   {
      error(message("tint strength is 0-", kMaxTint), node);
   }

   if (!is_between(frames, fewest, kMaxWord))
   {
      error(message(kind, " frames are ", fewest, "-", kMaxWord), node);
   }

   body.code.operation(is_tint ? "Tint" : "Flash");

   for (int64_t channel : color)
   {
      body.code.byte(channel & kMaxChannel);
   }

   if (is_tint)
   {
      body.code.byte(std::clamp<int64_t>(strength, 0, kMaxTint));
   }

   body.code.word(frames);
}

void ScriptCompiler::write_shake(Body& body, const ScriptNode& node)
{
   int64_t power = node.integer("power", 0);
   int64_t frames = node.integer("frames", 0);

   if (!is_between(power, 1, kMaxShake) || !is_between(frames, 1, kMaxWord))
   {
      error(message("shake takes a power of 1-", kMaxShake, " pixels and 1-", kMaxWord, " frames"), node);
   }

   body.code.operation("Shake");
   body.code.byte(power);
   body.code.word(frames);
}

void ScriptCompiler::write_timer(Body& body, const ScriptNode& node)
{
   const ScriptNode* seconds = node.child("seconds");

   if (seconds == nullptr)
   {
      body.code.operation("TimerStop");
      return;
   }

   if (!is_between(value_of(*seconds).value_or(1), 1, kMaxSeconds))
   {
      error(message("timer start takes 1-", kMaxSeconds, " seconds"), node);
   }

   body.code.operation("TimerStart");
   write_operand(body, *seconds);
}

void ScriptCompiler::write_encounters(Body& body, const ScriptNode& node)
{
   body.code.operation("Encounters");

   if (const ScriptNode* method = node.child("method"))
   {
      body.code.byte(constant("kEncountersRoll"));
      write_operand(body, *method);
      write_variable(body, node);
   }
   else
   {
      body.code.byte(is_set(node, "on"));
   }
}

} // namespace jasper
