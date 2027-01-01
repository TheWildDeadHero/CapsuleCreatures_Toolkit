/// @file
/// The compiled logic of a battle as the engine holds it.
#pragma once

#include <cstdint>
#include <string>
#include <vector>

#include "compilers/effects/effect_compiler.h"

namespace jasper::effects
{

struct BankProgram
{
   std::string label;
   std::string hook;
   int offset;          ///< Its place in the bank's code.
   int length;
   int stack;
   int locals;
   int flags;
   int events;
};

struct BankOwner
{
   std::string name;    ///< Kind and name.
   int kind;
   int id;
   uint64_t hooks;      ///< A bit for each hook it has handlers for.
   uint32_t points;     ///< A bit for each point.
   int first;           ///< Its first handler.
   int count;
   int tags;
   int flags;
};

struct Bank
{
   Code code = {};
   std::vector<BankProgram> programs = {};
   std::vector<Handler> handlers = {};
   std::vector<BankOwner> owners = {};
   std::vector<PointFunction> points = {};
   std::vector<std::string> point_names = {};

   Bank() = default;

   /// What a compiler without errors made.

   /// @param more  handlers each owner has besides those of its logic, by owner
   explicit Bank(const Compiler& compiler, const std::vector<std::vector<Handler>>& more = {});

   Code code_of(const BankProgram& program) const;

   /// The programs as text, one instruction a line.
   std::string describe() const;

   /// A mask of hooks as the engine's tables write it.
   static std::string write_mask(uint64_t hooks);

private:
   void add_owner(const Owner& owner);
   std::string describe(const Handler& handler) const;
};

} // namespace jasper::effects
