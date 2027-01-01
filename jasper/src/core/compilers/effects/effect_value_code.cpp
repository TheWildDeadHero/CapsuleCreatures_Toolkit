/// @file
/// See effect_compiler.h. Here: values and conditions.
#include "collections.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_limits.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

constexpr int kOddsLimit = 0xFFFF;

/// The operands of odds() that are numbers.
constexpr size_t kOddsNumbers = 2;

using OpNames = std::map<std::string_view, std::string_view>;

/// The instruction of an operator of two values, or empty.
std::string_view operator_op(std::string_view op)
{
   static const OpNames names =
   {
      {"+", "Add"}, {"-", "Sub"}, {"*", "Mul"}, {"/", "Div"}, {"%", "Mod"}, {"<<", "Shl"}, {">>", "Shr"},
      {"==", "Eq"}, {"!=", "Ne"}, {"<", "Lt"}, {"<=", "Le"}, {">", "Gt"}, {">=", "Ge"},
   };
   auto found = names.find(op);
   return found != names.end() ? found->second : "";
}

std::string_view function_op(std::string_view name)
{
   static const OpNames names =
   {
      {"min", "Min"}, {"max", "Max"}, {"clamp", "Clamp"}, {"abs", "Abs"}, {"scale", "MulQ8"}, {"chance", "Chance"},
      {"between", "Between"}, {"rand", "Rand"},
   };
   return names.at(name);
}

/// The operator of a node, or empty.
std::string op_of(const json::Value& node)
{
   return node.object() != nullptr ? node.object()->text_or("op", "") : "";
}

} // namespace

bool compares(std::string_view op)
{
   return op == "==" || op == "!=" || op == "<" || op == "<=" || op == ">" || op == ">=";
}

bool keeps_kind(std::string_view function)
{
   return function == "min" || function == "max" || function == "clamp";
}

std::string Compiler::static_kind(const json::Value& node)
{
   if (number_in(node))
   {
      return kInt;
   }

   const json::Object* tree = node.object();

   if (tree == nullptr)
   {
      return "";
   }

   if (tree->contains("subject"))
   {
      return kBattler;
   }

   if (const std::string* name = tree->text("name"))
   {
      const Local* local = scope_.find(*name);
      return local != nullptr ? local->kind : "";
   }

   if (const std::string* name = tree->text("ref"))
   {
      const RefSpec* spec = spec_of(*name);
      return spec != nullptr ? spec->kind : "";
   }

   const std::string* function = tree->text("call");
   const json::Array* operands = tree->array("args");
   bool is_kept = function != nullptr && keeps_kind(*function) && operands != nullptr && !operands->empty();
   return is_kept ? static_kind((*operands)[0]) : "";
}

Compiler::NamedValue Compiler::name_value(const json::Object& node, const std::string& expected)
{
   const std::string& name = text_of(node, "name");

   if (const Local* local = scope_.find(name))
   {
      return {.kind = local->kind, .id = std::nullopt};
   }

   if (name == kNone)
   {
      if (const int* none = none_values().find(expected))
      {
         return {.kind = expected, .id = *none};
      }

      error("none-kind", &node, {{"kinds", join(none_values().names(), ", ")}});
      return {.kind = kInt, .id = 0};
   }

   if (const std::string* list = value_kinds().find(expected))
   {
      return {.kind = expected, .id = lookup(*list, name, node, expected, kMaxId16)};
   }

   // Any kind may be meant, as long as only one has the name.
   std::vector<NamedValue> matches;

   for (const auto& [kind, list] : value_kinds())
   {
      if (std::optional<int> id = catalog_.find(list, name))
      {
         matches.push_back({.kind = kind, .id = id});
      }
   }

   if (matches.size() == 1)
   {
      return matches.front();
   }

   if (!matches.empty())
   {
      error("ambiguous-name", &node, {{"name", name}, {"kinds", names_joined(matches, &NamedValue::kind)}});
   }
   else
   {
      error("unknown-name", &node, {{"name", name}});
   }

   return {.kind = kInt, .id = 0};
}

std::string Compiler::value(const json::Value& node, const std::string& expected)
{
   if (std::optional<Wide> number = number_in(node))
   {
      code().push(*number);
      return kInt;
   }

   const json::Object* tree = node.object();

   if (tree == nullptr)
   {
      error("syntax", nullptr, {{"text", "not an expression: " + json::repr(node)}});
      return kInt;
   }

   if (const std::string* decimals = tree->text("dec"))
   {
      code().push(decimal_factor(*decimals));
      return kInt;
   }

   if (const std::string* name = tree->text("name"))
   {
      NamedValue named = name_value(*tree, expected);

      if (named.id)
      {
         code().push(*named.id);
      }
      else
      {
         code().emit("Load", {scope_.find(*name)->slot});
      }

      return named.kind;
   }

   if (const std::string* who = tree->text("subject"))
   {
      code().emit("Subj", {subject(*who, *tree)});
      return kBattler;
   }

   return tree->contains("ref") ? reference(*tree)
      : tree->contains("call")  ? function(*tree, expected)
                                : operation(*tree);
}

std::string Compiler::reference(const json::Object& node)
{
   std::optional<ResolvedRef> found = resolve(node);

   if (!found)
   {
      code().push(0);
      return kInt;
   }

   read(*found);
   return found->spec->kind;
}

std::string Compiler::operation(const json::Object& node)
{
   std::string op = node.text_or("op", "");

   if (op == "and" || op == "or")
   {
      int no = code().label();
      int end = code().label();
      jump_unless(json::Value(node), no);
      code().push(1);
      code().jump("Jmp", end);
      code().place(no);
      code().push(0);
      code().place(end);
      return kBool;
   }

   static const json::Array none;
   const json::Array& operands = node.array("args") != nullptr ? *node.array("args") : none;

   if (op == "not" || op == "neg")
   {
      value(operand_of(operands, 0));
      code().emit(op == "not" ? "Not" : "Neg");
      return op == "not" ? kBool : kInt;
   }

   std::string_view instruction = operator_op(op);

   if (instruction.empty())
   {
      error("syntax", &node, {{"text", "unknown operator " + json::repr(node.get("op"))}});
      return kInt;
   }

   const json::Value& left = operand_of(operands, 0);
   const json::Value& right = operand_of(operands, 1);
   value(left, static_kind(right));
   value(right, static_kind(left));
   code().emit(instruction);
   range_of_operation(node);
   return compares(op) ? kBool : kInt;
}

bool Compiler::check_call(const json::Object& node, const std::string& name, int count)
{
   const Arity* takes = functions().find(name);

   if (takes == nullptr)
   {
      error("unknown-function", &node, {{"name", name}});
      return false;
   }

   if (count >= takes->least && count <= takes->most)
   {
      return true;
   }

   std::string want =
      takes->least == takes->most ? std::to_string(takes->least) : message(takes->least, "-", takes->most);
   error("arity", &node, {{"name", name}, {"want", want}, {"got", count}});
   return false;
}

std::string Compiler::function(const json::Object& node, const std::string& expected)
{
   const std::string& name = text_of(node, "call");
   const json::Array& operands = list_of(node, "args");

   if (!check_call(node, name, count_of(operands)))
   {
      code().push(0);
      return kInt;
   }

   if (draws(name))
   {
      refuse_draw(&node, name + "() (it draws)");
      program_->flags |= Program::kDraws;
   }

   if (name == "odds")
   {
      odds(node, operands);
      return kBool;
   }

   if (name == "is_foe" || name == "is_ally")
   {
      int first = creature(operands[0], node);
      int second = creature(operands[1], node);
      int side = index_of(ref_names(), "side");
      code().emit("Get", {side, first, 0});
      code().emit("Get", {side, second, 0});
      code().emit(name == "is_foe" ? "Ne" : "Eq");
      return kBool;
   }

   std::vector<std::string> kinds;

   for (const json::Value& operand : operands)
   {
      bool passes_on = keeps_kind(name) || (name == "pick" && !kinds.empty());
      kinds.push_back(value(operand, passes_on ? expected : ""));
   }

   if (name == "pick")
   {
      code().emit("Pick", {count_of(operands) - 1});
      return kInt;
   }

   code().emit(function_op(name));
   range_of_call(node);
   return name == "chance" ? kBool : keeps_kind(name) ? kinds.front() : kInt;
}

void Compiler::refuse_draw(const json::Object* node, const std::string& what)
{
   if (context_.is_in_point)
   {
      error("pure", node, {{"what", what}});
   }
   else if (context_.is_pure())
   {
      error("pure-hook", node, {{"hook", context_.hook}, {"what", what}});
   }
}

void Compiler::odds(const json::Object& node, const json::Array& operands)
{
   static constexpr const char* kNames[] = {"n", "m"};

   for (size_t i = 0; i < kOddsNumbers; i++)
   {
      std::optional<Bounds> range = range_of(operands[i]);

      if (range && range->high > kOddsLimit)
      {
         error("odds-range", operands[i].object(),
               {{"which", kNames[i]}, {"hi", range->high}, {"limit", kOddsLimit}});
      }
   }

   value(operands[0]);
   value(operands[1]);
   size_t place = kOddsNumbers;

   for (const char* usual : {"user", "target"})
   {
      if (place < operands.size())
      {
         value(operands[place], kBattler);
      }
      else
      {
         code().emit("Subj", {subject(usual, node)});
      }

      place++;
   }

   code().emit("Odds");
}

int Compiler::creature(const json::Value& given, const json::Object& node)
{
   const json::Object* tree = given.object();

   if (const std::string* who = tree != nullptr ? tree->text("subject") : nullptr)
   {
      return subject(*who, node);
   }

   const std::string* name = tree != nullptr ? tree->text("name") : nullptr;

   if (const Local* local = name != nullptr ? scope_.find(*name) : nullptr)
   {
      return subjects::kLocal + local->slot;
   }

   value(given);
   int slot = scope_.allocate();
   code().emit("Store", {slot});
   return subjects::kLocal + slot;
}

void Compiler::jump_unless(const json::Value& node, int label)
{
   std::string op = op_of(node);

   if (op == "and")
   {
      const json::Array& operands = list_of(*node.object(), "args");
      jump_unless(operand_of(operands, 0), label);
      jump_unless(operand_of(operands, 1), label);
   }
   else if (op == "or")
   {
      const json::Array& operands = list_of(*node.object(), "args");
      int yes = code().label();
      jump_if(operand_of(operands, 0), yes);
      jump_unless(operand_of(operands, 1), label);
      code().place(yes);
   }
   else if (op == "not")
   {
      jump_if(operand_of(list_of(*node.object(), "args"), 0), label);
   }
   else
   {
      value(node);
      code().jump("Jz", label);
   }
}

void Compiler::jump_if(const json::Value& node, int label)
{
   std::string op = op_of(node);

   if (op == "or")
   {
      const json::Array& operands = list_of(*node.object(), "args");
      jump_if(operand_of(operands, 0), label);
      jump_if(operand_of(operands, 1), label);
   }
   else if (op == "and")
   {
      const json::Array& operands = list_of(*node.object(), "args");
      int no = code().label();
      jump_unless(operand_of(operands, 0), no);
      jump_if(operand_of(operands, 1), label);
      code().place(no);
   }
   else if (op == "not")
   {
      jump_unless(operand_of(list_of(*node.object(), "args"), 0), label);
   }
   else
   {
      value(node);
      code().jump("Jnz", label);
   }
}

void Compiler::factor(const json::Value& node)
{
   if (std::optional<Wide> number = number_in(node))
   {
      code().push(*number * kFactorOne);
   }
   else
   {
      value(node);
   }
}

} // namespace jasper::effects
