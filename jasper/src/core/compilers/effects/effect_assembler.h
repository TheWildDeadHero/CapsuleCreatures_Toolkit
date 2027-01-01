/// @file
/// Puts the code of one effect program together.
#pragma once

#include <map>
#include <optional>
#include <string_view>
#include <vector>

#include "compilers/effects/effect_numbers.h"
#include "compilers/effects/effect_ops.h"

namespace jasper::effects
{

class Assembler
{
public:
   /// A place to jump to, which place() gives a position later.
   int label();
   void place(int label);

   /// Where the next instruction goes.
   int here() const;

   void emit(std::string_view op, const std::vector<int>& values = {});

   /// An instruction that can go on at a label; the other operands follow.
   void jump(std::string_view op, int label, const std::vector<int>& values = {});

   /// Puts a number on the stack.
   void push(Wide number);

   /// The code with its jumps filled in.
   Code finish();

   /// Where the code names locals: they move when the program is called by others.
   const std::vector<int>& local_places() const;

private:
   struct Patch
   {
      int at;
      int label;
   };

   void write(std::string_view op, const std::vector<int>& values, std::optional<int> label);

   Code code_;
   std::vector<int> labels_;
   std::vector<Patch> patches_;
   std::vector<int> local_places_;
};

/// The most values a program has on the stack.
/// @param callees  what each program it calls needs, by number
int stack_of(const Code& code, const std::map<int, int>& callees);

} // namespace jasper::effects
