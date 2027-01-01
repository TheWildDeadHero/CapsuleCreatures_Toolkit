/// @file
/// See bestiary_values.h.
#include "compilers/bestiaries/bestiary_values.h"

#include <algorithm>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "compilers/manifests.h"
#include "json/json_text.h"

namespace jasper::bestiaries
{

using manifests::place_in;

ValueReader::ValueReader(const Species* battle, const std::vector<Area>& areas, const CodePage& page)
   : battle_(battle), areas_(mapped(areas, &Area::name)), page_(page)
{
}

int ValueReader::species(const json::Value& name, const std::string& where) const
{
   if (battle_ == nullptr)
   {
      refuse(where, ": names a species, but the project names no battle manifest (\"battle\")");
   }

   return battle_->number_of(name, where);
}

json::Value ValueReader::read(const Parameter& parameter, const json::Value& value, const std::string& where) const
{
   if (!parameter.is_list)
   {
      return parameter.kind == kText ? text(parameter, value, where) : json::Value(item(parameter, value, where));
   }

   const json::Array* given = value.array();

   if (given == nullptr || count_of(*given) > parameter.most_items)
   {
      refuse(where, ": a list of up to ", parameter.most_items, " values");
   }

   json::Array made;

   for (size_t i = 0; i < given->size(); i++)
   {
      made.add(item(parameter, (*given)[i], message(where, "[", i, "]")));
   }

   return made;
}

json::Value ValueReader::default_of(const Parameter& parameter, const std::string& where) const
{
   if (!parameter.given_default.is_null())
   {
      return read(parameter, parameter.given_default, where + " default");
   }

   if (parameter.is_list)
   {
      return json::Array();
   }

   if (parameter.kind == kText)
   {
      return text(parameter, "", where + " default");
   }

   if (parameter.kind == kSpecies || parameter.kind == kArea)
   {
      return kNoValue;
   }

   return parameter.kind == kNumber ? std::clamp<int64_t>(0, parameter.lowest, parameter.highest) : int64_t{0};
}

HabitatOverride ValueReader::read_override(const json::Value& value, const std::string& where) const
{
   const json::Object& given = check_keys(value, "override", where);
   std::vector<int> added = named_areas(given, kAdd, where);
   std::vector<int> removed = named_areas(given, kRemove, where);

   if (std::ranges::find_first_of(added, removed) != added.end())
   {
      refuse(where, ": an area is both added and removed");
   }

   json::Value is_hidden = given.get(kHidden, false);

   if (is_hidden.flag() == nullptr)
   {
      refuse(where, " hidden: true or false");
   }

   return {std::move(added), std::move(removed), *is_hidden.flag()};
}

std::vector<int> ValueReader::named_areas(const json::Object& given, const std::string& key,
                                          const std::string& where) const
{
   json::Value names = given.get(key, json::Array());

   if (names.array() == nullptr)
   {
      refuse(where, " ", key, ": a list of area names");
   }

   return mapped(*names.array(), [&](const json::Value& name) { return area(name, message(where, " ", key)); });
}

int ValueReader::area(const json::Value& name, const std::string& where) const
{
   int place = place_in(areas_, name);

   if (place < 0)
   {
      refuse(where, ": unknown area ", json::repr(name), " (", listed(areas_), ")");
   }

   return place;
}

int64_t ValueReader::item(const Parameter& parameter, const json::Value& value, const std::string& where) const
{
   if (parameter.kind == kNumber)
   {
      return integer(value, parameter.lowest, parameter.highest, where);
   }

   if (parameter.kind == kChoice)
   {
      int choice = place_in(parameter.choices, value);

      if (choice < 0)
      {
         refuse(where, ": unknown choice ", json::repr(value), " (", join(parameter.choices, ", "), ")");
      }

      return choice;
   }

   if (parameter.kind == kFlags)
   {
      return mask(parameter, value, where);
   }

   return parameter.kind == kSpecies ? species(value, where) : area(value, where);
}

int64_t ValueReader::mask(const Parameter& parameter, const json::Value& value, const std::string& where)
{
   const json::Array* names = value.array();
   std::set<std::string> different;

   for (size_t i = 0; names != nullptr && i < names->size(); i++)
   {
      different.insert(json::words((*names)[i]));
   }

   if (names == nullptr || different.size() != names->size())
   {
      refuse(where, ": a list of flag names, each once");
   }

   int64_t made = 0;

   for (const json::Value& name : *names)
   {
      int flag = place_in(parameter.flags, name);

      if (flag < 0)
      {
         refuse(where, ": unknown flag ", json::repr(name), " (", join(parameter.flags, ", "), ")");
      }

      made |= int64_t{1} << flag;
   }

   return made;
}

json::Value ValueReader::text(const Parameter& parameter, const json::Value& value, const std::string& where) const
{
   if (value.text() == nullptr)
   {
      refuse(where, ": expected a text");
   }

   CodePage::Codes codes = page_.encode(value, where, std::nullopt);
   int characters = count_of(codes) - 1;

   if (characters > parameter.most_characters)
   {
      refuse(where, ": ", characters, " characters; at most ", parameter.most_characters);
   }

   return json::Array(mapped(codes, [](int code) { return json::Value(code); }));
}

} // namespace jasper::bestiaries
