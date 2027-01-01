/// @file
/// See entry_tools.h.
#include "battles/entry_tools.h"

#include <algorithm>
#include <utility>

namespace jasper::battle_edits
{

std::vector<std::string> names(const json::Object& data, std::string_view key)
{
   std::vector<std::string> found;

   for (const json::Object* one : data.objects(key))
   {
      if (const std::string* name = one->text(kName))
      {
         found.push_back(*name);
      }
   }

   return found;
}

const json::Object* named(const json::Object& data, std::string_view key, std::string_view name)
{
   const json::Array* list = data.array(key);
   int place = list != nullptr ? place_of_named(*list, name) : -1;
   return place >= 0 ? (*list)[static_cast<size_t>(place)].object() : nullptr;
}

std::vector<json::Object*> edit_objects(json::Object& data, std::string_view key)
{
   std::vector<json::Object*> found;
   json::Array* list = data.edit_array(key);

   for (size_t i = 0; list != nullptr && i < list->size(); i++)
   {
      if ((*list)[i].object() != nullptr)
      {
         found.push_back(list->edit(i).edit_object());
      }
   }

   return found;
}

json::Object* edit_named(json::Object& data, std::string_view key, std::string_view name)
{
   const json::Array* list = data.array(key);
   int place = list != nullptr ? place_of_named(*list, name) : -1;
   return place >= 0 ? edit_object_at(*data.edit_array(key), place) : nullptr;
}

int place_of_named(const json::Array& list, std::string_view name)
{
   for (size_t i = 0; i < list.size(); i++)
   {
      const json::Object* one = list[i].object();

      if (one != nullptr && one->get(kName).is(name))
      {
         return static_cast<int>(i);
      }
   }

   return -1;
}

bool has_name(const json::Object& entry)
{
   return entry.text(kName) != nullptr;
}

int64_t within(const json::Value& value, int64_t lowest, int64_t highest, const std::string& what)
{
   const int64_t* number = value.integer();

   if (number == nullptr || *number < lowest || *number > highest)
   {
      deny(what, ": a whole number from ", lowest, " to ", highest, " (got ", json::repr(value), ")");
   }

   return *number;
}

std::optional<std::pair<int64_t, int64_t>> pair_of(const json::Value& value)
{
   constexpr size_t kBoth = 2;
   const json::Array* list = value.array();

   if (list == nullptr || list->size() != kBoth || (*list)[0].integer() == nullptr || (*list)[1].integer() == nullptr)
   {
      return std::nullopt;
   }

   return std::pair(*(*list)[0].integer(), *(*list)[1].integer());
}

std::optional<std::string> text_in(const json::Object& entry, std::string_view key)
{
   const std::string* text = entry.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

bool is_filled(std::string_view text)
{
   return !trimmed(text).empty();
}

void put(json::Object& data, std::string_view key, json::Value value)
{
   if (value.is_null())
   {
      data.remove(key);
   }
   else
   {
      data.set(key, std::move(value));
   }
}

const std::string* note(const json::Object& entry, std::string_view key)
{
   const json::Object* notes = entry.child(kEditor);
   return notes != nullptr ? notes->text(key) : nullptr;
}

void set_note(json::Object& entry, std::string_view key, const std::optional<std::string>& value)
{
   json::Object notes = entry.child(kEditor) != nullptr ? *entry.child(kEditor) : json::Object();
   put(notes, key, value);
   put(entry, kEditor, notes.empty() ? json::Value() : json::Value(std::move(notes)));
}

void rename_key(json::Object& data, std::string_view old, std::string_view name)
{
   if (old != name && data.contains(old))
   {
      data.remove(name);
      data.rename(old, name);
   }
}

void put_first(json::Object& data, std::string_view key, json::Value value)
{
   json::Object made = {{std::string(key), std::move(value)}};

   for (const auto& [other, held] : data)
   {
      if (other != key)
      {
         made.set(other, held);
      }
   }

   data = std::move(made);
}

bool move_entry(json::Array& list, int from, int by)
{
   int to = from + by;
   int count = static_cast<int>(list.size());

   if (from < 0 || from >= count || to < 0 || to >= count)
   {
      return false;
   }

   std::swap(list.edit_all()[static_cast<size_t>(from)], list.edit_all()[static_cast<size_t>(to)]);
   return true;
}

void place_entry(json::Array& list, int from, int to)
{
   json::Value entry = list[static_cast<size_t>(from)];
   list.remove_at(static_cast<size_t>(from));
   insert_entry(list, std::move(entry), to);
}

int insert_entry(json::Array& list, json::Value entry, std::optional<int> at)
{
   int count = static_cast<int>(list.size());
   int place = std::clamp(at.value_or(count), 0, count);
   list.edit_all().insert(list.edit_all().begin() + place, std::move(entry));
   return place;
}

json::Object* edit_object_at(json::Array& list, int place)
{
   bool is_inside = place >= 0 && static_cast<size_t>(place) < list.size();
   return is_inside ? list.edit(static_cast<size_t>(place)).edit_object() : nullptr;
}

int place_of(const json::Array& list, const json::Value& value)
{
   auto found = std::find(list.begin(), list.end(), value);
   return found != list.end() ? static_cast<int>(found - list.begin()) : -1;
}

std::string users_text(const std::vector<std::string>& found)
{
   std::vector<std::string> shown = distinct(found);
   std::ranges::sort(shown);
   shown.resize(std::min(shown.size(), kShownUsers));
   return join(shown, ", ");
}

std::string quoted(const std::optional<std::string>& text)
{
   return json::repr(text ? json::Value(*text) : json::Value());
}

} // namespace jasper::battle_edits
