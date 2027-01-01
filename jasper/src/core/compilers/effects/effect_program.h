/// @file
/// The programs, handlers and owners the effect compiler makes.
#pragma once

#include <algorithm>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/effects/effect_assembler.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/pure_logic.h"

namespace jasper::effects
{

/// A handler's or sub's program.
struct Program
{
   /// @name What a program can do, as flags
   ///@{
   static constexpr int kYields = 1;
   static constexpr int kAsks = 2;
   static constexpr int kDraws = 4;
   ///@}

   int index;
   int owner;
   std::string label;            ///< What the messages call it.
   const json::Object* node;     ///< Its tree.
   std::string hook;             ///< Its hook or phase; empty for a sub.
   bool may_yield = false;

   Code code = {};
   Assembler assembler = {};
   int own_locals = 0;
   int first_local = 0;          ///< Locals of the programs that call it go first.
   int locals = 0;
   int stack = 0;
   int flags = 0;
   int events = 0;               ///< Most events of one step.

   bool is_sub() const
   {
      return hook.empty();
   }
};

/// A handler of an owner.
struct Handler
{
   /// @name Flags
   ///@{
   static constexpr int kPoint = 1;
   static constexpr int kPerFoe = 2;
   ///@}

   int hook;       ///< The number of its hook or point.
   int flags;
   int program;    ///< The number of its program or function.

   bool is_point() const
   {
      return (flags & kPoint) != 0;
   }
};

/// Something that has logic.
struct Owner
{
   /// The flag of an owner whose name is shown when it acts.
   static constexpr int kAnnounce = 1;

   std::string kind;
   std::string name;
   int id;
   int tags;
   int flags;
   std::vector<Handler> handlers = {};
};

/// A point handler as a function.
struct PointFunction
{
   std::string label;
   std::string point;
   PureHandler function;
};

/// A local of a program.
struct Local
{
   int slot;
   std::string kind;
   std::optional<Bounds> range;
};

/// The locals in the blocks around a statement.
class Scope
{
public:
   const Local* find(const std::string& name) const
   {
      for (auto block = blocks_.rbegin(); block != blocks_.rend(); ++block)
      {
         if (auto found = block->find(name); found != block->end())
         {
            return &found->second;
         }
      }

      return nullptr;
   }

   int allocate(int count = 1)
   {
      int slot = next_;
      next_ += count;
      most_ = std::max(most_, next_);
      return slot;
   }

   void declare(const std::string& name, Local local)
   {
      blocks_.back().insert_or_assign(name, std::move(local));
   }

   /// What an assignment may have put into a local is unknown.
   void forget_range(const std::string& name)
   {
      for (auto block = blocks_.rbegin(); block != blocks_.rend(); ++block)
      {
         if (auto found = block->find(name); found != block->end())
         {
            found->second.range = std::nullopt;
            return;
         }
      }
   }

   /// Opens a block.
   /// @return what close() takes
   int open()
   {
      blocks_.emplace_back();
      return next_;
   }

   void close(int mark)
   {
      blocks_.pop_back();
      next_ = mark;
   }

   /// The most slots used at once.
   int most() const
   {
      return most_;
   }

private:
   std::vector<std::map<std::string, Local>> blocks_ = {{}};
   int next_ = 0;
   int most_ = 0;
};

/// What is being compiled.
struct Context
{
   std::string label = {};
   std::string owner_kind = {};
   std::string owner_name = {};
   std::string hook = {};
   const HookSpec* spec = nullptr;
   bool may_yield = false;
   bool is_in_sub = false;
   bool is_in_point = false;
   std::string file = {};

   bool is_pure() const
   {
      return spec != nullptr && spec->is_pure;
   }
};

} // namespace jasper::effects
