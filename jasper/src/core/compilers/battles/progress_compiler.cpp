/// @file
/// See progress_compiler.h.
#include "compilers/battles/progress_compiler.h"

#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/rulesets/ruleset_compiler.h"

namespace jasper::battles::progress_compiler
{

namespace
{

constexpr const char* kOwnerId = "owner_id";
constexpr const char* kRule = "must be one of";

const Keys kLearnKeys = {"on_full", "default_moves"};
const Keys kExperienceKeys = {"share", "receivers", "outsider"};

void require(const json::Object& given, const char* key, const std::vector<std::string>& names,
             const std::string& place)
{
   if (!given.contains(key))
   {
      refuse(place, ".", key, ": required (one of ", join(names, ", "), "; no default)");
   }
}

json::Object section(const json::Value& value, const Keys& keys, const std::string& place)
{
   return value.is_null() ? json::Object() : check_keys(value, keys, place);
}

} // namespace

const std::vector<std::string>& learn_on_full()
{
   static const std::vector<std::string> kNames = {"skip", "request", "replace_oldest"};
   return kNames;
}

const std::vector<std::string>& default_move_rules()
{
   static const std::vector<std::string> kNames = {"last_n_by_level", "first_n"};
   return kNames;
}

const std::vector<std::string>& exp_shares()
{
   static const std::vector<std::string> kNames = {"faced", "active", "party"};
   return kNames;
}

const std::vector<std::string>& exp_receivers()
{
   static const std::vector<std::string> kNames = {"human_side", "opposing_sides"};
   return kNames;
}

const std::vector<std::string>& exp_outsiders()
{
   static const std::vector<std::string> kNames = {"never", kOwnerId};
   return kNames;
}

std::vector<std::string> growth_names(const json::Value& value, const std::string& where)
{
   if (value.object() == nullptr || value.object()->empty())
   {
      refuse(where, ": growth must map names to expressions");
   }

   return value.object()->keys();
}

std::vector<std::vector<int64_t>> compile_growth(const json::Object& growth, const Ruleset& ruleset, int level_max,
                                                 const std::string& where)
{
   return mapped(growth, [&](const json::Object::Entry& curve)
   {
      return ruleset_compiler::growth_table(curve.second, ruleset.constants, level_max,
                                            where + ": growth." + curve.first, kMaxExperience);
   });
}

LearnInfo compile_learn(const json::Value& value, const std::string& where)
{
   std::string place = where + ": learn";
   json::Object given = section(value, kLearnKeys, place);
   require(given, "default_moves", default_move_rules(), place);
   int on_full = choice(given.get("on_full", learn_on_full().front()), learn_on_full(), place + ".on_full", kRule);
   return {on_full, choice(given.get("default_moves"), default_move_rules(), place + ".default_moves", kRule)};
}

ExperienceInfo compile_experience(const json::Value& value, const RecordLayout& layout, const std::string& where)
{
   std::string place = where + ": exp_policy";
   json::Object given = section(value, kExperienceKeys, place);
   require(given, "share", exp_shares(), place);
   ExperienceInfo found;
   found.share = choice(given.get("share"), exp_shares(), place + ".share", kRule);
   found.receivers = choice(given.get("receivers", exp_receivers().front()), exp_receivers(), place + ".receivers",
                            kRule);
   found.outsider = choice(given.get("outsider", exp_outsiders().front()), exp_outsiders(), place + ".outsider",
                           kRule);

   if (at(exp_outsiders(), found.outsider) == kOwnerId && !layout.find(kOwnerId))
   {
      refuse(place, ".outsider: \"owner_id\" compares the owner_id role, which the layout does not hold");
   }

   return found;
}

} // namespace jasper::battles::progress_compiler
