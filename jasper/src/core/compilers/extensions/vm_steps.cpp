/// @file
/// See vm_steps.h.
#include "compilers/extensions/vm_steps.h"

#include <algorithm>
#include <array>

#include "compilers/manifests.h"
#include "json/json_text.h"

namespace jasper::vm_steps
{

namespace
{

using manifests::refuse;

constexpr const char* kCompare = "compare";
constexpr const char* kTarget = "target";
constexpr const char* kRef = "ref";
constexpr const char* kWidth = "width";
constexpr const char* kAlu = "alu";
constexpr const char* kWhen = "when";
constexpr std::array<int64_t, 3> kWidths = {1, 2, 4};

const std::vector<std::string> kRefParameters = {kRef, "flag", "a", "b", "dest", "src"};
const std::vector<std::string> kCompares = {"equal", "not_equal", "greater", "less", "common_bits",
                                            "no_common_bits"};
const std::vector<std::string> kAlus = {"set", "add", "sub", "or", "bic"};
const std::vector<std::string> kWhens = {"equal", "not_equal"};

/// What a step takes and which machines run it.
struct Step
{
   std::vector<std::string> parameters;
   std::vector<std::string> machines;
   bool has_width = false;
   std::string mode = {};   ///< The key that chooses what it does (kAlu or kWhen), or empty.
};

const std::map<std::string, Step, std::less<>>& steps()
{
   static const std::vector<std::string> kBattle = {VmManifest::kBattle};
   static const std::vector<std::string> kBoth = {VmManifest::kBattle, VmManifest::kAnim};
   static const std::map<std::string, Step, std::less<>> kSteps = {
      {"nop", {{}, kBoth}},
      {"jump", {{kTarget}, kBoth}},
      {"jump_if", {{kCompare, kRef, "value", kTarget}, kBoth, true}},
      {"jump_if_bytes", {{"a", "b", "size", kTarget}, kBoth, false, kWhen}},
      {"call", {{kTarget}, kBattle}},
      {"return", {{}, kBattle}},
      {"end", {{}, kBattle}},
      {"yield", {{}, kBoth}},
      {"pause", {{"frames"}, kBattle}},
      {"pause_if_set", {{"flag", "frames"}, kBattle}},
      {"wait_until", {{kCompare, kRef, "value"}, kBoth, true}},
      {"hold", {{}, kBoth}},
      {"modify", {{kRef, "value"}, kBoth, true, kAlu}},
      {"copy", {{"dest", "src", "size"}, kBoth}},
   };
   return kSteps;
}

/// What an operand is in a step, by its type. Operands of the other types can't be used there.
const std::map<std::string, std::string, std::less<>>& argument_types()
{
   static const std::map<std::string, std::string, std::less<>> kTypes = {
      {"u8", "U8"}, {"s8", "S8"}, {"u16", "U16"}, {"s16", "S16"}, {"u32", "U32"}, {"code", "Code"}, {kRef, "Ref"},
      {"battler", "U8"}, {"string", "U16"},
   };
   return kTypes;
}

void check_operand(const VmOp& op, const std::string& parameter, const std::string& name, const std::string& label)
{
   auto found = std::ranges::find(op.operands, name, &VmOperand::name);

   if (found == op.operands.end())
   {
      refuse(label, ": no operand named ", json::repr(name));
   }

   auto type = argument_types().find(found->type);

   if (type == argument_types().end() || !found->at)
   {
      refuse(label, ": operand ", json::repr(name), " (", found->type, ") cannot be a step argument");
   }

   if (contains(kRefParameters, parameter) && type->second != "Ref")
   {
      refuse(label, ": operand ", json::repr(name), " must be a ref");
   }

   if (parameter == kTarget && type->second != "Code")
   {
      refuse(label, ": operand ", json::repr(name), " must be code");
   }
}

void check_target(const VmManifest& manifest, const json::Value& target, const std::string& label)
{
   if (target.object() != nullptr)
   {
      vm_manifest::check_ref(*target.object());
   }
   else if (target.text() == nullptr || !manifest.refs.contains(*target.text()))
   {
      refuse(label, ": no ref named ", json::repr(target), " in the manifest's refs");
   }
}

void check_constant(const std::string& parameter, const json::Value& constant, const std::string& label)
{
   constexpr int64_t kMost = 0xFFFFFFFF;
   int64_t number = -1;

   if (constant.integer() != nullptr)
   {
      number = *constant.integer();
   }
   else if (parameter == kCompare)
   {
      number = manifests::place_in(kCompares, constant);
   }

   if (number < 0 || number > kMost)
   {
      refuse(label, ": constant ", json::repr(constant), " out of range");
   }

   if (parameter == kTarget || contains(kRefParameters, parameter))
   {
      refuse(label, ": a constant ", parameter, " must be given as a ref");
   }
}

void check_argument(const VmOp& op, const VmManifest& manifest, const std::string& parameter, const json::Value& value)
{
   constexpr const char* kConstant = "const";
   std::string label = message(manifest.file(), ": op ", op.name, ": ", parameter);
   const json::Object* given = value.object();

   if (value.text() != nullptr)
   {
      check_operand(op, parameter, *value.text(), label);
   }
   else if (given != nullptr && given->contains(kRef))
   {
      check_target(manifest, given->get(kRef), label);
   }
   else if (given != nullptr && given->contains(kConstant))
   {
      check_constant(parameter, given->get(kConstant), label);
   }
   else
   {
      refuse(label, ": ", json::repr(value), " is neither an operand name, a const nor a ref");
   }
}

void check_arguments(const VmOp& op, const VmManifest& manifest, const Step& step, const json::Object& given)
{
   std::string label = message(manifest.file(), ": op ", op.name, ": step ", *given.text("op"));
   json::Object arguments = vm_manifest::part(given, "args", label);

   for (const auto& [key, value] : arguments)
   {
      if (!contains(step.parameters, key))
      {
         refuse(label, " has no parameter ", json::repr(key));
      }
   }

   for (const std::string& name : step.parameters)
   {
      const json::Value* value = arguments.find(name);

      if (value == nullptr)
      {
         refuse(label, " needs ", json::repr(name));
      }

      check_argument(op, manifest, name, *value);
   }
}

void check_mode(const Step& step, const json::Object& given, const std::string& label)
{
   bool is_width = !given.contains(kWidth) || std::ranges::find(kWidths, given.integer(kWidth, 0)) != kWidths.end();

   if (step.has_width && !is_width)
   {
      refuse(label, ": width must be one of (1, 2, 4)");
   }

   if (!step.mode.empty())
   {
      const std::vector<std::string>& modes = step.mode == kAlu ? kAlus : kWhens;

      if (manifests::place_in(modes, given.get(step.mode)) < 0)
      {
         refuse(label, ": ", step.mode, " must be one of ", join(modes, ", "));
      }
   }
}

} // namespace

void check(const VmOp& op, const VmManifest& manifest)
{
   std::string label = message(manifest.file(), ": op ", op.name);

   for (const json::Object& one : op.steps)
   {
      std::string name = one.text_or("op", "");
      auto step = steps().find(name);

      if (step == steps().end())
      {
         refuse(label, ": unknown step ", json::repr(one.get("op")));
      }

      if (!contains(step->second.machines, manifest.vm))
      {
         refuse(label, ": the ", manifest.vm, " VM does not run step ", json::repr(name));
      }

      check_arguments(op, manifest, step->second, one);
      check_mode(step->second, one, message(label, ": step ", name));
   }
}

std::string text_of(const json::Object& step)
{
   std::string text = json::words(step.get("op"));

   for (const char* key : {kWidth, kAlu, kWhen})
   {
      if (const json::Value* value = step.find(key))
      {
         text += message(" ", key, " ", json::words(*value));
      }
   }

   std::vector<std::string> arguments;

   if (const json::Object* given = step.child("args"))
   {
      for (const auto& [name, value] : *given)
      {
         arguments.push_back(
            message(name, "=", value.text() != nullptr ? *value.text() : json::format_in(value, {{}, true})));
      }
   }

   return message(text, ": ", join(arguments, ", "));
}

} // namespace jasper::vm_steps
