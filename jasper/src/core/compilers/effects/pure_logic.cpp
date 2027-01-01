/// @file
/// See pure_logic.h.
#include "compilers/effects/pure_logic.h"

#include <algorithm>
#include <map>

#include "collections.h"
#include "errors.h"

namespace jasper::effects
{

namespace
{

/// The modes of a modification, in the order of modify_modes().
enum Mode : int
{
   kBy,
   kAdd,
   kSet,
};

bool value_reads(const PureValue& value, int index)
{
   return (value.kind == PureValue::Kind::Read && value.index == index) ||
      std::ranges::any_of(value.values, [&](const PureValue& one) { return value_reads(one, index); });
}

bool body_reads(const std::vector<PureStatement>& body, int index)
{
   auto reads = [&](const PureStatement& one)
   { return value_reads(one.value, index) || body_reads(one.then, index) || body_reads(one.other, index); };
   return std::ranges::any_of(body, reads);
}

/// One run of a function.
class Run
{
public:
   Run(int64_t value, const PureReader& read) :
      value_(value),
      read_(read)
   {
   }

   /// @return whether the function returned
   bool body(const std::vector<PureStatement>& statements);
   int64_t of(const PureValue& node) const;

   int64_t value() const
   {
      return value_;
   }

private:
   int64_t operation(const PureValue& node) const;
   int64_t call(const PureValue& node) const;

   int64_t value_;
   const PureReader& read_;
   std::map<std::string, int64_t> locals_;
};

bool Run::body(const std::vector<PureStatement>& statements)
{
   for (const PureStatement& statement : statements)
   {
      switch (statement.kind)
      {
      case PureStatement::Kind::Set:
         locals_[statement.name] = of(statement.value);
         break;

      case PureStatement::Kind::If:
         if (body(of(statement.value) != 0 ? statement.then : statement.other))
         {
            return true;
         }
         break;

      case PureStatement::Kind::Modify:
      {
         int64_t by = of(statement.value);
         value_ = statement.mode == kBy ? times_factor(value_, by)
            : statement.mode == kAdd    ? saturated(Wide{value_} + by)
                                        : by;
         break;
      }

      case PureStatement::Kind::Return:
         return true;
      }
   }

   return false;
}

int64_t Run::of(const PureValue& node) const
{
   switch (node.kind)
   {
   case PureValue::Kind::Number:
      return static_cast<int64_t>(std::clamp<Wide>(node.number, INT64_MIN, INT64_MAX));

   case PureValue::Kind::Local:
   {
      auto found = locals_.find(node.name);

      if (found == locals_.end())
      {
         throw ManifestError("local " + node.name + " has no value");
      }

      return found->second;
   }

   case PureValue::Kind::Given:
      return value_;

   case PureValue::Kind::Ask:
      return read_(true, node.index, node.subject, node.argument) != 0 ? 1 : 0;

   case PureValue::Kind::Read:
      return saturated(read_(false, node.index, node.subject, node.argument));

   case PureValue::Kind::Operation:
      return operation(node);

   case PureValue::Kind::Call:
      return call(node);
   }

   return 0;
}

int64_t Run::operation(const PureValue& node) const
{
   int64_t first = of(node.values.front());

   if (node.name == "and")
   {
      return first != 0 && of(node.values.back()) != 0 ? 1 : 0;
   }

   if (node.name == "or")
   {
      return first != 0 || of(node.values.back()) != 0 ? 1 : 0;
   }

   if (node.name == "not")
   {
      return first == 0 ? 1 : 0;
   }

   if (node.name == "neg")
   {
      return saturated(-Wide{first});
   }

   return computed(node.name, first, of(node.values.back()));
}

int64_t Run::call(const PureValue& node) const
{
   std::vector<int64_t> given = mapped(node.values, [&](const PureValue& one) { return of(one); });

   if (node.name == "min")
   {
      return std::ranges::min(given);
   }

   if (node.name == "max")
   {
      return std::ranges::max(given);
   }

   if (node.name == "clamp")
   {
      return std::max(given.at(1), std::min(given.back(), given.front()));
   }

   if (node.name == "abs")
   {
      return saturated(given.front() < 0 ? -Wide{given.front()} : Wide{given.front()});
   }

   if (node.name == "scale")
   {
      return times_factor(given.front(), given.back());
   }

   // pick: the first operand says which of the others.
   int64_t last = count_of(given) - 1;
   return given.at(static_cast<size_t>(std::max<int64_t>(0, std::min(last - 1, given.front())) + 1));
}

} // namespace

bool PureHandler::reads(int index) const
{
   return (when && value_reads(*when, index)) || body_reads(body, index);
}

int64_t PureHandler::run(int64_t value, const PureReader& read) const
{
   Run run(value, read);

   if (!when || run.of(*when) != 0)
   {
      run.body(body);
   }

   return run.value();
}

} // namespace jasper::effects
