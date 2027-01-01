/// @file
/// See named_list.h.
#include "battles/structure/named_list.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "battles/structure/guarded.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits
{

std::vector<const json::Object*> NamedList::all(const BattleProject& project) const
{
   return kept(project.data_of(key).objects(key), [](const json::Object* one) { return has_name(*one); });
}

std::vector<std::string> NamedList::names(const BattleProject& project) const
{
   return battle_edits::names(project.data_of(key), key);
}

const json::Object& NamedList::entry(const BattleProject& project, const std::string& name) const
{
   const json::Object* found = named(project.data_of(key), key, name);

   if (found == nullptr)
   {
      std::string short_noun = noun == "combination method" ? "method" : noun;
      deny("no ", noun, " ", json::repr(name), " (", short_noun, "s: ", or_none(names(project)), ")");
   }

   return *found;
}

json::Object& NamedList::edit_entry(const BattleProject& project, const std::string& name) const
{
   entry(project, name);   // Refuses an unknown one.
   return *edit_named(project.live(key), key, name);
}

std::string NamedList::check_name(const BattleProject& project, const std::string& name,
                                  const std::optional<std::string>& current) const
{
   std::string given = trimmed(name);

   if (given.empty())
   {
      deny("a ", noun, " needs a name");
   }

   if (given != current && contains(names(project), given))
   {
      deny("there is already a ", noun, " ", json::repr(given));
   }

   return given;
}

void NamedList::check_room(const BattleProject& project) const
{
   if (count_of(all(project)) >= most)
   {
      deny("at most ", most, " ", noun, "s");
   }
}

void NamedList::change(const BattleProject& project, const std::function<void()>& change) const
{
   guarded(project, change, check ? SectionCheck([&] { check(project); }) : SectionCheck());
}

void NamedList::change_entry(const BattleProject& project, const std::string& name,
                             const std::function<void(json::Object&)>& change) const
{
   this->change(project, [&] { change(edit_entry(project, name)); });
}

void NamedList::insert(const BattleProject& project, const json::Object& entry, std::optional<int> at) const
{
   change(project, [&] { insert_entry(live(project), entry, at); });
}

void NamedList::remove(const BattleProject& project, const std::string& name) const
{
   entry(project, name);
   change(project, [&]
   {
      json::Array& list = live(project);
      list.remove_at(static_cast<size_t>(place_of_named(list, name)));
   });
}

void NamedList::move(const BattleProject& project, const std::string& name, int by) const
{
   std::vector<std::string> all = names(project);
   int from = index_of(all, name);

   if (from < 0)
   {
      deny("no ", noun, " ", json::repr(name));
   }

   if (from + by >= 0 && from + by < count_of(all))
   {
      change(project, [&]
      {
         json::Array& list = live(project);
         move_entry(list, place_of_named(list, name), by);
      });
   }
}

void NamedList::set(const BattleProject& project, const std::string& name, const std::string& part,
                    const json::Value& value, const json::Value& usual) const
{
   entry(project, name);
   change_entry(project, name, [&](json::Object& one) { put(one, part, value == usual ? json::Value() : value); });
}

void NamedList::set_label(const BattleProject& project, const std::string& name, const std::string& label,
                          int longest) const
{
   std::string given = trimmed(label);

   if (static_cast<int>(character_count(given)) > longest)
   {
      deny("a label is at most ", longest, " letters");
   }

   set(project, name, kLabel, given.empty() ? name : given, name);
}

json::Array& NamedList::live(const BattleProject& project) const
{
   return project.live(key).array_or_new(key);
}

std::string or_none(const std::vector<std::string>& names)
{
   return battles::listed(names);
}

namespace asked
{

std::string choice(const std::optional<std::string>& value, const std::vector<std::string>& choices,
                   const std::string& what, const std::string& none)
{
   if (!value || !contains(choices, *value))
   {
      deny(what, ": one of ", choices.empty() ? none : join(choices, ", "), " (got ", quoted(value), ")");
   }

   return *value;
}

json::Value expression(const std::optional<std::string>& text)
{
   std::string given = trimmed(text.value_or(""));
   return given.empty() ? json::Value() : number_or_name(given);
}

json::Value number_or_name(const std::string& text)
{
   constexpr int kDecimal = 10;
   bool is_number = !text.empty() && std::ranges::all_of(text, [](char letter)
   {
      return letter >= '0' && letter <= '9';
   });
   std::optional<int64_t> number = is_number ? whole_number(text, kDecimal) : std::nullopt;
   return number ? json::Value(*number) : json::Value(text);
}

std::vector<std::string> names(const std::string& text)
{
   return kept(mapped(split(text, ','), [](const std::string& part) { return trimmed(part); }),
               [](const std::string& part) { return !part.empty(); });
}

} // namespace asked

} // namespace jasper::battle_edits
