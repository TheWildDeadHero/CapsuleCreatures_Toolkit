/// @file
/// See effect_compiler.h. Here: names and references.
#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_limits.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

constexpr std::string_view kInputPrefix = "input.";
constexpr const char* kSlots = "combine_slots";
constexpr const char* kIndexArgument = "index";

/// The names of the slots whose place is the same for every method.
std::string clear_names(const OrderedMap<std::optional<int>>& slots)
{
   std::vector<std::string> names;

   for (const auto& [name, place] : slots)
   {
      if (place)
      {
         names.push_back(name);
      }
   }

   std::ranges::sort(names);
   return names.empty() ? kNone : join(names, ", ");
}

std::string spaced(std::string text)
{
   std::ranges::replace(text, '_', ' ');
   return text;
}

/// A list's name without its last s.
std::string one_of_list(const std::string& list)
{
   return spaced(list.substr(0, list.find_last_not_of('s') + 1));
}

} // namespace

int Compiler::lookup(const std::string& list, const std::string& name, const json::Object& node,
                     const std::string& what, int limit)
{
   if (!catalog_.has_list(list))
   {
      error("no-list", &node, {{"list", list}, {"name", name}});
      return 0;
   }

   std::optional<int> id = catalog_.find(list, name);

   if (!id)
   {
      error("unknown-id", &node, {{"what", what}, {"name", name}});
      return 0;
   }

   if (*id > limit)
   {
      error("id-range", &node, {{"what", what}, {"name", name}, {"id", *id}, {"limit", limit}});
      return 0;
   }

   return *id;
}

int Compiler::subject(const std::string& name, const json::Object& node)
{
   if (int number = index_of(battlers(), name); number >= 0)
   {
      return number;
   }

   if (name.starts_with(kInputPrefix))
   {
      return input_subject(name, node);
   }

   if (const Local* local = scope_.find(name))
   {
      return subjects::kLocal + local->slot;
   }

   error("unknown-subject", &node, {{"name", name}});
   return subjects::kHolder;
}

int Compiler::input_subject(const std::string& name, const json::Object& node)
{
   constexpr int kDecimal = 10;

   check_combines(name, node);
   std::string which = name.substr(kInputPrefix.size());
   OrderedMap<std::optional<int>> slots = catalog_.slots_of(kSlots);
   bool is_number = !which.empty() && which.find_first_not_of("0123456789") == std::string::npos;
   std::optional<int64_t> index;

   if (is_number)
   {
      index = whole_number(which, kDecimal);
   }
   else if (const std::optional<int>* slot = slots.find(which))
   {
      index = *slot;
   }

   if (index && *index >= 0 && *index < kMaxCombineInputs)
   {
      return subjects::kInput + static_cast<int>(*index);
   }

   error("unknown-input", &node, {{"name", name}, {"limit", kMaxCombineInputs}, {"roles", clear_names(slots)}});
   return subjects::kInput;
}

int Compiler::item_slot(const std::string& name, const json::Object& node)
{
   check_combines("field.combine_item", node);
   OrderedMap<std::optional<int>> slots = catalog_.slots_of(kCombineItems);
   const std::optional<int>* slot = slots.find(name);

   if (slot != nullptr && *slot)
   {
      return **slot;
   }

   error("unknown-item-slot", &node, {{"name", name}, {"roles", clear_names(slots)}});
   return 0;
}

void Compiler::check_combines(const std::string& what, const json::Object& node)
{
   if (context_.hook != hooks::kCombine)
   {
      error("combine-context", &node, {{"what", what}});
   }
}

std::pair<std::string, std::string> Compiler::split_ref(const std::string& name) const
{
   std::vector<std::string> parts = split(name, '.');
   size_t words = 1;

   if (parts.size() > 1 && parts.front() == kInput)
   {
      // input.ROLE.field, or input.METHOD.ROLE.field
      constexpr size_t kLongHead = 3;
      words = parts.size() >= kLongHead && catalog_.slots_of(kSlots).contains(parts[1] + "." + parts[kLongHead - 1])
         ? kLongHead
         : kLongHead - 1;
   }

   auto middle = parts.begin() + static_cast<std::ptrdiff_t>(words);
   return {join({parts.begin(), middle}, "."), join({middle, parts.end()}, ".")};
}

const RefSpec* Compiler::spec_of(const std::string& name) const
{
   auto [head, field] = split_ref(name);
   bool is_global = field.empty() && head.find('.') == std::string::npos;
   return is_global ? global_refs().find(name) : refs_of(head).find(field);
}

std::optional<ResolvedRef> Compiler::resolve(const json::Object& node)
{
   const std::string& name = text_of(node, "ref");
   auto [head, field] = split_ref(name);

   if (field.empty())
   {
      return resolve_global(node, name);
   }

   int who = subjects::kHolder;

   if (head == "move")
   {
      who = subjects::kMove;
   }
   else if (head == "field")
   {
      who = field_subject(field, node);
   }
   else if (head == "side")
   {
      const std::string* of = node.text("of");

      if (of == nullptr)
      {
         refuse_argument(node, "needs side(subject)");
         return std::nullopt;
      }

      who = subject(*of, node) | subjects::kSide;
   }
   else
   {
      who = subject(head, node);
   }

   const RefSpec* spec = refs_of(head).find(field);

   if (spec == nullptr)
   {
      error("unknown-ref", &node, {{"ref", name}});
      return std::nullopt;
   }

   if (!spec->has.empty())
   {
      return resolve_has(*spec, who, node);
   }

   if (field == "role")
   {
      return resolve_role(*spec, who, node);
   }

   if (field == kTransformsWith)
   {
      return resolve_item(*spec, who, node);
   }

   return ResolvedRef{
      .form = ResolvedRef::Form::Get, .spec = spec, .subject = who, .first = argument_of(*spec, node)};
}

std::optional<ResolvedRef> Compiler::resolve_global(const json::Object& node, const std::string& name)
{
   const RefSpec* spec = global_refs().find(name);

   if (spec == nullptr)
   {
      error("unknown-ref", &node, {{"ref", name}});
      return std::nullopt;
   }

   if (context_.is_in_point && (name == "dealt" || name == "owner"))
   {
      error("pure", &node, {{"what", "reading " + name}});
   }

   return ResolvedRef{
      .form = ResolvedRef::Form::Get, .spec = spec, .subject = subjects::kNone, .first = argument_of(*spec, node)};
}

int Compiler::field_subject(const std::string& field, const json::Object& node)
{
   if (field == kStepEffect)
   {
      if (context_.hook != hooks::kSteps)
      {
         error("steps-context", &node);
      }

      return subjects::kNone;
   }

   if (field != kCombineMethod && field != kCombineInputs)
   {
      return subjects::kField;
   }

   check_combines("field." + field, node);
   return subjects::kNone;
}

std::optional<ResolvedRef> Compiler::resolve_role(const RefSpec& spec, int subject, const json::Object& node)
{
   const std::string* role = node.text("arg");

   if (role == nullptr)
   {
      refuse_argument(node, "needs a role name");
      return std::nullopt;
   }

   const int* id = catalog_.roles().find(*role);

   if (id == nullptr)
   {
      error("unknown-id", &node, {{"what", "role"}, {"name", *role}});
      return std::nullopt;
   }

   return ResolvedRef{.form = ResolvedRef::Form::Role,
                      .spec = &spec,
                      .subject = subject,
                      .first = *id & kByteMask,
                      .second = static_cast<int>(node.integer("index", 0))};
}

std::optional<ResolvedRef> Compiler::resolve_item(const RefSpec& spec, int subject, const json::Object& node)
{
   const std::string* item = node.text("arg");

   if (item == nullptr || node.contains("index"))
   {
      refuse_argument(node, "needs an item name");
      return std::nullopt;
   }

   return ResolvedRef{.form = ResolvedRef::Form::ItemQuery,
                      .spec = &spec,
                      .subject = subject,
                      .first = lookup("items", *item, node, "item", kMaxId16)};
}

std::optional<ResolvedRef> Compiler::resolve_has(const RefSpec& spec, int subject, const json::Object& node)
{
   const std::string* name = node.text("arg");

   if (name == nullptr)
   {
      refuse_argument(node, "needs a name");
      return std::nullopt;
   }

   std::string kind = spec.has;
   std::string list = spec.argument;

   if (spec.has == kAnything)
   {
      auto is_known = [&](const auto& one) { return catalog_.find(one.second, *name).has_value(); };
      auto found = std::ranges::find_if(has_lists(), is_known);

      if (found == has_lists().end())
      {
         error("unknown-id", &node, {{"what", "volatile, tag or status"}, {"name", *name}});
         return std::nullopt;
      }

      kind = found->first;
      list = found->second;
   }

   return ResolvedRef{.form = ResolvedRef::Form::Has,
                      .spec = &spec,
                      .subject = subject,
                      .first = index_of(has_kinds(), kind),
                      .second = lookup(list, *name, node, spaced(kind), kMaxId8)};
}

void Compiler::refuse_argument(const json::Object& node, const std::string& need)
{
   error("ref-arg", &node, {{"ref", node.get("ref")}, {"need", need}});
}

int Compiler::argument_of(const RefSpec& spec, const json::Object& node)
{
   const json::Value& given = node.get("arg");
   const std::string& list = spec.argument;

   if (node.contains("index"))
   {
      refuse_argument(node, "takes one argument");
   }

   if (list.empty() || given.is_null())
   {
      if (!list.empty() || !given.is_null())
      {
         refuse_argument(node, list.empty() ? "takes no argument" : message("needs an argument (", list, ")"));
      }

      return 0;
   }

   if (list == kIndexArgument)
   {
      std::optional<Wide> number = number_in(given);

      if (number && *number >= 0 && *number < kMaxActionArguments)
      {
         return static_cast<int>(*number);
      }

      refuse_argument(node, message("takes a slot number 0-", kMaxActionArguments - 1));
      return 0;
   }

   if (given.text() == nullptr)
   {
      refuse_argument(node, message("takes a name (", list, ")"));
      return 0;
   }

   const std::string& name = *given.text();

   if (list == kCombineItems)
   {
      return item_slot(name, node);
   }

   if (list == "counters")
   {
      return volatile_slot(catalog_.counters(), "counter", name, node);
   }

   if (list == "words")
   {
      return volatile_slot(catalog_.words(), "word", name, node);
   }

   return lookup(list, name, node, one_of_list(list), kMaxId8);
}

int Compiler::volatile_slot(const OrderedMap<int>& slots, const std::string& what, const std::string& name,
                            const json::Object& node)
{
   if (const int* slot = slots.find(name))
   {
      return *slot;
   }

   lookup("volatiles", name, node, "volatile", kMaxId8);

   if (catalog_.find("volatiles", name))
   {
      refuse_argument(node, message("needs a volatile with a ", what, " (", json::repr(name), " has none)"));
   }

   return 0;
}

void Compiler::read(const ResolvedRef& found)
{
   switch (found.form)
   {
   case ResolvedRef::Form::Has:
      code().emit("Has", {found.first, found.subject, found.second});
      break;

   case ResolvedRef::Form::Role:
      code().emit("RoleGet", {found.subject, found.first, found.second});
      break;

   case ResolvedRef::Form::ItemQuery:
      code().push(found.first);
      code().emit("TransformsWith", {found.subject});
      break;

   case ResolvedRef::Form::Get:
      code().emit("Get", {index_of(ref_names(), found.spec->name), found.subject, found.first});
      break;
   }
}

} // namespace jasper::effects
