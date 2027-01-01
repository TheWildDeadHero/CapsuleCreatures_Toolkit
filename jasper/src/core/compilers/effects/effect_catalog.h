/// @file
/// The names of a battle's data that effect logic can use, with their numbers.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "compilers/rulesets/formula_node.h"
#include "json/value.h"
#include "ordered_map.h"

namespace jasper::effects
{

class Catalog
{
public:
   /// The lists of names a battle's data can give.
   static const std::vector<std::string>& lists();

   /// Reads a structure: lists of names, or of objects with a name; throws EffectError.
   explicit Catalog(const json::Object& structure = {});

   /// @name The slots of the volatiles that count or keep a number
   ///@{
   const OrderedMap<int>& counters() const;
   const OrderedMap<int>& words() const;
   ///@}

   const OrderedMap<Bounds>& points() const;
   const OrderedMap<int>& roles() const;

   /// Whether a role is only computed, so that it can't be written.
   bool is_unstored(const std::string& role) const;

   bool has_list(const std::string& key) const;

   /// The number of a name, or nothing.
   std::optional<int> find(const std::string& key, const std::string& name) const;
   std::vector<std::string> names_of(const std::string& key) const;

   /// The slots of a combination's creatures or items; nothing for one whose place depends on the method.
   OrderedMap<std::optional<int>> slots_of(const std::string& key) const;

   /// The text an owner keeps itself, or nothing.
   std::optional<int> own_text(const std::string& kind, const std::string& owner, const std::string& name) const;

   /// How long a condition lasts by itself.
   int64_t turns_of(const std::string& list, const std::string& name) const;

private:
   using Pair = std::pair<std::string, std::string>;

   const json::Array& all(const std::string& key) const;
   void read_lists(const json::Object& structure);
   void number_slots();
   void read_conditions(const std::string& kind);
   void read_points();
   void read_roles();

   std::map<std::string, std::map<std::string, int>> ids_;
   std::map<std::string, json::Array> entries_;
   std::map<Pair, json::Object> texts_;
   std::map<Pair, int64_t> turns_;
   OrderedMap<int> counters_;
   OrderedMap<int> words_;
   OrderedMap<Bounds> points_;
   OrderedMap<int> roles_;
   std::vector<std::string> unstored_roles_;
};

} // namespace jasper::effects
