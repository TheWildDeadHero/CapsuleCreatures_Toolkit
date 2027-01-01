/// @file
/// See connector_schema.h.
#include "plugins/connector_schema.h"

#include <algorithm>

#include "collections.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kEveryItem = "*";
constexpr const char* kDefault = "default";
constexpr const char* kMinimum = "minimum";
constexpr const char* kMaximum = "maximum";
constexpr const char* kItem = "item";

using Lines = std::vector<std::string>;

bool is_whole(const json::Value& value)
{
   return value.integer() != nullptr || value.big() != nullptr;
}

double number_of(const json::Value& value)
{
   if (const int64_t* whole = value.integer())
   {
      return static_cast<double>(*whole);
   }

   if (const json::BigNumber* big = value.big())
   {
      return std::stod(big->digits);
   }

   const double* decimal = value.decimal();
   return decimal != nullptr ? *decimal : 0;
}

/// The line of a value of another type.
Lines needs(const std::string& where, const std::string& what, const json::Value& value)
{
   return {message(where, ": ", what, " is needed, not ", json::repr(value))};
}

} // namespace

ConnectorField::ConnectorField(json::Object data) : data_(std::move(data))
{
}

std::string ConnectorField::type() const
{
   return data_.text_or("type", "json");
}

bool ConnectorField::has_default() const
{
   return data_.contains(kDefault);
}

json::Value ConnectorField::missing() const
{
   return data_.get(kDefault);
}

std::string ConnectorField::title() const
{
   return data_.text_or("title", "");
}

std::string ConnectorField::help() const
{
   return data_.text_or("help", "");
}

double ConnectorField::lowest() const
{
   return number_of(data_.get(kMinimum));
}

double ConnectorField::highest() const
{
   return number_of(data_.get(kMaximum));
}

std::vector<std::string> ConnectorField::choices() const
{
   return data_.texts("choices");
}

std::string ConnectorField::kind() const
{
   return data_.text_or("kind", "");
}

OrderedMap<ConnectorField> ConnectorField::fields() const
{
   OrderedMap<ConnectorField> found;

   if (const json::Object* described = data_.child("fields"))
   {
      for (const auto& [key, field] : *described)
      {
         found.add(key, ConnectorField(field.object() != nullptr ? *field.object() : json::Object()));
      }
   }

   return found;
}

std::vector<std::string> ConnectorField::check(const json::Value& value, const std::string& where) const
{
   std::string wanted = type();

   if (wanted == "integer")
   {
      return is_whole(value) ? check_range(value, where) : needs(where, "a whole number", value);
   }

   if (wanted == "number")
   {
      return is_whole(value) || value.decimal() != nullptr ? check_range(value, where)
                                                           : needs(where, "a number", value);
   }

   if (wanted == "boolean")
   {
      return value.flag() != nullptr ? Lines() : needs(where, "true or false", value);
   }

   if (wanted == "choice")
   {
      bool is_known = value.text() != nullptr && contains(choices(), *value.text());
      return is_known ? Lines() : needs(where, "one of " + join(choices(), ", "), value);
   }

   if (wanted == "text")
   {
      if (value.text() == nullptr)
      {
         return needs(where, "text", value);
      }

      int64_t longest = data_.integer("max_length", 0);
      int64_t given = static_cast<int64_t>(character_count(*value.text()));
      return given <= longest ? Lines()
                              : Lines{message(where, ": at most ", longest, " characters (", given, " given)")};
   }

   if (wanted == "ref")
   {
      bool is_named = value.text() != nullptr && !value.text()->empty();
      bool may_be_missing = value.is_null() && has_default() && missing().is_null();
      return is_named || may_be_missing ? Lines() : needs(where, message("the name of a ", kind()), value);
   }

   if (wanted == "list")
   {
      return check_list(value, where);
   }

   return wanted == "block" ? check_block(value, where) : Lines();
}

json::Object ConnectorField::complete(const json::Object& block) const
{
   json::Object made;

   for (const auto& [key, field] : fields())
   {
      const json::Value* given = block.find(key);

      if (given == nullptr && !field.has_default())
      {
         continue;
      }

      json::Value value = given != nullptr ? *given : field.missing();
      bool is_block = field.type() == "block" && value.object() != nullptr;
      made.set(key, is_block ? json::Value(field.complete(*value.object())) : value);
   }

   return made;
}

json::Object ConnectorField::start() const
{
   json::Object made;

   for (const auto& [key, field] : fields())
   {
      if (field.has_default())
      {
         continue;
      }

      std::string wanted = field.type();

      if (std::vector<std::string> names = field.choices(); wanted == "choice" && !names.empty())
      {
         made.set(key, names.front());
      }
      else if (wanted == "integer" || wanted == "number")
      {
         made.set(key, field.data_.get(kMinimum));
      }
      else if (wanted == "boolean")
      {
         made.set(key, false);
      }
      else if (wanted == "text")
      {
         made.set(key, "");
      }
      else if (wanted == "list")
      {
         made.set(key, json::Array());
      }
   }

   return made;
}

std::vector<ConnectorField::Path> ConnectorField::references(const std::string& of_kind) const
{
   std::vector<Path> found;

   auto add_below = [&](const std::string& step, const ConnectorField& field)
   {
      for (Path& rest : field.references(of_kind))
      {
         rest.insert(rest.begin(), step);
         found.push_back(std::move(rest));
      }
   };

   if (type() == "ref")
   {
      return kind() == of_kind ? std::vector<Path>{Path()} : found;
   }

   if (type() == "list")
   {
      if (const json::Object* item = data_.child(kItem))
      {
         add_below(kEveryItem, ConnectorField(*item));
      }

      return found;
   }

   for (const auto& [key, field] : fields())
   {
      add_below(key, field);
   }

   return found;
}

int ConnectorField::rename(json::Value& value, std::span<const std::string> path, const std::string& old,
                           const std::string* name)
{
   // The value itself, once the path has been followed.
   if (path.empty())
   {
      if (!value.is(old))
      {
         return 0;
      }

      value = name != nullptr ? *name : old;
      return 1;
   }

   const std::string& step = path.front();
   int found = 0;

   if (json::Array* list = value.edit_array(); step == kEveryItem && list != nullptr)
   {
      for (json::Value& item : list->edit_all())
      {
         found += rename(item, path.subspan(1), old, name);
      }
   }
   else if (json::Object* block = value.edit_object())
   {
      if (json::Value* part = block->edit(step))
      {
         found = rename(*part, path.subspan(1), old, name);
      }
   }

   return found;
}

std::vector<std::string> ConnectorField::check_range(const json::Value& value, const std::string& where) const
{
   double given = number_of(value);

   if (given >= lowest() && given <= highest())
   {
      return {};
   }

   return {message(where, ": ", json::words(value), " is outside ", json::words(data_.get(kMinimum)), "..",
                   json::words(data_.get(kMaximum)))};
}

std::vector<std::string> ConnectorField::check_list(const json::Value& value, const std::string& where) const
{
   const json::Array* list = value.array();

   if (list == nullptr)
   {
      return needs(where, "a list", value);
   }

   int64_t most = data_.integer("max_items", 0);

   if (std::cmp_greater(list->size(), most))
   {
      return {message(where, ": at most ", most, " entries (", list->size(), " given)")};
   }

   std::vector<std::string> wrong;

   if (const json::Object* described = data_.child(kItem))
   {
      ConnectorField item(*described);

      for (size_t i = 0; i < list->size(); i++)
      {
         append(wrong, item.check((*list)[i], message(where, "[", i, "]")));
      }
   }

   return wrong;
}

std::vector<std::string> ConnectorField::check_block(const json::Value& value, const std::string& where) const
{
   const json::Object* block = value.object();

   if (block == nullptr)
   {
      return needs(where, "an object", value);
   }

   OrderedMap<ConnectorField> known = fields();
   std::vector<std::string> unknown = kept(block->keys(), [&](const std::string& key) { return !known.contains(key); });

   if (!unknown.empty())
   {
      std::ranges::sort(unknown);
      std::vector<std::string> names = mapped(known, [](const auto& entry) { return entry.first; });
      return {message(where, ": unknown key(s) ", join(unknown, ", "), " (it has ",
                      names.empty() ? "none" : join(names, ", "), ")")};
   }

   std::vector<std::string> wrong;

   for (const auto& [key, field] : known)
   {
      if (const json::Value* given = block->find(key))
      {
         append(wrong, field.check(*given, message(where, ".", key)));
      }
      else if (!field.has_default())
      {
         wrong.push_back(message(where, ": ", key, " is needed"));
      }
   }

   return wrong;
}

} // namespace jasper
