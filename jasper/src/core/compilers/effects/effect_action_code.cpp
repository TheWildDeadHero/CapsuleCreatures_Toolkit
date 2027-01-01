/// @file
/// See effect_compiler.h. Here: actions.
#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_limits.h"
#include "compilers/manifests.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

/// Pushed for `switch ... random`: the engine chooses.
constexpr int kHostPicks = -1;

/// @name Flags
///@{
constexpr int kRestoreFull = 2;
constexpr int kStageQuiet = 0x80;
constexpr int kStageSilent = 0x40;
///@}

/// @name How many values an instruction takes, whatever the action gives
///@{
constexpr int kInheritOperands = 2;
constexpr int kEncounterOperands = 3;
///@}

constexpr Bounds kRateRange = {-kMaxId8, kMaxId8};
constexpr Bounds kFieldEffectRange = {1, kMaxWord};

int flag_bit(const std::string& action, const std::string& flag)
{
   constexpr int kQuietBit = 2;
   constexpr int kNoFaintCheckBit = 4;

   if (action == "stage")
   {
      return flag == "quiet" ? kStageQuiet : kStageSilent;
   }

   if (action == "inflict" || action == "cure")
   {
      return 1;
   }

   return flag == "quiet" ? kQuietBit : flag == "no_faint_check" ? kNoFaintCheckBit : 1;
}

int flags_of(const json::Object& node, const ActionSpec& spec)
{
   int flags = 0;

   for (const ActionPart& part : spec.parts)
   {
      for (const std::string& flag : part.kind == ActionPart::Kind::Flags ? part.choices : std::vector<std::string>())
      {
         flags |= is_truthy(node, flag) ? flag_bit(spec.name, flag) : 0;
      }
   }

   return flags;
}

/// What an encounter action's operand takes.
Bounds encounter_range(const std::string& field)
{
   constexpr Bounds kLevelChange = {-kMaxId8, kMaxId8};
   constexpr Bounds kDivisor = {1, kMaxId8};
   constexpr Bounds kWord = {0, kMaxWord};
   constexpr Bounds kByte = {0, kMaxId8};

   return field == "lo" || field == "hi" ? kLevelChange : field == "d" ? kDivisor : field == "value" ? kWord : kByte;
}

/// A list's name for one of its entries.
std::string singular(const std::string& list)
{
   if (list == "statuses")
   {
      return "status";
   }

   std::string word = list.substr(0, list.size() - 1);
   std::ranges::replace(word, '_', ' ');
   return word;
}

std::vector<std::string> value_fields(const ActionSpec& spec)
{
   auto is_value = [](const ActionPart& part) { return part.kind == ActionPart::Kind::Expression; };
   return mapped(kept(spec.parts, is_value), &ActionPart::field);
}

/// A node that is not a plain number, or the one it stands in: what a message points at.
const json::Object* place_of(const json::Value& given, const json::Object& node)
{
   return given.object() != nullptr ? given.object() : &node;
}

} // namespace

bool Compiler::action(const json::Object& node, const ActionSpec& spec)
{
   const std::string& name = spec.name;

   if (!check_place(node, name))
   {
      return false;
   }

   if (contains(encounter_kinds(), name))
   {
      encounter_action(node, spec);
   }
   else if (contains(inherit_kinds(), name))
   {
      inherit_action(node, spec);
   }
   else if (name == "damage")
   {
      damage(node);
   }
   else if (name == "modify")
   {
      modify(node);
   }
   else if (name == "immune" || name == "block")
   {
      verdict(node, name);
      return true;
   }
   else if (name == "switch")
   {
      switch_creature(node);
   }
   else
   {
      if (name == "set_target" && !(context_.owner_kind == hooks::kMove && context_.hook == "target"))
      {
         error("target-context", &node);
      }

      plain_action(node, spec);
   }

   return false;
}

bool Compiler::check_place(const json::Object& node, const std::string& name)
{
   if (context_.is_in_point && name != "modify")
   {
      error("pure", &node, {{"what", name}});
      return false;
   }

   if (context_.is_pure() && name != "modify" && name != "block")
   {
      error("pure-hook", &node, {{"hook", context_.hook}, {"what", name}});
      return false;
   }

   bool is_used = context_.owner_kind == "item" && context_.hook == "use_battle";

   if (name == "absorb" && context_.hook != "before_damage")
   {
      error("absorb-context", &node);
   }
   else if (name == "recruit" && !is_used)
   {
      error("recruit-context", &node);
   }
   else if (name == "keep_item" && !is_used)
   {
      error("keep-context", &node);
   }

   return true;
}

void Compiler::damage(const json::Object& node)
{
   bool is_hit = context_.hook == "hit" || context_.hook == "land";

   if (context_.owner_kind != hooks::kMove || !is_hit || context_.is_in_sub)
   {
      error("damage-context", &node);
   }

   code().emit("Damage");
   code().emit("Drop");

   if (repeats_ > 0)
   {
      code().emit("Yield");
      program_->flags |= Program::kYields;
   }
}

void Compiler::modify(const json::Object& node)
{
   if (!context_.is_in_point && !context_.is_in_sub && (context_.spec == nullptr || !context_.spec->value))
   {
      error("no-value", &node, {{"hook", context_.hook}});
   }

   int mode = manifests::place_in(modify_modes(), value_of(node, "mode"));

   if (mode < 0)
   {
      error("unknown-id", &node, {{"what", "modify mode"}, {"name", node.get("mode")}});
      return;
   }

   const json::Value& given = value_of(node, "value");

   if (mode == 0)
   {
      factor(given);
   }
   else
   {
      value(given);
   }

   code().emit("Modify", {mode});
}

void Compiler::verdict(const json::Object& node, const std::string& name)
{
   bool is_known = context_.spec != nullptr && contains(context_.spec->results, name);

   if (!context_.is_in_point && !context_.is_in_sub && !is_known)
   {
      error("no-result", &node, {{"what", name}, {"hook", context_.hook}});
   }

   if (name == "block")
   {
      const std::string* text = node.text("text");
      code().emit("Block", {text != nullptr ? text_id(*text, node) : kNoText});
      return;
   }

   if (const json::Value* heal = node.find("heal"))
   {
      factor(*heal);
   }
   else
   {
      code().push(0);
   }

   code().emit("Immune");
}

int Compiler::text_id(const std::string& name, const json::Object& node)
{
   std::optional<int> own = catalog_.own_text(context_.owner_kind, context_.owner_name, name);
   return own ? *own : lookup("texts", name, node, "text", kMaxId16);
}

void Compiler::switch_creature(const json::Object& node)
{
   int who = subject(text_of(node, "who"), node);
   const json::Value& mode = node.get("mode");
   int number = manifests::place_in(switch_modes(), mode);

   if (number < 0)
   {
      error("unknown-id", &node, {{"what", "switch mode"}, {"name", mode}});
      return;
   }

   if (mode.is("random"))
   {
      code().push(kHostPicks);
   }
   else
   {
      must_yield(node, message("switch ... ", *mode.text(), " (it asks)"));
      code().emit("Ask", {0, who});
      program_->flags |= Program::kAsks | Program::kYields;
   }

   code().emit("Switch", {who, number});
}

void Compiler::plain_action(const json::Object& node, const ActionSpec& spec)
{
   int flags = flags_of(node, spec);

   if (spec.name == "say" && (node.contains("at") || node.contains("about") || node.contains("value")))
   {
      say_at(node);
      return;
   }

   for (const ActionPart& part : spec.parts)
   {
      flags |= part_value(node, spec, part);
   }

   int who = subject_of(node, spec);
   std::string op = spec.name == "use_move" && node.contains("unless") ? "CallMove"
      : spec.name == "recruit" && node.contains("rate")                ? "RecruitRate"
                                                                       : spec.op;
   const Op& instruction = at(ops(), op_number(op));

   auto operand = [&](OperandKind kind)
   {
      switch (kind)
      {
      case OperandKind::Subject:
         return who;

      case OperandKind::Flags:
         return flags;

      case OperandKind::Count:
         return std::min(count_of(list_of(node, "types")), kMaxActionArguments);

      case OperandKind::Text:
         return text_id(text_of(node, "text"), node);

      default:
         return id_of(node, spec, spec.name == "stage" ? flags : 0);
      }
   };
   code().emit(op, mapped(instruction.operands, operand));

   if (instruction.pushes > 0)
   {
      code().emit("Drop");
   }
}

int Compiler::part_value(const json::Object& node, const ActionSpec& spec, const ActionPart& part)
{
   const json::Value* given = node.find(part.field);
   std::string what = part.field == "move" || part.field == "item" || part.field == "passive" ? part.field
      : spec.name == "set_target"                                                             ? kBattler
                                                                                              : "";

   switch (part.kind)
   {
   case ActionPart::Kind::Expression:
   {
      const json::Value& operand = value_of(node, part.field);
      std::optional<int64_t> amount = spec.name == "field_effect" ? fixed_value(operand) : std::nullopt;

      if (amount && !kFieldEffectRange.holds({*amount, *amount}))
      {
         error("field-effect-amount", place_of(operand, node), {{"amount", *amount}, {"max", kMaxWord}});
      }

      value(operand, what);
      break;
   }

   case ActionPart::Kind::OptionalExpression:
      if (given != nullptr)
      {
         value(*given);
      }
      else if (part.field == "turns")
      {
         const ActionPart& condition = *spec.id();
         code().push(catalog_.turns_of(condition.list, node.text_or(condition.field, "")));
      }
      else
      {
         code().push(0);
         return kRestoreFull;
      }
      break;

   case ActionPart::Kind::Expressions:
      types(node, list_of(node, part.field));
      break;

   case ActionPart::Kind::ValueAfterWord:
      if (spec.name == "recruit" && given != nullptr)
      {
         std::optional<int64_t> rate = fixed_value(*given);

         if (rate && !kRateRange.holds({*rate, *rate}))
         {
            error("rate-range", place_of(*given, node),
                  {{"lo", kRateRange.low}, {"hi", kRateRange.high}, {"value", *rate}});
         }

         value(*given);
      }
      break;

   default:
      break;
   }

   return 0;
}

void Compiler::types(const json::Object& node, const json::Array& given)
{
   if (given.empty() || count_of(given) > kMaxActionArguments)
   {
      error("too-many-types", &node, {{"limit", kMaxActionArguments}});
   }

   for (size_t i = 0; i < std::min<size_t>(given.size(), kMaxActionArguments); i++)
   {
      value(given[i], "type");
   }
}

std::optional<int64_t> Compiler::fixed_value(const json::Value& node)
{
   std::optional<Bounds> range = range_of(node);
   return range && range->low == range->high ? std::optional(range->low) : std::nullopt;
}

int Compiler::subject_of(const json::Object& node, const ActionSpec& spec)
{
   const ActionPart* who = spec.subject();

   if (who == nullptr || !node.contains(who->field))
   {
      return subjects::kHolder;
   }

   return subject(text_of(node, who->field), node) | (who->kind == ActionPart::Kind::Side ? subjects::kSide : 0);
}

int Compiler::id_of(const json::Object& node, const ActionSpec& spec, int flags)
{
   const ActionPart& part = *spec.id();
   int limit = spec.name == "stage" ? kMaxStageId : kMaxId8;
   return lookup(part.list, text_of(node, part.field), node, singular(part.list), limit) | flags;
}

void Compiler::say_at(const json::Object& node)
{
   if (const json::Value* given = node.find("value"))
   {
      value(*given);
   }
   else
   {
      code().push(0);
   }

   const std::string* other = node.text("about");
   int about = other != nullptr ? subject(*other, node) : subjects::kNone;
   int message = lookup("messages", text_of(node, "msg"), node, "message", kMaxId8);
   const std::string* who = node.text("at");
   code().emit("SayAt", {message, who != nullptr ? subject(*who, node) : subjects::kHolder, about});
}

void Compiler::inherit_action(const json::Object& node, const ActionSpec& spec)
{
   const std::string& name = spec.name;
   check_combines(name, node);
   const std::string& role = text_of(node, "role");
   const int* found = catalog_.roles().find(role);
   int id = 0;

   if (found == nullptr)
   {
      error("unknown-id", &node, {{"what", "role"}, {"name", role}});
   }
   else if (catalog_.is_unstored(role))
   {
      error("inherit-role", &node, {{"what", name}, {"name", role}, {"why", "it is not stored: computed on read"}});
   }
   else
   {
      id = *found & kByteMask;
   }

   int from = subjects::kNone;

   if (name == "inherit" || name == "inherit_odds")
   {
      if (const std::string* source = node.text("from"))
      {
         from = subject(*source, node);
      }
      else
      {
         error("ref-arg", &node, {{"ref", name}, {"need", "needs `from input.N` (or input.ROLE)"}});
      }
   }

   std::vector<std::string> fields = value_fields(spec);

   if (name == "inherit_pick")
   {
      check_operand(node, name, "count", {0, kMaxInheritPick});
   }

   for (const std::string& field : fields)
   {
      value(value_of(node, field));
   }

   pad(kInheritOperands - count_of(fields));
   code().emit("Inherit", {from, id, index_of(inherit_kinds(), name)});
   code().emit("Drop");
}

void Compiler::pad(int count)
{
   for (int i = 0; i < count; i++)
   {
      code().push(0);
   }
}

void Compiler::check_operand(const json::Object& node, const std::string& action, const std::string& field,
                             Bounds allowed)
{
   const json::Value& operand = value_of(node, field);
   std::optional<Bounds> range = range_of(operand);

   if (range && !allowed.holds(*range))
   {
      error("encounter-arg", place_of(operand, node),
            {{"what", action},
             {"which", field},
             {"lo", range->low},
             {"hi", range->high},
             {"min", allowed.low},
             {"max", allowed.high}});
   }
}

void Compiler::encounter_action(const json::Object& node, const ActionSpec& spec)
{
   const std::string& name = spec.name;

   if (context_.hook != hooks::kEncounter && context_.hook != hooks::kEncounterMade)
   {
      error("encounter-context", &node, {{"what", name}});
   }
   else if (name == "encounter_reroll" && context_.hook != hooks::kEncounterMade)
   {
      error("reroll-context", &node);
   }

   std::vector<std::string> fields = value_fields(spec);

   for (const std::string& field : fields)
   {
      check_operand(node, name, field, encounter_range(field));
      value(value_of(node, field));
   }

   pad(kEncounterOperands - count_of(fields));
   code().emit("Encounter", {index_of(encounter_kinds(), name), spec.id() != nullptr ? id_of(node, spec, 0) : 0});
}

} // namespace jasper::effects
