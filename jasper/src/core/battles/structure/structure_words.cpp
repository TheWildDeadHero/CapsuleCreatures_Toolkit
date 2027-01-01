/// @file
/// See structure_words.h.
#include "battles/structure/structure_words.h"

#include <algorithm>

#include "battles/structure/calls.h"
#include "battles/structure/combine_words.h"
#include "battles/follower.h"
#include "battles/structure/nurseries.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/field_compiler.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/when_scope.h"
#include "text.h"

namespace jasper::battle_edits::structure_words
{

namespace
{

constexpr const char* kScript = "script";
constexpr const char* kRequires = "requires";

bool is_letter(char c)
{
   return (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || c == '_';
}

bool is_digit(char c)
{
   return c >= '0' && c <= '9';
}

bool is_word_part(char c)
{
   return is_letter(c) || is_digit(c) || c == '.';
}

/// Whether letters, digits and points are a name: it starts with a letter and has something after each point.
bool is_name(const std::string& run)
{
   return is_letter(run[0]) && run.back() != '.' && run.find("..") == std::string::npos;
}

/// Words that each become the one at the same place, or stay when there are no new ones.
std::vector<std::string> follow_words(const LiveData& data, const std::vector<std::string>& old,
                                      const std::optional<std::vector<std::string>>& now)
{
   return follow(data, [&](const std::string& word) -> std::optional<std::string>
   {
      int place = index_of(old, word);
      return place < 0 ? std::nullopt : std::optional(at(now ? *now : old, place));
   }, now.has_value());
}

template <typename Words>
std::vector<std::string> follow_entry(const LiveData& data, const std::string& old, const NewName& name,
                                      const Words& words)
{
   return follow_words(data, words(old), name ? std::optional(words(*name)) : std::nullopt);
}

/// The new word for a whole word of a text, where `RECORD.rest` is a creature's own `rest`.
std::optional<std::string> renamed_in(const WordHolder& one, const std::string& whole, const Renaming& renamed)
{
   auto [record, rest] = split_once(whole, '.');

   if (!one.records.contains(record) || whole.find('.') == std::string::npos)
   {
      return renamed(whole);
   }

   std::optional<std::string> now = rest.find('.') != std::string::npos ? renamed(rest) : std::nullopt;
   return now ? std::optional(record + "." + *now) : std::nullopt;
}

} // namespace

std::vector<WordHolder> holders(const LiveData& data)
{
   std::vector<WordHolder> found;
   json::Object* lead = data.child(battles::field_compiler::kLead);

   for (const char* key : {"when", battles::field_compiler::kHookWhen})
   {
      if (lead != nullptr && lead->text(key) != nullptr)
      {
         found.push_back({.holder = lead, .key = key, .label = message(battles::field_compiler::kLead, ".", key)});
      }
   }

   std::vector<json::Object*> actions = data.objects(battles::field_compiler::kActions);

   for (size_t i = 0; i < actions.size(); i++)
   {
      if (actions[i]->text(kRequires) != nullptr)
      {
         found.push_back({.holder = actions[i], .key = kRequires,
                          .label = message(battles::field_compiler::kActions, "[", i, "] ",
                                           battles::shown(actions[i]->get(kName)), ": ", kRequires)});
      }
   }

   for (json::Object* method : data.objects(battles::CombineCompiler::kKey))
   {
      append(found, combine_words::conditions(*method));
      append(found, combine_words::expressions(*method));
   }

   append(found, nurseries::expressions(data));
   append(found, calls::expressions(data));
   return found;
}

std::string with_words(const std::string& text, const std::function<std::string(const std::string&)>& change)
{
   std::string made;

   for (size_t i = 0; i < text.size();)
   {
      size_t end = i;

      while (end < text.size() && is_word_part(text[end]))
      {
         end++;
      }

      if (end == i)
      {
         made += text[i++];
         continue;
      }

      std::string run = text.substr(i, end - i);
      made += is_name(run) ? change(run) : run;
      i = end;
   }

   return made;
}

std::vector<std::string> follow(const LiveData& data, const Renaming& renamed, bool writes)
{
   std::vector<std::string> found;

   for (const WordHolder& one : holders(data))
   {
      bool is_found = false;
      std::string text = *one.holder->text(one.key);
      std::string changed = with_words(text, [&](const std::string& word)
      {
         std::optional<std::string> now = renamed_in(one, word, renamed);
         is_found = is_found || now.has_value();
         return now.value_or(word);
      });

      if (is_found)
      {
         found.push_back(one.label);

         if (writes && changed != text)
         {
            one.holder->set(one.key, changed);
         }
      }
   }

   return found;
}

std::vector<std::string> follow_move(const LiveData& data, const std::string& old, const NewName& name)
{
   return follow_entry(data, old, name, [](const std::string& move)
   {
      return std::vector<std::string>{battles::field_compiler::move_word(move)};
   });
}

std::vector<std::string> follow_passive(const LiveData& data, const std::string& old, const NewName& name)
{
   return follow_entry(data, old, name, [](const std::string& passive)
   {
      return std::vector<std::string>{battles::field_compiler::passive_word(passive)};
   });
}

std::vector<std::string> item_words(const std::string& name)
{
   std::string word = lowered(battles::ident(name));
   return {word, std::string(battles::WhenScope::kItem) + "." + word};
}

std::vector<std::string> follow_item(const LiveData& data, const std::string& old, const NewName& name)
{
   return follow_entry(data, old, name, item_words);
}

std::vector<std::string> role_words(const std::string& name)
{
   return {name, name + "_hi", name + "_lo"};
}

std::vector<std::string> follow_role(const LiveData& data, const std::string& old, const NewName& name)
{
   std::vector<std::string> words = role_words(old);
   std::vector<std::string> now = role_words(name.value_or(old));

   return follow(data, [&](const std::string& whole) -> std::optional<std::string>
   {
      // An element of the role: ROLE.NUMBER
      auto [role, element] = split_once(whole, '.');

      if (role == old && !element.empty() && std::ranges::all_of(element, is_digit))
      {
         return name.value_or(old) + "." + element;
      }

      int place = index_of(words, whole);
      return place < 0 ? std::nullopt : std::optional(at(now, place));
   }, name.has_value());
}

std::vector<std::string> follow_species_field(const LiveData& data, const std::string& old, const NewName& name)
{
   return follow_entry(data, old, name, [](const std::string& field)
   {
      return std::vector<std::string>{battles::kSpeciesPrefix + field};
   });
}

std::vector<std::string> follow_stat(const LiveData& data, const std::string& old, const NewName& name)
{
   return follow_entry(data, old, name, [](const std::string& stat)
   {
      std::vector<std::string> words = {battles::WhenScope::kStatPrefix + stat};

      for (const std::string& role : battles::RecordLayout::per_stat_roles())
      {
         words.push_back(role + "." + stat);
      }

      return words;
   });
}

std::vector<std::string> follow_game_name(const LiveData& data, const std::string& kind, const std::string& old,
                                          const NewName& name)
{
   return follow_entry(data, old, name, [&](const std::string& one)
   {
      return std::vector<std::string>{kind + "." + one};
   });
}

std::vector<std::string> follow_script(const LiveData& data, const std::string& old, const NewName& name)
{
   Follower follower(old, name);

   for (const char* key : {battles::field_compiler::kActions, battles::field_compiler::kSteps})
   {
      std::vector<json::Object*> entries = data.objects(key);

      for (size_t i = 0; i < entries.size(); i++)
      {
         follower.follow(entries[i], kScript, message(key, "[", i, "] ", battles::shown(entries[i]->get(kName)), ": ",
                                                      kScript));
      }
   }

   append(follower.found, nurseries::follow_script(data, old, name));
   append(follower.found, calls::follow_script(data, old, name));
   return follower.found;
}

} // namespace jasper::battle_edits::structure_words
