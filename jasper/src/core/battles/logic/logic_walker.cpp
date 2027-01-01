/// @file
/// See logic_walker.h.
#include "battles/logic/logic_walker.h"

#include <array>
#include <map>

#include "battles/logic/logic_tree.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/logic_sources.h"
#include "text.h"

namespace jasper::battle_edits
{

namespace
{

constexpr const char* kName = "name";
constexpr const char* kPoint = "point";
constexpr const char* kTags = "tags";
constexpr const char* kArguments = "args";
constexpr const char* kThen = "then";
constexpr const char* kBody = "body";
constexpr const char* kElse = "else";
constexpr const char* kValue = "value";

/// The functions whose value is one of their operands.
bool passes(const std::string& function)
{
   static const std::set<std::string> kPassing = {"min", "max", "clamp", "pick"};
   return kPassing.contains(function);
}

bool is_comparison(const std::string& op)
{
   static const std::set<std::string> kComparisons = {"==", "!=", "<", "<=", ">", ">="};
   return kComparisons.contains(op);
}

/// What an action's expression gives when it is a name.
std::string expected_by(const std::string& action, const std::string& field)
{
   static const std::map<std::pair<std::string, std::string>, std::string> kExpected = {
      {{"set_item", "item"}, "item"},
      {{"set_passive", "passive"}, "passive"},
      {{"use_move", "move"}, "move"},
      {{"set_types", "types"}, "type"},
   };
   auto found = kExpected.find({action, field});
   return found != kExpected.end() ? found->second : std::string();
}

/// The key of the variable a statement makes, or null.
const char* declared_key(const std::string& statement)
{
   return statement == "let" ? kName : statement == "for" ? "var" : statement == "ask" ? "into" : nullptr;
}

const effects::RefSpec* spec_of(const json::Object& node)
{
   std::string reference = node.text_or("ref", "");
   size_t point = reference.find('.');
   return point == std::string::npos ? effects::global_refs().find(reference)
                                     : effects::refs_of(reference.substr(0, point)).find(reference.substr(point + 1));
}

/// The kind of value an expression gives; empty when it can't be told.
std::string kind_of(const json::Value& value)
{
   const json::Object* node = value.object();

   if (node == nullptr)
   {
      return {};
   }

   if (node->contains("ref"))
   {
      const effects::RefSpec* spec = spec_of(*node);
      return spec != nullptr ? spec->kind : std::string();
   }

   const json::Array* given = node->array(kArguments);
   return passes(node->text_or("call", "")) && given != nullptr && !given->empty() ? kind_of((*given)[0])
                                                                                  : std::string();
}

std::optional<std::string> list_of_owner(const std::string& kind)
{
   for (const auto& [known, list] : battles::LogicSources::kinds())
   {
      if (known == kind)
      {
         return list;
      }
   }

   return std::nullopt;
}

} // namespace

void set_name(json::Object& owner, const NameUse& use, const std::string& name)
{
   logic_tree::edit_node_at(owner, use.path) = name;
}

class LogicWalker::Inside
{
public:
   Inside(LogicWalker& walker, const PathStep& step) :
      path_(walker.path_)
   {
      path_.push_back(step);
   }

   ~Inside()
   {
      path_.pop_back();
   }

   Inside(const Inside&) = delete;
   Inside& operator=(const Inside&) = delete;

private:
   std::vector<PathStep>& path_;
};

LogicWalker::LogicWalker(const NameLists& lists, Label label) :
   lists_(lists), label_(std::move(label))
{
}

std::vector<NameUse> LogicWalker::uses_in(const json::Object& owner)
{
   uses_.clear();

   if (const json::Object* head = owner.child("owner"))
   {
      Inside inside(*this, "owner");
      add(list_of_owner(head->text_or("kind", "")), *head, kName, owner);
   }

   const json::Array* tags = owner.array(kTags);

   for (size_t i = 0; tags != nullptr && i < tags->size(); i++)
   {
      const std::string* tag = (*tags)[i].text();
      uses_.push_back({.list = kTags, .name = tag != nullptr ? *tag : "", .where = label_(owner),
                       .path = {kTags, static_cast<int>(i)}});
   }

   const json::Array* handlers = owner.array("handlers");
   Inside inside(*this, "handlers");

   for (size_t i = 0; handlers != nullptr && i < handlers->size(); i++)
   {
      const json::Object* handler = (*handlers)[i].object();

      if (handler == nullptr || effects::is_statement(*handler, effects::kComment))
      {
         continue;
      }

      Inside member(*this, static_cast<int>(i));
      locals_.clear();
      declare(handler->array(kBody));
      add("points", *handler, kPoint, *handler);
      expression_in(*handler, "when", *handler);
      block(*handler, kBody, *handler);
   }

   return std::move(uses_);
}

void LogicWalker::add(const std::optional<std::string>& list, const json::Object& holder, std::string_view key,
                      const json::Object& at)
{
   if (const std::string* name = holder.text(key))
   {
      std::vector<PathStep> path = path_;
      path.emplace_back(std::string(key));
      uses_.push_back({.list = list, .name = *name, .where = label_(at), .path = NodePath(std::move(path))});
   }
}

void LogicWalker::declare(const json::Array* body)
{
   for (const json::Object* one : body != nullptr ? body->objects() : std::vector<const json::Object*>())
   {
      const char* key = declared_key(one->text_or(effects::kStatement, ""));

      if (const std::string* name = key != nullptr ? one->text(key) : nullptr)
      {
         locals_.insert(*name);
      }

      for (const char* inner : {kBody, kThen, kElse})
      {
         declare(one->array(inner));
      }
   }
}

const json::Object& LogicWalker::placed(const json::Object& node, const json::Object& around) const
{
   return label_(node).empty() ? around : node;
}

void LogicWalker::expression_in(const json::Object& holder, std::string_view key, const json::Object& at,
                                const std::string& wanted)
{
   Inside inside(*this, std::string(key));
   expression(holder.get(key), at, wanted);
}

void LogicWalker::arguments(const json::Array& list, const json::Object& at, const std::string& wanted)
{
   for (size_t i = 0; i < list.size(); i++)
   {
      Inside inside(*this, static_cast<int>(i));
      expression(list[i], at, wanted);
   }
}

void LogicWalker::expression(const json::Value& value, const json::Object& at, const std::string& wanted)
{
   const json::Object* node = value.object();

   if (node == nullptr)
   {
      return;
   }

   const json::Object& here = placed(*node, at);

   if (node->contains(kName))
   {
      bare_name(*node, here, wanted);
      return;
   }

   if (node->contains("ref"))
   {
      reference(*node, here);
      return;
   }

   const json::Array* given = node->array(kArguments);

   if (given == nullptr)
   {
      return;
   }

   Inside inside(*this, kArguments);

   if (is_comparison(node->text_or("op", "")) && given->size() == battles::kPair)
   {
      // Each side says what a name on the other one is.
      for (size_t i = 0; i < battles::kPair; i++)
      {
         Inside operand(*this, static_cast<int>(i));
         expression((*given)[i], here, kind_of((*given)[1 - i]));
      }

      return;
   }

   arguments(*given, here, passes(node->text_or("call", "")) ? wanted : std::string());
}

void LogicWalker::bare_name(const json::Object& node, const json::Object& at, const std::string& wanted)
{
   std::string name = node.text_or(kName, "");

   if (locals_.contains(name))
   {
      return;
   }

   if (const std::string* list = effects::value_kinds().find(wanted))
   {
      add(*list, node, kName, at);
      return;
   }

   std::vector<std::string> having;

   for (const auto& [kind, list] : effects::value_kinds())
   {
      if (holds(list, name))
      {
         having.push_back(list);
      }
   }

   add(having.size() == 1 ? std::optional(having[0]) : std::nullopt, node, kName, at);
}

void LogicWalker::reference(const json::Object& node, const json::Object& at)
{
   constexpr const char* kArgument = "arg";
   const effects::RefSpec* spec = spec_of(node);
   const std::string* name = node.text(kArgument);

   if (spec == nullptr || name == nullptr)
   {
      return;
   }

   if (spec->has == effects::kAnything)
   {
      std::optional<std::string> found;

      for (const auto& [kind, list] : effects::has_lists())
      {
         if (!found && holds(list, *name))
         {
            found = list;
         }
      }

      add(found, node, kArgument, at);
   }
   else if (!spec->argument.empty() && spec->argument != "index")
   {
      bool is_slot = spec->argument == "counters" || spec->argument == "words";
      add(is_slot ? "volatiles" : spec->argument, node, kArgument, at);
   }
}

bool LogicWalker::holds(const std::string& list, const std::string& name) const
{
   const std::vector<std::string>* names = lists_.find(list);
   return names != nullptr && contains(*names, name);
}

void LogicWalker::block(const json::Object& holder, std::string_view key, const json::Object& at)
{
   const json::Array* body = holder.array(key);
   Inside inside(*this, std::string(key));

   for (size_t i = 0; body != nullptr && i < body->size(); i++)
   {
      if (const json::Object* one = (*body)[i].object())
      {
         Inside place(*this, static_cast<int>(i));
         statement(*one, placed(*one, at));
      }
   }
}

void LogicWalker::statement(const json::Object& node, const json::Object& at)
{
   std::string kind = node.text_or(effects::kStatement, "");

   if (kind == "let")
   {
      expression_in(node, kValue, at);
   }
   else if (kind == "assign")
   {
      expression_in(node, "target", at);
      expression_in(node, kValue, at, kind_of(node.get("target")));
   }
   else if (kind == "if")
   {
      expression_in(node, "cond", at);
   }
   else if (kind == "chance")
   {
      expression_in(node, "n", at);
      expression_in(node, "m", at);
   }
   else if (kind == "repeat")
   {
      expression_in(node, "count", at);
   }
   else if (kind != "for")
   {
      if (const effects::ActionSpec* found = effects::actions().find(kind))
      {
         action(node, *found, at);
      }

      return;
   }

   for (const char* inner : {kThen, kBody, kElse})
   {
      block(node, inner, at);
   }
}

void LogicWalker::action(const json::Object& node, const effects::ActionSpec& action, const json::Object& at)
{
   using Kind = effects::ActionPart::Kind;

   for (const effects::ActionPart& part : action.parts)
   {
      std::string wanted = expected_by(action.name, part.field);

      switch (part.kind)
      {
      case Kind::Id:
      case Kind::OptionalId:
      case Kind::IdAfterWord:
         add(part.list, node, part.field, at);
         break;

      case Kind::Expression:
      case Kind::OptionalExpression:
      case Kind::ValueAfterWord:
         expression_in(node, part.field, at, wanted);
         break;

      case Kind::Expressions:
         if (const json::Array* list = node.array(part.field))
         {
            Inside inside(*this, part.field);
            arguments(*list, at, wanted);
         }

         break;

      default:
         break;
      }
   }
}

} // namespace jasper::battle_edits
