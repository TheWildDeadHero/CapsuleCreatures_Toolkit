/// @file
/// See effect_bank.h.
#include "compilers/effects/effect_bank.h"

#include <algorithm>

#include "collections.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

constexpr int kMaxEvents = 0xFF;
constexpr int kWordBits = 32;
constexpr size_t kPlaceDigits = 4;
constexpr int kTagDigits = 4;

std::string place_text(int place)
{
   std::string digits = std::to_string(place);
   return std::string(kPlaceDigits - std::min(kPlaceDigits, digits.size()), '0') + digits;
}

} // namespace

Bank::Bank(const Compiler& compiler, const std::vector<std::vector<Handler>>& more) :
   points(compiler.points()),
   point_names(compiler.point_names())
{
   for (const Program& one : compiler.programs())
   {
      programs.push_back({.label = one.label,
                          .hook = one.hook,
                          .offset = count_of(code),
                          .length = count_of(one.code),
                          .stack = one.stack,
                          .locals = one.locals,
                          .flags = one.flags,
                          .events = std::min(one.events, kMaxEvents)});
      append(code, one.code);
   }

   for (size_t i = 0; i < compiler.owners().size(); i++)
   {
      Owner owner = compiler.owners()[i];

      if (i < more.size())
      {
         append(owner.handlers, more[i]);
      }

      add_owner(owner);
   }
}

void Bank::add_owner(const Owner& owner)
{
   uint64_t hooks = 0;
   uint32_t own_points = 0;

   for (const Handler& one : owner.handlers)
   {
      if (one.is_point())
      {
         own_points |= uint32_t{1} << one.hook;
      }
      else
      {
         hooks |= uint64_t{1} << one.hook;
      }
   }

   owners.push_back({.name = message(owner.kind, " ", owner.name),
                     .kind = index_of(hooks::owner_kinds().names(), owner.kind),
                     .id = owner.id,
                     .hooks = hooks,
                     .points = own_points,
                     .first = count_of(handlers),
                     .count = count_of(owner.handlers),
                     .tags = owner.tags,
                     .flags = owner.flags});
   append(handlers, owner.handlers);
}

std::string Bank::write_mask(uint64_t hooks)
{
   int words = (count_of(hooks::all()) + kWordBits - 1) / kWordBits;
   std::vector<std::string> texts;

   for (int i = 0; i < words; i++)
   {
      texts.push_back(hex_text(static_cast<uint32_t>(hooks >> (i * kWordBits))) + "u");
   }

   return "{{" + join(texts, ", ") + "}}";
}

Code Bank::code_of(const BankProgram& program) const
{
   return {code.begin() + program.offset, code.begin() + program.offset + program.length};
}

std::string Bank::describe() const
{
   std::vector<std::string> lines;
   int number = 0;

   for (const BankProgram& one : programs)
   {
      std::string marks = message((one.flags & Program::kYields) != 0 ? ", yields" : "",
                                  (one.flags & Program::kAsks) != 0 ? ", asks" : "",
                                  (one.flags & Program::kDraws) != 0 ? ", rng" : "");
      lines.push_back(message("program ", number++, ": ",
                              one.label, " (bytes ", one.length, ", stack ", one.stack, ", locals ", one.locals,
                              ", events ", one.events, marks, ")"));

      for (const Instruction& line : instructions_of(code_of(one)))
      {
         std::string values = join(mapped(line.values, [](int value) { return std::to_string(value); }), " ");
         lines.push_back(message("   ", place_text(line.at), "  ", line.op->name, values.empty() ? "" : "  ", values));
      }
   }

   for (const BankOwner& owner : owners)
   {
      auto first = handlers.begin() + owner.first;
      std::vector<std::string> own =
         mapped(std::vector<Handler>(first, first + owner.count), [&](const Handler& one) { return describe(one); });
      lines.push_back(message("owner ", owner.name, " (id ", owner.id, ", tags ",
                              hex_text(static_cast<uint32_t>(owner.tags), kTagDigits), ", flags ", owner.flags, "): ",
                              join(own, "; ")));
   }

   return join(lines, "\n") + "\n";
}

std::string Bank::describe(const Handler& handler) const
{
   if (handler.is_point())
   {
      return message("point ", at(point_names, handler.hook), " -> fn ", handler.program);
   }

   return message(at(hooks::all(), handler.hook).name, (handler.flags & Handler::kPerFoe) != 0 ? " per_foe" : "",
                  " -> program ", handler.program);
}

} // namespace jasper::effects
