/// @file
/// See combine_passes.h.
#include "battles/structure/combine_passes.h"

#include <algorithm>

#include "battles/structure/combination.h"
#include "battles/structure/combine_rules.h"
#include "battles/structure/combine_words.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/combine_lists.h"
#include "text.h"

namespace jasper::battle_edits::combine_passes
{

namespace
{

using namespace combine_words;
using battles::CombineCompiler;
using battles::CombineLists;
using battles::shown;
using combination::list;

constexpr const char* kLists = CombineCompiler::kLists;

const std::vector<std::string> kListParts = {
   kEntries, kAmounts, kFrom, kLimit, kChooser, kFill, kAmount, kNames,
};

bool is_per_stat(const std::string& role)
{
   return contains(battles::RecordLayout::per_stat_roles(), role);
}

const json::Object& list_of(const json::Object& method, const std::string& role)
{
   std::vector<const json::Object*> all = lists(method);
   auto found = std::ranges::find_if(all, [&](const json::Object* one) { return one->get(kRole).is(role); });

   if (found == all.end())
   {
      deny(method.text_or(kName, ""), " has no list ", json::repr(role), " (lists: ",
           or_none(mapped(all, [](const json::Object* one) { return shown(one->get(kRole)); })), ")");
   }

   return **found;
}

/// The place of an entry of a list whose key has a value.
int place_with(const json::Array& list, const std::string& key, const std::string& value)
{
   return place_of_first(list, [&](const json::Value& one)
   {
      return one.object() != nullptr && one.object()->get(key).is(value);
   });
}

json::Value unless(bool is_usual, json::Value value)
{
   return is_usual ? json::Value() : std::move(value);
}

} // namespace

std::vector<std::string> name_words()
{
   return without(CombineLists::list_names(), {CombineLists::kOwnNames});
}

OrderedMap<int> roles(const BattleProject& project)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle;
   return battle ? CombineLists::list_counts(battle->layout) : OrderedMap<int>();
}

std::vector<std::string> amount_roles(const BattleProject& project, const std::string& role)
{
   OrderedMap<int> all = roles(project);
   std::vector<std::string> found;

   if (is_per_stat(role) || !all.contains(role))
   {
      return found;
   }

   for (const auto& [name, count] : all)
   {
      if (name != role && count == all.at(role) && !is_per_stat(name))
      {
         found.push_back(name);
      }
   }

   return found;
}

void set_moves(const BattleProject& project, const std::string& method, const MovesChange& change)
{
   list().entry(project, method);

   if (change.chooser)
   {
      asked::choice(*change.chooser, CombineCompiler::choosers(), kChooser);
   }

   list().change_entry(project, method, [&](json::Object& live)
   {
      json::Object& moves = live.child_or_new(kMoves);

      if (change.limit)
      {
         put(moves, kLimit, unless(*change.limit == 0, *change.limit));
      }

      if (change.chooser)
      {
         put(moves, kChooser, unless(*change.chooser == CombineCompiler::choosers()[0], *change.chooser));
      }

      if (change.fills)
      {
         put(moves, kFill, unless(*change.fills, false));
      }

      if (change.pushes)
      {
         put(moves, kPush, unless(!*change.pushes, true));
      }

      combine_rules::drop_empty(live, kMoves);
   });
}

void set_source(const BattleProject& project, const std::string& method, const MoveSource& wanted)
{
   asked::choice(wanted.kind, CombineLists::move_sources(), "move source");
   std::vector<std::string> places = record_roles(list().entry(project, method));

   if (wanted.role && !contains(places, *wanted.role))
   {
      deny("from ", json::repr(*wanted.role), ": one of ", method, "'s slot roles (", join(places, ", "), ")");
   }

   if (wanted.role && wanted.takes_all)
   {
      deny("a source reading one input does not take the whole list");
   }

   list().change_entry(project, method, [&](json::Object& live)
   {
      json::Array& all = live.child_or_new(kMoves).array_or_new(kSources);
      int place = place_with(all, kKind, wanted.kind);

      if (place < 0)
      {
         if (static_cast<int>(all.size()) >= CombineLists::kMaxSources)
         {
            deny("at most ", CombineLists::kMaxSources, " move sources");
         }

         all.add(json::Object{{kKind, wanted.kind}});
         place = static_cast<int>(all.size()) - 1;
      }

      json::Object& source = *edit_object_at(all, place);
      put(source, kOn, unless(wanted.is_on, false));
      put(source, kLimit, unless(wanted.limit == 0, wanted.limit));
      put(source, kAll, unless(!wanted.takes_all, true));
      put(source, kFrom, wanted.role);
   });
}

void remove_source(const BattleProject& project, const std::string& method, const std::string& kind)
{
   std::vector<const json::Object*> all = sources(list().entry(project, method));

   if (std::ranges::none_of(all, [&](const json::Object* one) { return one->get(kKind).is(kind); }))
   {
      deny(method, " has no move source ", json::repr(kind));
   }

   list().change_entry(project, method, [&](json::Object& live)
   {
      json::Object& moves = *live.edit_child(kMoves);
      json::Array& given = *moves.edit_array(kSources);
      given.remove_at(static_cast<size_t>(place_with(given, kKind, kind)));
      combine_rules::drop_empty(moves, kSources);
      combine_rules::drop_empty(live, kMoves);
   });
}

void add_list(const BattleProject& project, const std::string& method, const std::string& role, std::optional<int> at)
{
   std::vector<const json::Object*> given = lists(list().entry(project, method));

   if (count_of(given) >= CombineLists::kMaxLists)
   {
      deny("at most ", CombineLists::kMaxLists, " lists");
   }

   // Without roles the battle doesn't compile already: there is nothing to check against.
   OrderedMap<int> all = roles(project);

   if (!all.empty())
   {
      asked::choice(role, mapped(all, [](const auto& one) { return one.first; }), "list");
   }

   if (std::ranges::any_of(given, [&](const json::Object* one)
   {
      return one->get(kRole).is(role) || one->get(kAmounts).is(role);
   }))
   {
      deny(role, " is in a list of ", method, " already");
   }

   list().change_entry(project, method, [&](json::Object& live)
   {
      insert_entry(live.array_or_new(kLists), json::Object{{kRole, role}}, at);
   });
}

void remove_list(const BattleProject& project, const std::string& method, const std::string& role)
{
   list_of(list().entry(project, method), role);
   list().change_entry(project, method, [&](json::Object& live)
   {
      json::Array& all = *live.edit_array(kLists);
      all.remove_at(static_cast<size_t>(place_with(all, kRole, role)));
      combine_rules::drop_empty(live, kLists);
   });
}

void move_list(const BattleProject& project, const std::string& method, const std::string& role, int by)
{
   const json::Object& one = list().entry(project, method);
   const json::Object* wanted = &list_of(one, role);
   std::vector<const json::Object*> all = lists(one);
   int to = place_of_first(all, [&](const json::Object* other) { return other == wanted; }) + by;

   if (to >= 0 && to < count_of(all))
   {
      list().change_entry(project, method, [&](json::Object& live)
      {
         json::Array& given = *live.edit_array(kLists);
         move_entry(given, place_with(given, kRole, role), by);
      });
   }
}

void set_list(const BattleProject& project, const std::string& method, const std::string& role,
              const std::string& part, const json::Value& value)
{
   list_of(list().entry(project, method), role);

   if (!contains(kListParts, part))
   {
      deny("unknown list part(s) ", part);
   }

   bool is_usual = value.is("") || (part == kLimit && value == json::Value(0)) ||
                   (part == kFill && value == json::Value(true)) ||
                   (part == kChooser && value.is(CombineCompiler::choosers()[0]));
   list().change_entry(project, method, [&](json::Object& live)
   {
      json::Array& all = *live.edit_array(kLists);
      put(*edit_object_at(all, place_with(all, kRole, role)), part, unless(is_usual, value));
   });
}

json::Value read_names(const std::string& text)
{
   std::vector<std::string> names = asked::names(text);

   if (names.empty())
   {
      return {};
   }

   bool is_word = names.size() == 1 && contains(name_words(), names[0]);
   return is_word ? json::Value(names[0]) : json::Value(json::Array::of(names));
}

std::string names_text(const json::Value& given)
{
   return given.array() != nullptr ? names_joined(*given.array(), shown) : given.is_null() ? "" : shown(given);
}

std::string describe(const json::Object& given)
{
   auto part = [&](const char* key, const std::string& before, const std::string& after = "")
   {
      return given.contains(key) ? before + shown(given.get(key)) + after : "";
   };
   std::string text = shown(given.get(kRole));
   text += part(kAmounts, " with ");
   text += part(kEntries, " (", ")");
   text += message(": ", shown(given.get(kChooser, CombineCompiler::choosers()[0])), " picks ",
                   shown(given.get(kLimit, "as many as fit")));
   text += part(kFrom, " from ");
   text += part(kAmount, ", amount ");
   text += given.get(kFill) == json::Value(false) ? ", its own emptied" : "";
   return text + (given.contains(kNames) ? ", named " + names_text(given.get(kNames)) : "");
}

} // namespace jasper::battle_edits::combine_passes
