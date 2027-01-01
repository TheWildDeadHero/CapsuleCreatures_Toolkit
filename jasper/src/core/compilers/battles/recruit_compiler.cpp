/// @file
/// See recruit_compiler.h.
#include "compilers/battles/recruit_compiler.h"

#include <algorithm>

#include "collections.h"

namespace jasper::battles
{

Bounds RecruitInfo::bonus_range() const
{
   auto [low, high] = std::ranges::minmax(status_bonus);
   return {low, high};
}

namespace recruit_compiler
{

namespace
{

/// What a refused recruit says, with its number.
using Refusals = std::vector<std::pair<std::string, int>>;

constexpr const char* kBrokeFree = "broke_free";

const Keys kRecruitKeys = {"checks", "rate",      "status_bonus", "owned",      "refusal_consumes",
                           "keep",   "item_role", "messages",     "break_free", "allow_eggs"};

int rate_of(const json::Value& name, const std::vector<SpeciesField>& fields, const std::string& place)
{
   std::vector<std::string> names = mapped(fields, &SpeciesField::name);
   int index = position(names, name);

   if (!name.is_null() && index < 0)
   {
      refuse(place, ".rate: ", quote(name), " is not a species field (species_fields: ", listed(names), ")");
   }

   return name.is_null() ? kNone8 : index;
}

std::vector<int> bonus_of(const json::Value& value, const std::vector<std::string>& statuses, const std::string& place)
{
   std::string where = place + ".status_bonus";

   if (value.object() == nullptr)
   {
      refuse(where, ": an object of status name -> bonus");
   }

   const json::Object& given = *value.object();

   for (const std::string& key : given.keys())
   {
      if (key != kNoStatus && !contains(statuses, key))
      {
         refuse(where, ": ", quote(key), " is not a status (or ", quote(kNoStatus), ")");
      }
   }

   int none = integer(given.get(kNoStatus, 0), 0, kU8Max, where + ".none");
   std::vector<int> bonus = {none};

   for (const std::string& name : statuses)
   {
      bonus.push_back(integer(given.get(name, none), 0, kU8Max, where + "." + name));
   }

   return bonus;
}

std::vector<std::string> names_of(const json::Value& value, const std::vector<std::string>& allowed,
                                  const std::string& where)
{
   std::vector<std::string> names = value.array() != nullptr ? value.array()->texts() : std::vector<std::string>();

   if (value.array() == nullptr || names.size() != value.array()->size() || !without(names, allowed).empty() ||
       distinct(names).size() != names.size())
   {
      refuse(where, ": a list of ", join(allowed, ", "), " (each once)");
   }

   return names;
}

int role_of(const json::Value& name, const RecordLayout& layout, int item_count, const std::string& place)
{
   if (name.is_null())
   {
      return kNone8;
   }

   std::optional<RoleShape> shape = name.text() != nullptr ? layout.find(*name.text()) : std::nullopt;

   if (!shape)
   {
      refuse(place, ".item_role: ", quote(name), " is not a role the layout stores");
   }

   int64_t highest = layout.highest_value(*name.text());

   if (highest < item_count)
   {
      refuse(place, ".item_role: ", quote(name), " holds values up to ", highest, "; the items need ", item_count);
   }

   return shape->id;
}

} // namespace

const std::vector<std::string>& moments()
{
   static const std::vector<std::string> kMoments = {"check", "recruited", kBrokeFree, "refused",
                                                     "blocked", "no_room", "to_party", "to_storage"};
   return kMoments;
}

std::vector<std::string> message_moments()
{
   return without(moments(), {kBrokeFree});
}

const std::vector<std::string>& keeps()
{
   static const std::vector<std::string> kKeeps = {"hp", "status", "resources"};
   return kKeeps;
}

const std::vector<std::string>& owned()
{
   static const std::vector<std::string> kOwned = {"refuse", "allow"};
   return kOwned;
}

const std::vector<std::pair<std::string, int>>& refusals()
{
   static const Refusals kRefusals = {{"refused", 1}, {"blocked", 2}, {"no_room", 3}};
   return kRefusals;
}

std::optional<RecruitInfo> compile(const json::Value& value, const std::vector<std::string>& statuses,
                                   const std::vector<SpeciesField>& fields, const RecordLayout& layout,
                                   int item_count, const std::vector<std::string>& messages,
                                   const std::vector<std::string>& pipelines, const std::string& where)
{
   if (value.is_null())
   {
      return std::nullopt;
   }

   std::string place = message(where, ": ", kKey);
   const json::Object& given = check_keys(value, kRecruitKeys, place);

   if (!contains(pipelines, kPipeline))
   {
      refuse(place, ": the checks draw against the ruleset's ", kPipeline, " pipeline; the ruleset has none");
   }

   RecruitInfo found = {};
   found.checks = integer(given.get("checks"), 1, kMaxChecks, place + ".checks");
   found.rate_field = rate_of(given.get("rate"), fields, place);
   found.rate_range = {0, found.rate_field == kNone8 ? 0 : at(fields, found.rate_field).max()};
   found.status_bonus = bonus_of(given.get("status_bonus", json::Object()), statuses, place);
   found.flags = position(owned(), given.get("owned", owned()[0]));

   if (found.flags < 0)
   {
      refuse(place, ".owned: one of ", join(owned(), ", "));
   }

   std::vector<std::string> reasons = mapped(refusals(), [](const auto& one) { return one.first; });
   std::vector<std::string> consumes = names_of(given.get("refusal_consumes", json::Array()), reasons,
                                                place + ".refusal_consumes");

   for (const auto& [name, bit] : refusals())
   {
      found.flags |= contains(consumes, name) ? 1 << bit : 0;
   }

   for (const std::string& name : names_of(given.get("keep", json::Array::of(keeps())), keeps(), place + ".keep"))
   {
      found.keep |= 1 << index_of(keeps(), name);
   }

   found.item_role = role_of(given.get("item_role"), layout, item_count, place);
   std::vector<std::string> told = message_moments();
   std::string messages_place = place + ".messages";
   json::Value given_messages = given.get("messages", json::Object());
   Keys moments_told(told.begin(), told.end());
   const json::Object& own = check_keys(given_messages, moments_told, messages_place);

   for (const std::string& moment : moments())
   {
      found.messages.push_back(own.contains(moment)
                                  ? message_id(own.get(moment), messages, messages_place + "." + moment)
                                  : kNone8);

      if (own.contains(moment))
      {
         found.message_names.push_back(*own.text(moment));
      }
   }

   json::Value free = given.get("break_free", json::Array());
   json::Array steps = free.text() != nullptr ? json::Array{free} : json::Array();
   steps = free.array() != nullptr ? *free.array() : steps;

   if ((free.text() == nullptr && free.array() == nullptr) || steps.size() > kMaxChecks)
   {
      refuse(place, ".break_free: a message key or a list of at most ", kMaxChecks);
   }

   for (const json::Value& name : steps)
   {
      found.break_free.push_back(
         message_id(name, messages, message(place, ".break_free[", found.break_free.size(), "]")));
      found.message_names.push_back(*name.text());
   }

   return found;
}

MessageArguments message_arguments(const std::optional<RecruitInfo>& recruit)
{
   MessageArguments found;

   for (const std::string& name : recruit ? recruit->message_names : std::vector<std::string>())
   {
      found[name] = {"value"};
   }

   return found;
}

Lines write(const std::optional<RecruitInfo>& recruit)
{
   auto none = [](size_t count) { return names_joined(std::vector<int>(count, kNone8), hex_byte); };

   if (!recruit)
   {
      return {message("const RecruitData kRecruit = {nullptr, 0, 0xFF, 0, 0, 0xFF, 0, {", none(moments().size()),
                      "}, {", none(kMaxChecks), "}};")};
   }

   std::vector<int> free = recruit->break_free;
   free.resize(kMaxChecks, kNone8);
   return {
      "namespace",
      "{",
      message("const uint8_t kRecruitStatusBonus[] = {", numbers_joined(recruit->status_bonus), "};"),
      "} // namespace",
      message("const RecruitData kRecruit = {kRecruitStatusBonus, ", recruit->checks, ", ", recruit->rate_field, ", ",
              hex_byte(recruit->keep), ", ", recruit->flags, ", ", recruit->item_role, ", ", recruit->break_free.size(),
              ", {", numbers_joined(recruit->messages), "}, {", numbers_joined(free), "}};"),
      message("static_assert(", moments().size(), " == kRecruitMoments && ", kMaxChecks,
              " == kMaxBreakFreeMessages);"),
   };
}

int message_id(const json::Value& name, const std::vector<std::string>& messages, const std::string& where)
{
   int index = position(messages, name);

   if (index < 0)
   {
      refuse(where, ": ", quote(name), " is not one of the battle's messages");
   }

   return index;
}

} // namespace recruit_compiler

} // namespace jasper::battles
