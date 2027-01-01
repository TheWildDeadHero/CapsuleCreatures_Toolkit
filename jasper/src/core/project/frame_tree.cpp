/// @file
/// See frame_tree.h.
#include "project/frame_tree.h"

#include <algorithm>

#include "compilers/field_profile_check.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::frame_tree
{

namespace
{

namespace words = field_profile_check;

/// @name Keys of a profile
///@{
constexpr const char* kFrame = "frame";
constexpr const char* kParts = "parts";
constexpr const char* kFirst = "first";
constexpr const char* kWhen = "when";
constexpr const char* kDo = "do";
constexpr const char* kElse = "else";
///@}

/// Every second place in a path is one of a branch.
constexpr size_t kLevels = 2;

bool is_branch(const Path& path)
{
   return path.size() % kLevels == 0;
}

/// A path with another last place, or with one more.
Path beside(Path path, size_t place)
{
   path.back() = place;
   return path;
}

Path below(Path path, size_t place)
{
   path.push_back(place);
   return path;
}

Path above(Path path)
{
   path.pop_back();
   return path;
}

DocumentError no_node(const Path& path)
{
   std::vector<std::string> places;
   std::ranges::transform(path, std::back_inserter(places), [](size_t place) { return to_text(place); });
   return DocumentError(message("no node at [", join(places, ", "), "]"));
}

DocumentError no_part(const std::string& name)
{
   return DocumentError(message("the profile has no part ", json::repr(name)));
}

/// The key of a branch's items.
const char* items_key(const json::Object& branch)
{
   return branch.contains(kElse) ? kElse : kDo;
}

/// The list a change works on.
json::Array& root(json::Object& profile, const Part& part)
{
   if (!part)
   {
      return profile.array_or_new(kFrame);
   }

   json::Object* named = profile.edit_child(kParts);
   json::Array* items = named != nullptr ? named->edit_array(*part) : nullptr;

   if (items == nullptr)
   {
      throw no_part(*part);
   }

   return *items;
}

/// What a path leads to: the branches of a choice, or the items of a branch or of the whole list.
/// @param path  a path of an item gives its branches, one of a branch its items, an empty one the list
json::Array& list_at(json::Object& profile, const Part& part, const Path& path)
{
   json::Array* list = &root(profile, part);

   for (size_t depth = 0; depth < path.size(); depth++)
   {
      json::Object* node = path[depth] < list->size() ? list->edit(path[depth]).edit_object() : nullptr;
      list = node == nullptr ? nullptr : node->edit_array(depth % kLevels == 0 ? kFirst : items_key(*node));

      if (list == nullptr)
      {
         throw no_node(path);
      }
   }

   return *list;
}

/// The list a node is in. The node is there.
json::Array& siblings_of(json::Object& profile, const Part& part, const Path& at)
{
   if (at.empty())
   {
      throw DocumentError("select an item or a branch");
   }

   json::Array& list = list_at(profile, part, above(at));

   if (at.back() >= list.size())
   {
      throw no_node(at);
   }

   return list;
}

bool is_else(const json::Value& branch)
{
   return branch.object() != nullptr && branch.object()->contains(kElse);
}

std::string label_of(const std::string& item)
{
   if (item == words::kEnd)
   {
      return "end the frame";
   }

   if (item.starts_with(words::kHook))
   {
      return "hook " + item.substr(words::kHook.size());
   }

   return item.starts_with(words::kPart) ? "part " + item.substr(words::kPart.size()) : item;
}

std::vector<Node> read_items(const json::Array& items, const Path& path);

std::vector<Node> read_branches(const json::Array& branches, const Path& path)
{
   std::vector<Node> nodes;

   for (size_t i = 0; i < branches.size(); i++)
   {
      const json::Object* branch = branches[i].object();

      if (branch == nullptr)
      {
         continue;
      }

      Path here = below(path, i);
      const json::Array* items = branch->array(items_key(*branch));
      nodes.push_back({here, is_else(branches[i]) ? "else" : "when " + branch->text_or(kWhen, "?"),
                       items != nullptr ? read_items(*items, here) : std::vector<Node>()});
   }

   return nodes;
}

std::vector<Node> read_items(const json::Array& items, const Path& path)
{
   std::vector<Node> nodes;

   for (size_t i = 0; i < items.size(); i++)
   {
      Path here = below(path, i);

      if (const json::Object* choice = items[i].object())
      {
         const json::Array* branches = choice->array(kFirst);
         nodes.push_back({here, "first of", branches != nullptr ? read_branches(*branches, here)
                                                                : std::vector<Node>()});
      }
      else
      {
         nodes.push_back({here, items[i].text() != nullptr ? label_of(*items[i].text()) : json::format_flat(items[i]),
                          {}});
      }
   }

   return nodes;
}

/// Whether items, or those inside them, run a part.
bool runs_part(const json::Array& items, const std::string& item)
{
   return std::ranges::any_of(items, [&](const json::Value& value)
   {
      if (value.is(item))
      {
         return true;
      }

      const json::Object* choice = value.object();
      std::vector<const json::Object*> branches = choice != nullptr ? choice->objects(kFirst)
                                                                    : std::vector<const json::Object*>();
      return std::ranges::any_of(branches, [&](const json::Object* branch)
      {
         const json::Array* inside = branch->array(items_key(*branch));
         return inside != nullptr && runs_part(*inside, item);
      });
   });
}

} // namespace

std::vector<Node> read(const json::Object& profile, const Part& part)
{
   const json::Object* named = profile.child(kParts);
   const json::Array* items = !part ? profile.array(kFrame) : named != nullptr ? named->array(*part) : nullptr;
   return items != nullptr ? read_items(*items, {}) : std::vector<Node>();
}

// -- parts ------------------------------------------------------------------------------------------------------------

std::vector<std::string> parts(const json::Object& profile)
{
   std::vector<std::string> names;

   if (const json::Object* parts = profile.child(kParts))
   {
      for (const auto& [name, items] : *parts)
      {
         if (items.array() != nullptr)
         {
            names.push_back(name);
         }
      }
   }

   return names;
}

void add_part(json::Object& profile, const std::string& name)
{
   std::string bare = trimmed(name);

   if (!words::is_name(bare))
   {
      throw DocumentError(message(json::repr(name), ": a part is named by a lower-case identifier"));
   }

   json::Object& parts = profile.child_or_new(kParts);

   if (parts.contains(bare))
   {
      throw DocumentError(message("the profile has a part ", json::repr(bare), " already"));
   }

   parts.set(bare, json::Array());
}

void remove_part(json::Object& profile, const std::string& name)
{
   const json::Array* frame = profile.array(kFrame);
   root(profile, name);

   if (frame != nullptr && runs_part(*frame, std::string(words::kPart) + name))
   {
      throw DocumentError(message("the frame runs the part ", json::repr(name), ": remove its \"", words::kPart, name,
                                  "\" first"));
   }

   json::Object& parts = profile.child_or_new(kParts);
   parts.remove(name);

   if (parts.empty())
   {
      profile.remove(kParts);
   }
}

// -- items and branches -----------------------------------------------------------------------------------------------

Path insert(json::Object& profile, const Part& part, const Path& at, const json::Value& item)
{
   if (is_branch(at))
   {
      json::Array& items = list_at(profile, part, at);
      items.add(item);
      return below(at, items.size() - 1);
   }

   siblings_of(profile, part, at);
   std::vector<json::Value>& items = list_at(profile, part, above(at)).edit_all();
   size_t place = at.back() + 1;
   items.insert(items.begin() + static_cast<std::ptrdiff_t>(place), item);
   return beside(at, place);
}

json::Object new_choice(const std::string& condition)
{
   return {{kFirst, json::Array{json::Object{{kWhen, condition}, {kDo, json::Array()}}}}};
}

Path add_branch(json::Object& profile, const Part& part, const Path& at, const std::optional<std::string>& condition)
{
   Path choice = !at.empty() && is_branch(at) ? above(at) : at;

   if (choice.empty() || siblings_of(profile, part, choice)[choice.back()].object() == nullptr)
   {
      throw DocumentError("select a choice or one of its branches");
   }

   std::vector<json::Value>& branches = list_at(profile, part, choice).edit_all();
   bool has_else = !branches.empty() && is_else(branches.back());

   if (!condition)
   {
      if (has_else)
      {
         throw DocumentError("the choice has an else branch already");
      }

      branches.push_back(json::Object{{kElse, json::Array()}});
      return below(choice, branches.size() - 1);
   }

   size_t place = branches.size() - (has_else ? 1 : 0);
   branches.insert(branches.begin() + static_cast<std::ptrdiff_t>(place),
                   json::Object{{kWhen, *condition}, {kDo, json::Array()}});
   return below(choice, place);
}

void set_condition(json::Object& profile, const Part& part, const Path& at, const std::string& condition)
{
   json::Object* branch = !at.empty() && is_branch(at) ? siblings_of(profile, part, at).edit(at.back()).edit_object()
                                                       : nullptr;

   if (branch == nullptr || !branch->contains(kWhen))
   {
      throw DocumentError("select a when branch");
   }

   branch->set(kWhen, condition);
}

void remove(json::Object& profile, const Part& part, const Path& at)
{
   siblings_of(profile, part, at).remove_at(at.back());
}

Path move(json::Object& profile, const Part& part, const Path& at, int step)
{
   if (at.empty())
   {
      return at;
   }

   std::vector<json::Value>& siblings = siblings_of(profile, part, at).edit_all();
   bool is_at_end = step < 0 ? at.back() == 0 : at.back() + 1 == siblings.size();

   if (is_at_end)
   {
      return at;
   }

   size_t other = step < 0 ? at.back() - 1 : at.back() + 1;

   if (is_branch(at) && (is_else(siblings[at.back()]) || is_else(siblings[other])))
   {
      return at;
   }

   std::swap(siblings[at.back()], siblings[other]);
   return beside(at, other);
}

} // namespace jasper::frame_tree
