/// @file
/// See battle_terms.h.
#include "compilers/battle_terms.h"

#include <algorithm>
#include <array>
#include <map>

#include "errors.h"
#include "game_text/code_page.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::battle_terms
{

namespace
{

constexpr const char* kEnglish = "english";
constexpr const char* kSame = "same";

/// The engine's word for each concept.
const std::vector<std::pair<std::string, std::string>> kConcepts = {
   {"party", "Party"}, {"presenter", "Presenter"}, {"creature", "Creature"}, {"species", "Species"},
   {"move", "Move"}, {"type", "Type"}, {"category", "Category"}, {"trait", "Trait"}, {"passive", "Passive"},
   {"item", "Held item"}, {"status", "Status"}, {"weather", "Weather"}, {"format", "Format"}, {"stat", "Stat"},
   {"level", "Level"}, {"exp", "EXP"}, {"reward", "Reward"}, {"growth", "Growth"}, {"genes", "Genes"},
   {"training", "Training"}, {"awaken", "Awakening"},
};

/// Words whose plural is not regular.
const std::map<std::string, std::string> kIrregular = {
   {"species", "species"}, {"series", "series"}, {"genes", "genes"}, {"training", "training"},
   {"weather", "weather"}, {"money", "money"}, {"data", "data"}, {"info", "info"}, {"fish", "fish"},
   {"sheep", "sheep"}, {"deer", "deer"}, {"child", "children"}, {"person", "people"}, {"man", "men"},
   {"woman", "women"}, {"mouse", "mice"}, {"goose", "geese"}, {"foot", "feet"}, {"tooth", "teeth"},
};

/// Endings that take "es".
constexpr std::array<std::string_view, 5> kEsEndings = {"s", "x", "z", "ch", "sh"};
constexpr std::string_view kVowels = "aeiou";

/// The place of the letter before the last one, from the end.
constexpr size_t kBeforeEnd = 2;

/// The fewest capitals that are an abbreviation, which has no plural of its own.
constexpr size_t kAbbreviation = 2;

bool is_capital(char c)
{
   return c >= 'A' && c <= 'Z';
}

bool is_small(char c)
{
   return c >= 'a' && c <= 'z';
}

/// The plain letters small; no other letter counts for a plural.
std::string small(std::string text)
{
   std::ranges::transform(text, text.begin(), [](char c)
   {
      return is_capital(c) ? static_cast<char>(c - 'A' + 'a') : c;
   });
   return text;
}

/// Whether a word is an abbreviation such as "EXP".
bool is_abbreviation(const std::string& word)
{
   bool has_letter = std::ranges::any_of(word, [](char c) { return is_capital(c) || static_cast<signed char>(c) < 0; });
   return character_count(word) >= kAbbreviation && has_letter && std::ranges::none_of(word, is_small) &&
          capitals(word) == word;
}

} // namespace

const std::vector<std::string>& plural_rules()
{
   static const std::vector<std::string> rules = {kEnglish, kSame};
   return rules;
}

std::string plural_of(const std::string& word, std::string_view rule)
{
   if (rule != kEnglish || word.empty())
   {
      return word;
   }

   size_t cut = word.rfind(' ');
   cut = cut == std::string::npos ? 0 : cut + 1;
   std::string head = word.substr(0, cut);
   std::string last = word.substr(cut);

   if (is_abbreviation(last))
   {
      return word;
   }

   std::string lower = small(last);

   if (auto found = kIrregular.find(lower); found != kIrregular.end())
   {
      std::string many = found->second;

      if (is_capital(last.front()))
      {
         many.front() = static_cast<char>(many.front() - 'a' + 'A');
      }

      return head + many;
   }

   if (lower.size() > 1 && lower.ends_with('y') &&
       kVowels.find(lower[lower.size() - kBeforeEnd]) == std::string_view::npos)
   {
      last.pop_back();
      return head + last + "ies";
   }

   bool takes_es = std::ranges::any_of(kEsEndings, [&](std::string_view ending) { return lower.ends_with(ending); });
   return head + last + (takes_es ? "es" : "s");
}

const Terms& standard()
{
   static const Terms terms = []
   {
      Terms made;
      std::ranges::transform(kConcepts, std::back_inserter(made), [](const auto& entry)
      {
         return std::pair(entry.first, Term{entry.second, plural_of(entry.second, kEnglish)});
      });
      return made;
   }();
   return terms;
}

Terms shown(const json::Object& battle)
{
   Terms terms = standard();
   const json::Object* given = battle.child(kSection);

   if (given == nullptr)
   {
      return terms;
   }

   std::string rule = given->text_or(kPluralKey, kEnglish);

   for (auto& [name, term] : terms)
   {
      const json::Value& value = given->get(name);
      const std::string* one = value.object() != nullptr ? value.object()->text(kOneForm) : value.text();

      if (one == nullptr)
      {
         continue;
      }

      const json::Value* many = value.object() != nullptr ? value.object()->find(kManyForm) : nullptr;

      if (many == nullptr)
      {
         term = {*one, plural_of(*one, rule.empty() ? kEnglish : rule)};
      }
      else if (many->text() != nullptr)
      {
         term = {*one, *many->text()};
      }
   }

   return terms;
}

Terms compile(const json::Value& section, const std::string& where)
{
   const json::Object* given = section.object();

   if (given == nullptr)
   {
      throw ManifestError(message(where, ": must map concepts to words"));
   }

   std::vector<std::string> concepts;
   std::ranges::transform(kConcepts, std::back_inserter(concepts), [](const auto& entry) { return entry.first; });
   std::vector<std::string> unknown;

   for (const std::string& key : given->keys())
   {
      if (key != kPluralKey && !contains(concepts, key))
      {
         unknown.push_back(key);
      }
   }

   if (!unknown.empty())
   {
      std::ranges::sort(unknown);
      throw ManifestError(message(where, ": unknown concept(s) ", join(unknown, ", "), " (concepts: ",
                                  join(concepts, ", "), ")"));
   }

   json::Value rule = given->get(kPluralKey, kEnglish);

   if (rule.text() == nullptr || !contains(plural_rules(), *rule.text()))
   {
      throw ManifestError(message(where, ".", kPluralKey, ": one of ", join(plural_rules(), ", ")));
   }

   Terms terms;

   for (const auto& [name, term] : standard())
   {
      const json::Value* value = given->find(name);
      std::string at = message(where, ".", name);

      if (value == nullptr)
      {
         terms.emplace_back(name, term);
         continue;
      }

      json::Object forms = value->text() != nullptr ? json::Object({{kOneForm, *value}})
                         : value->object() != nullptr ? *value->object() : json::Object();
      bool is_known = std::ranges::all_of(forms, [](const auto& entry)
      {
         return entry.first == kOneForm || entry.first == kManyForm;
      });

      if (!forms.contains(kOneForm) || !is_known)
      {
         throw ManifestError(message(at, ": a word, or {\"one\": word, \"many\": words}"));
      }

      const json::Value& one = forms.get(kOneForm);
      json::Value many = forms.get(kManyForm, one.text() != nullptr ? json::Value(plural_of(*one.text(), *rule.text()))
                                                                    : one);

      for (const auto& [form, word] :
           {std::pair(kOneForm, &one), std::pair(kManyForm, static_cast<const json::Value*>(&many))})
      {
         size_t length = word->text() != nullptr ? character_count(*word->text()) : 0;

         if (length == 0 || length > kLongest)
         {
            throw ManifestError(message(at, ".", form, ": 1-", kLongest, " characters"));
         }
      }

      terms.emplace_back(name, Term{*one.text(), *many.text()});
   }

   return terms;
}

} // namespace jasper::battle_terms
