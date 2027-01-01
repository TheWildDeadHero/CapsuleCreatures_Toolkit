/// @file
/// See flags.h.
#include "battles/structure/flags.h"

#include "battles/battle_kinds.h"
#include "battles/follower.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/condition_compiler.h"
#include "compilers/effects/effect_limits.h"
#include "text.h"

namespace jasper::battle_edits::flags
{

namespace
{

constexpr const char* kSuppress = "weather_suppress_tag";

/// The lists of conditions, with what one is called.
const std::vector<std::pair<std::string, std::string>> kConditions = {
   {"statuses", "status"}, {"weathers", "weather"}, {"volatiles", "volatile"}, {"side_conditions", "side_condition"},
   {"field_conditions", "field_condition"},
};

std::string named_as(const std::string& kind, const json::Object& one)
{
   return message(kind, " ", battles::shown(one.get(kName)));
}

std::vector<std::string> in_manifests(const BattleProject& project, const std::string& which, const std::string& old,
                                      const NewName& name)
{
   Follower follower(old, name);
   LiveData data = project.live();

   if (which == kFlags)
   {
      for (json::Object* one : data.objects(battle_kinds::kMoves))
      {
         follower.follow_list(one, "flags", named_as("move", *one));
      }

      for (json::Object* one : data.objects("statuses"))
      {
         follower.follow(one, "thawed_by_move", named_as("status", *one));
      }

      for (json::Object* one : data.objects("volatiles"))
      {
         follower.follow(one->edit_child("chain"), "kept_by", named_as("volatile", *one) + " chain");
      }

      return follower.found;
   }

   for (const auto& [list, kind] : kConditions)
   {
      for (json::Object* one : data.objects(list))
      {
         follower.follow_list(one, "tags", named_as(kind, *one));
      }
   }

   follower.follow(&data.holder(kSuppress), kSuppress, message("structure ", kSuppress));
   return follower.found;
}

json::Array& live(const BattleProject& project, const std::string& which)
{
   return project.live(which).array_or_new(which);
}

/// The place of a name; throws DocumentError without it.
int needed(const BattleProject& project, const std::string& which, const std::string& name)
{
   const json::Array* list = project.data_of(which).array(which);
   int place = list != nullptr ? list->index_of(name) : -1;

   if (place < 0)
   {
      deny("no ", noun(which), " ", json::repr(name));
   }

   return place;
}

std::string check_name(const BattleProject& project, const std::string& which, const std::string& name,
                       const std::optional<std::string>& current)
{
   std::string given = trimmed(name);

   if (!battles::is_identifier(given))
   {
      deny("a ", noun(which), " is a lower-case identifier (got ", json::repr(name), ")");
   }

   if (given != current && contains(names(project, which), given))
   {
      deny("there is already a ", noun(which), " ", json::repr(given));
   }

   return given;
}

} // namespace

std::string noun(const std::string& which)
{
   return which == kFlags ? "move flag" : "tag";
}

int most(const std::string& which)
{
   return which == kFlags ? battles::condition_compiler::kMaxMoveFlags : effects::kMaxTags;
}

std::vector<std::string> names(const BattleProject& project, const std::string& which)
{
   return project.data_of(which).texts(which);
}

std::vector<std::string> follow(const BattleProject& project, const std::string& which, const std::string& old,
                                const NewName& name)
{
   std::vector<std::string> found = in_manifests(project, which, old, name);
   append(found, logic_references::follow(project, {which}, old, name, "Rename " + noun(which)));
   return found;
}

std::map<std::string, int> counts(const BattleProject& project, const std::string& which)
{
   std::map<std::string, int> logic = logic_references::counts(project, which);
   std::map<std::string, int> found;

   for (const std::string& name : names(project, which))
   {
      found[name] = count_of(in_manifests(project, which, name, std::nullopt)) + logic[name];
   }

   return found;
}

void add(const BattleProject& project, const std::string& which, const std::string& name, std::optional<int> at)
{
   std::string given = check_name(project, which, name, std::nullopt);

   if (count_of(names(project, which)) >= most(which))
   {
      deny("at most ", most(which), " ", which, " (the engine's limit)");
   }

   insert_entry(live(project, which), given, at);
}

void remove(const BattleProject& project, const std::string& which, const std::string& name)
{
   int place = needed(project, which, name);

   if (std::vector<std::string> found = logic_references::per_owner(follow(project, which, name)); !found.empty())
   {
      deny(noun(which), " ", json::repr(name), " is still used by: ", users_text(found));
   }

   live(project, which).remove_at(static_cast<size_t>(place));
}

int rename(const BattleProject& project, const std::string& which, const std::string& old, const std::string& name)
{
   int place = needed(project, which, old);
   std::string now = check_name(project, which, name, old);

   if (now == old)
   {
      return 0;
   }

   int count = count_of(follow(project, which, old, now));
   live(project, which).edit(static_cast<size_t>(place)) = now;
   return count;
}

void move(const BattleProject& project, const std::string& which, const std::string& name, int by)
{
   int place = needed(project, which, name);
   move_entry(live(project, which), place, by);
}

std::optional<std::string> suppress_tag(const BattleProject& project)
{
   const std::string* found = project.data_of(kSuppress).text(kSuppress);
   return found != nullptr ? std::optional(*found) : std::nullopt;
}

void set_suppress_tag(const BattleProject& project, const std::optional<std::string>& name)
{
   if (name && !contains(names(project, kTags), *name))
   {
      deny("no tag ", json::repr(*name), " (tags: ", or_none(names(project, kTags)), ")");
   }

   put(project.live(kSuppress), kSuppress, name);
}

} // namespace jasper::battle_edits::flags
