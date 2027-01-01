/// @file
/// A table that keeps the order its entries were added in.
#pragma once

#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

namespace jasper
{

/// Values by name, in the order they were added.
template <typename T>
class OrderedMap
{
public:
   using Entry = std::pair<std::string, T>;

   size_t size() const
   {
      return entries_.size();
   }

   bool empty() const
   {
      return entries_.empty();
   }

   auto begin() const
   {
      return entries_.begin();
   }

   auto end() const
   {
      return entries_.end();
   }

   /// The value of a name, or null.
   const T* find(const std::string& name) const
   {
      auto found = index_.find(name);
      return found != index_.end() ? &entries_[found->second].second : nullptr;
   }

   bool contains(const std::string& name) const
   {
      return index_.contains(name);
   }

   /// The value of a name that is there.
   const T& at(const std::string& name) const
   {
      return entries_[index_.at(name)].second;
   }

   /// Adds a value.
   /// @return false when the name is taken already (nothing changes then)
   bool add(const std::string& name, T value)
   {
      if (!index_.try_emplace(name, entries_.size()).second)
      {
         return false;
      }

      entries_.emplace_back(name, std::move(value));
      return true;
   }

   /// Puts a value in place of the name's old one, or at the end.
   void set(const std::string& name, T value)
   {
      if (auto found = index_.find(name); found != index_.end())
      {
         entries_[found->second].second = std::move(value);
         return;
      }

      add(name, std::move(value));
   }

   std::vector<std::string> names() const
   {
      std::vector<std::string> found;
      found.reserve(entries_.size());

      for (const Entry& entry : entries_)
      {
         found.push_back(entry.first);
      }

      return found;
   }

private:
   std::vector<Entry> entries_;
   std::unordered_map<std::string, size_t> index_;
};

} // namespace jasper
