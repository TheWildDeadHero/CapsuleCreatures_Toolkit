/// @file
/// The data a plugin's connector puts on records of the game.
#pragma once

#include <span>
#include <string>
#include <vector>

#include "json/value.h"
#include "ordered_map.h"

namespace jasper
{

/// A field of a plugin's data, as its connector describes it.
class ConnectorField
{
public:
   /// The keys down to a reference in a block; "*" stands for each item of a list.
   using Path = std::vector<std::string>;

   /// @param data  the description: "type", "default" or "required", "title", "help" and the type's own keys
   explicit ConnectorField(json::Object data);

   /// Its type: integer, number, boolean, choice, text, ref, list, block or json.
   std::string type() const;

   /// Whether it may be left out, and what it is then.
   ///@{
   bool has_default() const;
   json::Value missing() const;
   ///@}

   /// Its name for the user, or an empty text.
   std::string title() const;

   /// What it means.
   std::string help() const;

   /// @name The range of a number
   ///@{
   double lowest() const;
   double highest() const;
   ///@}

   /// The values of a choice.
   std::vector<std::string> choices() const;

   /// The kind of thing a reference names.
   std::string kind() const;

   /// The fields of a block by their keys.
   OrderedMap<ConnectorField> fields() const;

   /// What is wrong with a value, a line for each problem.
   /// @param where  its place, for the messages
   std::vector<std::string> check(const json::Value& value, const std::string& where) const;

   /// A block with the defaults of its missing fields; a field that must be given stays missing.
   json::Object complete(const json::Object& block) const;

   /// A block to start with: a value for each field that must be given, where there is an obvious one.
   json::Object start() const;

   /// Where a block names things of a kind.
   std::vector<Path> references(const std::string& of_kind) const;

   /// Renames what a reference in a block names.
   /// @param value  the block; it is changed
   /// @param path   from references()
   /// @param name   the new name, or null to only look
   /// @return how often the old name was there
   static int rename(json::Value& value, std::span<const std::string> path, const std::string& old,
                     const std::string* name);

private:
   std::vector<std::string> check_range(const json::Value& value, const std::string& where) const;
   std::vector<std::string> check_list(const json::Value& value, const std::string& where) const;
   std::vector<std::string> check_block(const json::Value& value, const std::string& where) const;

   json::Object data_;
};

} // namespace jasper
