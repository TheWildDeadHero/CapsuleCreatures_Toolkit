/// @file
/// See terms.h.
#include "battles/structure/terms.h"

#include <map>

#include "battles/battle_kinds.h"
#include "battles/entry_tools.h"
#include "compilers/battle_terms.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::terms
{

namespace
{

constexpr const char* kOne = "one";
constexpr const char* kMany = "many";

json::Object given(const BattleProject& project)
{
   const json::Object* found = project.data_of(kKey).child(kKey);
   return found != nullptr ? *found : json::Object();
}

json::Object& live(const BattleProject& project)
{
   return project.live(kKey).child_or_new(kKey);
}

[[noreturn]] void refuse_unknown(const std::string& concept_name)
{
   deny("unknown concept ", json::repr(concept_name), " (concepts: ", join(usual().names(), ", "), ")");
}

} // namespace

const OrderedMap<TermWords>& usual()
{
   static const OrderedMap<TermWords> kUsual = []
   {
      OrderedMap<TermWords> made;

      for (const auto& [name, words] : battle_terms::standard())
      {
         made.add(name, words);
      }

      return made;
   }();
   return kUsual;
}

bool is_own(const BattleProject& project, const std::string& concept_name)
{
   return given(project).contains(concept_name);
}

OrderedMap<TermWords> all(const BattleProject& project)
{
   OrderedMap<TermWords> found = usual();

   for (const auto& [name, value] : given(project))
   {
      const json::Object* pair = value.object();
      const std::string* one = pair != nullptr ? pair->text(kOne) : value.text();

      if (!usual().contains(name) || one == nullptr)
      {
         continue;
      }

      if (pair == nullptr || !pair->contains(kMany))
      {
         found.set(name, {.one = *one, .many = plural_of(project, *one)});
      }
      else if (const std::string* many = pair->text(kMany))
      {
         found.set(name, {.one = *one, .many = *many});
      }
   }

   return found;
}

std::string word(const BattleProject& project, const std::string& concept_name, bool many)
{
   if (!usual().contains(concept_name))
   {
      refuse_unknown(concept_name);
   }

   TermWords words = all(project).at(concept_name);
   return many ? words.many : words.one;
}

std::string kind_word(const BattleProject& project, const std::string& kind, bool many)
{
   static const std::map<std::string, std::string> kConcepts = {
      {battle_kinds::kTypes, "type"}, {battle_kinds::kCategories, "category"}, {battle_kinds::kMoves, "move"},
      {battle_kinds::kSpecies, "species"}, {battle_kinds::kParties, "party"}, {battle_kinds::kPresenters, "presenter"},
      {battle_kinds::kPassives, "passive"}, {battle_kinds::kItems, "item"}, {battle_kinds::kStatuses, "status"},
      {battle_kinds::kWeathers, "weather"}, {battle_kinds::kTraits, "trait"}, {battle_kinds::kFormats, "format"},
   };
   return word(project, kConcepts.at(kind), many);
}

std::string plural_of(const BattleProject& project, const std::string& one)
{
   return battle_terms::plural_of(one, rule(project).value_or(battle_terms::plural_rules()[0]));
}

std::optional<std::string> rule(const BattleProject& project)
{
   json::Object terms = given(project);
   const std::string* found = terms.text(battle_terms::kPluralKey);
   return found != nullptr ? std::optional(*found) : std::nullopt;
}

void set_rule(const BattleProject& project, const std::optional<std::string>& rule)
{
   const std::vector<std::string>& rules = battle_terms::plural_rules();

   if (rule && !contains(rules, *rule))
   {
      deny("plural rules: ", join(rules, ", "), "; got ", json::repr(*rule));
   }

   put(live(project), battle_terms::kPluralKey, rule);
}

void set(const BattleProject& project, const std::string& concept_name, const std::optional<std::string>& one,
         const std::optional<std::string>& many)
{
   if (!usual().contains(concept_name))
   {
      refuse_unknown(concept_name);
   }

   if (one && !is_filled(*one))
   {
      deny("a term can't be empty");
   }

   json::Value words;

   if (one && many)
   {
      words = json::Object{{kOne, trimmed(*one)}, {kMany, trimmed(*many)}};
   }
   else if (one)
   {
      words = trimmed(*one);
   }

   put(live(project), concept_name, std::move(words));
}

} // namespace jasper::battle_edits::terms
