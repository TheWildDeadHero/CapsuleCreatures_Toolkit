/// @file
/// What the changes of a bestiary's parts share. Pointers are good until the bestiary is compiled.
#pragma once

#include <string>
#include <vector>

#include "bestiaries/bestiary.h"
#include "bestiaries/bestiary_edits.h"
#include "json/value.h"

namespace jasper::bestiary_edits::parts
{

/// A new name without spaces around it. @param what  what a refusal calls its owner
std::string clean(const std::string& name, const std::string& what);

/// @param what  such as "an entry"
void refuse_taken(const std::vector<std::string>& names, const std::string& name, const std::string& what);

/// @return its place
int insert(json::Array& list, json::Object part, const Place& place);

/// The part of a list with a name, for changing it; it is known to be there.
json::Object& part(json::Object& data, const std::string& list, const std::string& name,
                   const std::string& key = "name");
void remove(json::Object& data, const std::string& list, const std::string& name, const std::string& key = "name");

/// Exchanges a part of a top list with the one some places further. @return its place
int swap(Bestiary& bestiary, const std::string& label, const std::string& list, int from, int by);

/// The function of a kind, for changing it; it is known to be there.
json::Object& function(json::Object& data, const std::string& kind);

/// Moves a part of a function's list, not past its ends. @return its place
int shift(Bestiary& bestiary, const std::string& label, const std::string& kind, const std::string& list, int from,
          int by);

/// Gives a name in a list of texts another one, or takes it out. @return whether it was there
bool rename_text(json::Array& list, const std::string& old, const std::string& name);
bool remove_text(json::Array& list, const std::string& name);

/// @name The entries' values
///@{
json::Object& values(json::Object& data);

/// The values of every entry that has some.
std::vector<json::Object*> all_values(json::Object& data);

/// Takes away the values of an entry that has none left.
void tidy(json::Object& data, const std::string& key);

/// @return how many entries had one
int drop_values(json::Object& data, const std::string& name);
int rename_values(json::Object& data, const std::string& old, const std::string& name);

/// Takes away what an entry's habitat changes say nothing with.
void tidy_override(json::Object& data, const std::string& key, const std::string& habitat);
///@}

/// @name The places that name a parameter or function besides values: reveal rules and research tasks
///@{
void rename_subject(json::Object& data, const std::string& old, const std::string& name);
void drop_subject(json::Object& data, const std::string& name);
///@}

/// Every research task, for changing it.
std::vector<json::Object*> tasks(json::Object& data);

} // namespace jasper::bestiary_edits::parts
