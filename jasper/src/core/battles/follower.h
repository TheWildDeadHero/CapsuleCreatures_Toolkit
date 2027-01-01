/// @file
/// Finds what names something in a battle, and lets it follow a new name.
#pragma once

#include <string>
#include <vector>

#include "battles/entry_tools.h"

namespace jasper::battle_edits
{

/// One search for a name. Each place that has it is noted with its label, and changed when there is a new name.
class Follower
{
public:
   /// @param old   the name to look for
   /// @param name  the new one, or nothing to only look
   explicit Follower(std::string old, NewName name = std::nullopt);

   const std::string& old() const;
   const NewName& name() const;

   /// The new name, or the old one when it stays.
   const std::string& now() const;

   /// The labels of the places found so far.
   std::vector<std::string> found;

   /// Looks at the text a key of an object holds.
   /// @param holder  the object; null has nothing
   void follow(json::Object* holder, std::string_view key, const std::string& label);

   /// Looks at each text of a list a key of an object holds.
   void follow_list(json::Object* holder, std::string_view key, const std::string& label);

private:
   std::string old_;
   NewName name_;
};

} // namespace jasper::battle_edits
