/// @file
/// What the program remembers from one start to the next: small texts by name, in a file of the user's.
#pragma once

#include <filesystem>
#include <string>

#include "json/value.h"

namespace jasper
{

class UserSettings
{
public:
   /// @param file  where they are kept (empty: nowhere, they last as long as the program)
   explicit UserSettings(const std::filesystem::path& file = {});

   /// The text kept under a name, or an empty one.
   std::string text(const std::string& name) const;

   /// Keeps a text; an empty one forgets the name. A file that cannot be written is no error: what is kept here only
   /// saves the user a choice.
   void set(const std::string& name, const std::string& text);

private:
   std::filesystem::path file_;
   json::Object kept_;
};

} // namespace jasper
