/// @file
/// See name_index.h.
#include "compilers/battles/name_index.h"

#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battles
{

NameIndex::NameIndex(std::string kind, const json::Array& entries, const std::string& where, int first) :
   kind_(std::move(kind)), first_(first)
{
   for (const json::Value& entry : entries)
   {
      std::string place = message(where, "[", names_.size(), "]");
      json::Value name = value_in(entry, "name");

      if (name.text() == nullptr || trimmed(*name.text()).empty())
      {
         refuse(place, ": needs a name");
      }

      add(*name.text(), place);
   }
}

NameIndex::NameIndex(std::string kind, const std::vector<std::string>& names, const std::string& where) :
   kind_(std::move(kind))
{
   for (const std::string& name : names)
   {
      add(name, message(where, "[", names_.size(), "]"));
   }
}

const std::vector<std::string>& NameIndex::names() const
{
   return names_;
}

int NameIndex::of(const json::Value& name, const std::string& where) const
{
   auto found = name.text() != nullptr ? numbers_.find(*name.text()) : numbers_.end();

   if (found == numbers_.end())
   {
      refuse(where, ": unknown ", kind_, " ", quote(name));
   }

   return found->second;
}

void NameIndex::add(const std::string& name, const std::string& where)
{
   if (!numbers_.try_emplace(name, first_ + static_cast<int>(names_.size())).second)
   {
      refuse(where, ": duplicate ", kind_, " ", quote(name));
   }

   names_.push_back(name);
}

} // namespace jasper::battles
