/// @file
/// See effect_assembler.h.
#include "compilers/effects/effect_assembler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_error.h"
#include "compilers/effects/effect_limits.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

constexpr int kBits = 8;

/// The instructions a run can go on with after one.
std::vector<int> successors(const std::vector<Instruction>& all, size_t i)
{
   const Instruction& own = all[i];
   std::vector<int> found;

   if (!is_last(*own.op) && own.op->name != "Jmp" && i + 1 < all.size())
   {
      found.push_back(all[i + 1].at);
   }

   int offset = place_of_first(own.op->operands, [](OperandKind kind) { return kind == OperandKind::Offset; });

   if (offset >= 0)
   {
      found.push_back(at(own.values, offset));
   }

   return found;
}

} // namespace

int Assembler::label()
{
   labels_.push_back(-1);
   return count_of(labels_) - 1;
}

void Assembler::place(int label)
{
   labels_[static_cast<size_t>(label)] = here();
}

int Assembler::here() const
{
   return count_of(code_);
}

void Assembler::emit(std::string_view op, const std::vector<int>& values)
{
   write(op, values, std::nullopt);
}

void Assembler::jump(std::string_view op, int label, const std::vector<int>& values)
{
   write(op, values, label);
}

void Assembler::push(Wide number)
{
   int value = static_cast<int>(saturated(number));
   bool is_byte = value >= INT8_MIN && value <= INT8_MAX;
   bool is_half = value >= INT16_MIN && value <= INT16_MAX;
   emit(is_byte ? "Push8" : is_half ? "Push16" : "Push32", {value});
}

Code Assembler::finish()
{
   for (const Patch& patch : patches_)
   {
      size_t place = static_cast<size_t>(patch.at);
      int target = jasper::at(labels_, patch.label);
      code_[place] = static_cast<uint8_t>(target);
      code_[place + 1] = static_cast<uint8_t>(target >> kBits);
   }

   return code_;
}

const std::vector<int>& Assembler::local_places() const
{
   return local_places_;
}

void Assembler::write(std::string_view op, const std::vector<int>& values, std::optional<int> label)
{
   constexpr int kFirstLocal = subjects::kLocal;
   constexpr int kLastLocal = subjects::kLocal + kLocals - 1;

   int number = op_number(op);
   auto next = values.begin();
   code_.push_back(static_cast<uint8_t>(number));

   for (OperandKind kind : jasper::at(ops(), number).operands)
   {
      if (kind == OperandKind::Offset && label)
      {
         patches_.push_back({here(), *label});
         append(code_, std::vector<uint8_t>{0, 0});
         continue;
      }

      int value = *next++;
      int subject = value & subjects::kBaseMask;
      bool is_local_subject = kind == OperandKind::Subject && subject >= kFirstLocal && subject <= kLastLocal;

      if (kind == OperandKind::Local || is_local_subject)
      {
         local_places_.push_back(here());
      }

      for (int i = 0; i < size_of(kind); i++)
      {
         code_.push_back(static_cast<uint8_t>(value >> (kBits * i)));
      }
   }
}

int stack_of(const Code& code, const std::map<int, int>& callees)
{
   std::vector<Instruction> all = instructions_of(code);
   std::map<int, size_t> index;

   for (size_t i = 0; i < all.size(); i++)
   {
      index[all[i].at] = i;
   }

   // Every path is followed once: the depth at a place is the same whichever way a run comes.
   std::map<int, int> depths = {{0, 0}};
   std::vector<int> open = {0};
   int most = 0;

   while (!open.empty())
   {
      int place = open.back();
      open.pop_back();

      const Instruction& own = all[index.at(place)];
      int before = depths.at(place);
      int extra = own.op->name == "Pick" ? own.values.front() : own.op->name == "SetTypes" ? own.values.back() : 0;
      int taken = own.op->pops + extra;
      int after = before - taken + own.op->pushes;

      if (before < taken)
      {
         throw EffectError(message("internal: stack underflow at ", place, " (", own.op->name, ")"));
      }

      most = std::max(most, after);

      if (own.op->name == "Call")
      {
         auto callee = callees.find(own.values.front());
         most = std::max(most, before + (callee != callees.end() ? callee->second : 0));
      }

      for (int next : successors(all, index.at(place)))
      {
         auto [known, is_new] = depths.try_emplace(next, after);

         if (is_new)
         {
            open.push_back(next);
         }
         else if (known->second != after)
         {
            throw EffectError(message("internal: stack depth ", known->second, " and ", after, " meet at ", next));
         }
      }
   }

   return most;
}

} // namespace jasper::effects
