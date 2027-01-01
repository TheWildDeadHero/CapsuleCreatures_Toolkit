/// @file
/// See calls.h.
#include "battles/structure/calls.h"

#include <algorithm>
#include <map>

#include "battles/follower.h"
#include "battles/structure/field_actions.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/script_mentions.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/field_compiler.h"
#include "text.h"

namespace jasper::battle_edits::calls
{

namespace
{

using battles::CallCompiler;

constexpr const char* kKey = CallCompiler::kKey;
constexpr const char* kChanges = "changes";
constexpr const char* kValue = "value";
constexpr const char* kRole = "role";
constexpr const char* kScriptWord = "contact";
constexpr const char* kNoneYet = "none there yet";

/// Where a shown value is: the objects on the way to it, and its key.
struct Part
{
   std::vector<std::string> path;
   std::string key;
};

const std::map<std::string, Part>& parts()
{
   static const std::map<std::string, Part> kParts = {
      {kOdds, {{kOdds}, kValue}}, {kOutOf, {{kOdds}, kOutOf}}, {kFee, {{kFee}, kValue}},
      {kAfter, {{kArrives}, kAfter}}, {kArriveOdds, {{kArrives, kOdds}, kValue}},
      {kArriveOutOf, {{kArrives, kOdds}, kOutOf}},
   };
   return kParts;
}

const std::vector<std::string> kArrivalMoments = {"arrived", "lost"};
const std::vector<std::string> kArrivalRows = {kAfter, kArriveOdds, kArriveOutOf};
const std::vector<std::string> kExpressionRows = {kRequires, kOdds, kFee, kAfter, kArriveOdds, kRest};
const std::vector<std::string> kListRows = {kLabel, kCapacity, kAccepts};
const std::vector<std::string> kListStatements = {
   "pick", "count", "add", "meet", "drop", "waiting", "take", "species", "calls", "role",
};
const std::vector<std::string> kMethodStatements = {"status", kOdds, kFee, "call", "ringing", "answer", "ignore"};

const std::vector<std::string>& statements(const std::string& kind)
{
   return kind == kLists ? kListStatements : kMethodStatements;
}

bool is_out_of(const std::string& key)
{
   return key == kOutOf || key == kArriveOutOf;
}

/// A value as a row shows it: nothing for one that isn't there.
std::string row_text(const json::Value& value)
{
   return value.is_null() ? "" : battles::shown(value);
}

json::Value filled(const std::string& text)
{
   return is_filled(text) ? json::Value(trimmed(text)) : json::Value();
}

std::string label_of(const json::Object& one, const std::string& name)
{
   return one.contains(kLabel) ? row_text(one.get(kLabel))
                               : first_characters(name, battles::field_compiler::kMaxLabel);
}

/// The object at the end of a path, or null.
const json::Object* part_at(const json::Object& one, const std::vector<std::string>& path)
{
   const json::Object* at = &one;

   for (const std::string& key : path)
   {
      at = at != nullptr ? at->child(key) : nullptr;
   }

   return at;
}

json::Object* edit_part_at(json::Object& one, const std::vector<std::string>& path)
{
   json::Object* at = &one;

   for (const std::string& key : path)
   {
      at = at != nullptr ? at->edit_child(key) : nullptr;
   }

   return at;
}

/// The section, which must be there.
json::Object& live_section(const BattleProject& project)
{
   return *project.live(kKey).edit_child(kKey);
}

json::Object& edit_entry(const BattleProject& project, const std::string& kind, const std::string& name)
{
   return *edit_named(live_section(project), kind, name);
}

/// The place of a kind's entry for people.
std::string place_of_entry(const std::string& kind, const json::Object& one)
{
   return message(noun(kind), " ", battles::shown(one.get(kName)), ": ");
}

std::vector<std::string> script_users(const BattleProject& project, const std::string& kind, const std::string& name)
{
   std::regex pattern(message("\\b", kScriptWord, "\\s+(", join(statements(kind), "|"), ")\\s+",
                              script_mentions::pattern_of(name), "\\b"));
   return script_mentions::find(project, pattern, true);
}

void check_name(const BattleProject& project, const std::string& kind, const std::string& name,
                const std::optional<std::string>& current)
{
   if (static_cast<int>(character_count(name)) > CallCompiler::kMaxName || !battles::is_identifier(name))
   {
      deny("a ", noun(kind), "'s name: 1 to ", CallCompiler::kMaxName,
           " lower-case letters, digits and _ (a letter first)");
   }

   if (name != current && contains(names(project, kind), name))
   {
      deny("there is already a ", noun(kind), " ", json::repr(name));
   }
}

void add(const BattleProject& project, const std::string& kind, const json::Object& made)
{
   check_name(project, kind, *made.text(kName), std::nullopt);

   if (count_of(all(project.data_of(kKey), kind)) >= most(kind))
   {
      deny("at most ", most(kind), " ", noun(kind), "s");
   }

   guarded(project, [&]
   {
      json::Object& data = project.live(kKey);

      if (!data.contains(kKey))
      {
         data.set(kKey, json::Object{{kLists, json::Array()}});
      }

      data.child_or_new(kKey).array_or_new(kind).add(made);
   });
}

int64_t whole(const json::Value& value, const std::string& what)
{
   if (value.integer() == nullptr || *value.integer() < 1)
   {
      deny(what, ": a whole number 1 or more (got ", json::repr(value), ")");
   }

   return *value.integer();
}

json::Value change_value(const std::string& value)
{
   json::Value given = asked::expression(value);

   if (given.is_null())
   {
      deny("a change needs a value: a number or an expression");
   }

   return given;
}

using Change = std::function<void(json::Object&)>;

Change turned(const BattleProject& project, const json::Object& one, const std::string& direction)
{
   json::Value check = one.get(kCheck);
   bool is_incoming = direction == CallCompiler::kIncoming;

   if (is_incoming && check.is_null())
   {
      std::vector<std::string> steps = step_effects::list().names(project);

      if (steps.empty())
      {
         deny("an incoming call needs a step effect for its check (Structure > Step effects)");
      }

      int place = place_of_first(steps, [](const std::string& step) { return step.find("call") != std::string::npos; });
      check = at(steps, std::max(place, 0));
   }

   return [=](json::Object& live)
   {
      put(live, kDirection, direction == CallCompiler::directions()[0] ? json::Value() : json::Value(direction));
      put(live, kCheck, is_incoming ? check : json::Value());

      if (is_incoming)
      {
         live.remove(kFee);
      }
   };
}

void set_arriving(json::Object& live, bool is_on)
{
   if (is_on)
   {
      if (!live.contains(kArrives))
      {
         live.set(kArrives, json::Object());
      }

      return;
   }

   live.remove(kArrives);

   if (json::Object* changes = live.edit_child(kChanges))
   {
      std::ranges::for_each(kArrivalMoments, [&](const std::string& moment) { changes->remove(moment); });
   }

   if (live.child(kChanges) == nullptr || live.child(kChanges)->empty())
   {
      live.remove(kChanges);
   }
}

/// Changes a value that is in an object of its own.
Change with_part(const json::Object& one, const std::string& key, const json::Value& value)
{
   const Part& place = parts().at(key);
   json::Value given;

   if (is_out_of(key))
   {
      const json::Object* odds = part_at(one, place.path);

      if (odds == nullptr || odds->get(kValue).is_null())
      {
         deny(key, ": set ", key == kOutOf ? kOdds : kArriveOdds, " first");
      }

      given = whole(value, key) == CallCompiler::kDefaultOutOf ? json::Value() : value;
   }
   else
   {
      given = asked::expression(row_text(value));
   }

   return [place, given](json::Object& live)
   {
      std::vector<std::string> way(place.path.begin(), place.path.end() - 1);
      json::Object& holder = *edit_part_at(live, way);

      if (given.is_null() && place.key == kValue)
      {
         holder.remove(place.path.back());
      }
      else
      {
         put(holder.child_or_new(place.path.back()), place.key, given);
      }
   };
}

/// A change's moment and its place among that moment's changes.
std::pair<std::string, int> change_at(const BattleProject& project, const std::string& name, int index)
{
   std::vector<CallChangeRow> rows = changes(project, name);

   if (index < 0 || index >= count_of(rows))
   {
      deny("call method ", json::repr(name), " has no change ", index, " (", rows.size(),
           " changes, counted from 0)");
   }

   std::string moment = at(rows, index).moment;
   return {moment, index - place_of_first(rows, [&](const CallChangeRow& row) { return row.moment == moment; })};
}

} // namespace

const std::vector<std::string>& method_rows()
{
   static const std::vector<std::string> kRows = {
      kLabel, kList, kDirection, kCheck, kRequires, kOdds, kOutOf, kFee, kArrives, kAfter, kArriveOdds, kArriveOutOf,
      kRest,
   };
   return kRows;
}

std::string noun(const std::string& kind)
{
   return kind == kLists ? "contact list" : "call method";
}

// -- Reading ----------------------------------------------------------------------------------------------------------

std::vector<const json::Object*> all(const json::Object& data, const std::string& kind)
{
   const json::Object* section = data.child(kKey);
   return section != nullptr ? section->objects(kind) : std::vector<const json::Object*>();
}

std::vector<std::string> names(const BattleProject& project, const std::string& kind)
{
   return mapped(all(project.data_of(kKey), kind), [](const json::Object* one)
   {
      return battles::shown(one->get(kName));
   });
}

const json::Object& entry(const BattleProject& project, const std::string& kind, const std::string& name)
{
   const json::Object* section = project.data_of(kKey).child(kKey);
   const json::Object* found = section != nullptr ? named(*section, kind, name) : nullptr;

   if (found == nullptr)
   {
      deny("no ", noun(kind), " ", json::repr(name));
   }

   return *found;
}

int most(const std::string& kind)
{
   int least = INT32_MAX;

   for (const std::string& platform : battles::PlatformLimits::platforms())
   {
      battles::PlatformLimits limits = battles::PlatformLimits::of(platform);
      least = std::min(least, kind == kLists ? limits.max_call_lists : limits.max_call_methods);
   }

   return least;
}

ContactRow list_row(const BattleProject& project, const std::string& name)
{
   const json::Object& one = entry(project, kLists, name);
   return {label_of(one, name), one.integer(kCapacity, 0), row_text(one.get(kAccepts))};
}

OrderedMap<json::Value> method_row(const BattleProject& project, const std::string& name)
{
   const json::Object& one = entry(project, kMethods, name);
   OrderedMap<json::Value> row;

   for (const std::string& key : method_rows())
   {
      json::Value value;
      auto place = parts().find(key);

      if (key == kLabel)
      {
         value = label_of(one, name);
      }
      else if (key == kDirection)
      {
         value = row_text(one.get(key, CallCompiler::directions()[0]));
      }
      else if (key == kArrives)
      {
         value = one.child(kArrives) != nullptr;
      }
      else if (place != parts().end())
      {
         const json::Object* part = part_at(one, place->second.path);
         json::Value held = part != nullptr ? part->get(place->second.key) : json::Value();
         value = !is_out_of(key) ? json::Value(row_text(held))
                 : held.is_null() ? json::Value(CallCompiler::kDefaultOutOf) : held;
      }
      else
      {
         value = row_text(one.get(key));
      }

      row.add(key, value);
   }

   return row;
}

std::vector<CallChangeRow> changes(const BattleProject& project, const std::string& name)
{
   const json::Object* given = entry(project, kMethods, name).child(kChanges);
   std::vector<CallChangeRow> found;

   for (const std::string& moment : CallCompiler::moments())
   {
      for (const json::Object* row : given != nullptr ? given->objects(moment) : std::vector<const json::Object*>())
      {
         found.push_back({moment, row_text(row->get(kRole)), row_text(row->get(kValue))});
      }
   }

   return found;
}

std::string script_of(const BattleProject& project, const std::string& event)
{
   const json::Object* section = project.data_of(kKey).child(kKey);
   const json::Object* scripts = section != nullptr ? section->child(CallCompiler::kScripts) : nullptr;
   return scripts != nullptr ? scripts->text_or(event, "") : "";
}

std::string new_name(const BattleProject& project, const std::string& kind)
{
   constexpr int kSecond = 2;
   std::string start = kind == kLists ? "contacts" : "call";
   std::vector<std::string> taken = names(project, kind);
   std::string name = start;

   for (int i = kSecond; contains(taken, name); i++)
   {
      name = message(start, "_", i);
   }

   return name;
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add_list(const BattleProject& project, const std::string& name, const json::Value& capacity)
{
   add(project, kLists, {{kName, name}, {kCapacity, whole(capacity, kCapacity)}});
}

void add_method(const BattleProject& project, const std::string& name, const std::optional<std::string>& list)
{
   std::vector<std::string> lists = names(project, kLists);

   if (lists.empty())
   {
      deny("a call method needs a contact list: add one first");
   }

   std::string chosen = asked::choice(list && is_filled(*list) ? *list : lists[0], lists, kList, kNoneYet);
   add(project, kMethods, {{kName, name}, {kList, chosen}});
}

void remove(const BattleProject& project, const std::string& kind, const std::string& name)
{
   entry(project, kind, name);   // Refuses an unknown one.
   std::vector<std::string> used;

   for (const json::Object* method : all(project.data_of(kKey), kMethods))
   {
      if (kind == kLists && method->get(kList).is(name))
      {
         used.push_back("call method " + json::repr(method->get(kName)));
      }
   }

   append(used, script_users(project, kind, name));

   if (!used.empty())
   {
      deny(noun(kind), " ", json::repr(name), " is used by ", join(used, ", "));
   }

   guarded(project, [&]
   {
      json::Object& section = live_section(project);
      json::Array& list = *section.edit_array(kind);
      list.remove_at(static_cast<size_t>(place_of_named(list, name)));

      if (list.empty())
      {
         // Without a contact list nothing can be called.
         kind == kLists ? project.live(kKey).remove(kKey) : section.remove(kind);
      }
   });
}

std::vector<std::string> rename(BattleProject& project, const std::string& kind, const std::string& old,
                                const std::string& name)
{
   entry(project, kind, old);
   check_name(project, kind, name, old);

   guarded(project, [&]
   {
      edit_entry(project, kind, old).set(kName, name);

      if (kind == kLists)
      {
         Follower follower(old, name);

         for (json::Object* method : edit_objects(live_section(project), kMethods))
         {
            follower.follow(method, kList, "");
         }
      }
   });

   return script_mentions::follow(project, {kScriptWord, statements(kind)}, old, name);
}

void move(const BattleProject& project, const std::string& kind, const std::string& name, int by)
{
   entry(project, kind, name);
   int to = index_of(names(project, kind), name) + by;

   if (to >= 0 && to < count_of(names(project, kind)))
   {
      guarded(project, [&]
      {
         json::Array& list = *live_section(project).edit_array(kind);
         move_entry(list, place_of_named(list, name), by);
      });
   }
}

void set_list(const BattleProject& project, const std::string& name, const std::string& key, const json::Value& value)
{
   entry(project, kLists, name);
   asked::choice(key, kListRows, "a contact list's value");
   json::Value given = key == kCapacity ? json::Value(whole(value, key))
                       : key == kAccepts ? asked::expression(row_text(value)) : filled(row_text(value));
   guarded(project, [&] { put(edit_entry(project, kLists, name), key, given); });
}

void set_method(const BattleProject& project, const std::string& name, const std::string& key,
                const json::Value& value)
{
   const json::Object& one = entry(project, kMethods, name);
   asked::choice(key, method_rows(), "a call method's value");
   std::optional<std::string> text = value.text() != nullptr ? std::optional(*value.text()) : std::nullopt;

   if (contains(kArrivalRows, key) && one.child(kArrives) == nullptr)
   {
      deny(key, ": call method ", json::repr(name), " has no arrival (set arrives first)");
   }

   if (key == kList)
   {
      asked::choice(text, names(project, kLists), key, kNoneYet);
   }

   if (key == kCheck)
   {
      asked::choice(text, step_effects::list().names(project), key, kNoneYet);
   }

   Change change;

   if (key == kDirection)
   {
      change = turned(project, one, asked::choice(text, CallCompiler::directions(), key));
   }
   else if (key == kArrives)
   {
      change = [&](json::Object& live) { set_arriving(live, value.is_truthy()); };
   }
   else if (parts().contains(key))
   {
      change = with_part(one, key, value);
   }
   else
   {
      change = [&](json::Object& live)
      {
         put(live, key, contains(kExpressionRows, key) ? asked::expression(row_text(value)) : filled(row_text(value)));
      };
   }

   guarded(project, [&] { change(edit_entry(project, kMethods, name)); });
}

void add_change(const BattleProject& project, const std::string& name, const std::string& moment,
                const std::string& role, const std::string& value)
{
   entry(project, kMethods, name);
   asked::choice(moment, CallCompiler::moments(), "moment");
   asked::choice(role, nurseries::role_choices(project), kRole, kNoneYet);
   json::Value given = change_value(value);
   guarded(project, [&]
   {
      edit_entry(project, kMethods, name).child_or_new(kChanges).array_or_new(moment)
         .add(json::Object{{kRole, role}, {kValue, given}});
   });
}

void set_change(const BattleProject& project, const std::string& name, int index, const std::string& value)
{
   auto [moment, place] = change_at(project, name, index);
   json::Value given = change_value(value);
   guarded(project, [&, moment = moment, place = place]
   {
      json::Object& changes = *edit_entry(project, kMethods, name).edit_child(kChanges);
      at(edit_objects(changes, moment), place)->set(kValue, given);
   });
}

void remove_change(const BattleProject& project, const std::string& name, int index)
{
   auto [moment, place] = change_at(project, name, index);
   guarded(project, [&, moment = moment, place = place]
   {
      json::Object& method = edit_entry(project, kMethods, name);
      json::Object& changes = *method.edit_child(kChanges);
      json::Array& list = *changes.edit_array(moment);
      int left = place;

      for (size_t i = 0; i < list.size(); i++)
      {
         // Entries that are no objects are not among the changes.
         if (list[i].object() != nullptr && left-- == 0)
         {
            list.remove_at(i);
            break;
         }
      }

      if (list.empty())
      {
         changes.remove(moment);
      }

      if (changes.empty())
      {
         method.remove(kChanges);
      }
   });
}

void set_script(const BattleProject& project, const std::string& event, const std::optional<std::string>& script)
{
   asked::choice(event, CallCompiler::events(), "event");

   if (all(project.data_of(kKey), kLists).empty())
   {
      deny("the structure has no contact lists: add one first");
   }

   if (script && is_filled(*script))
   {
      asked::choice(script, field_actions::script_names(project), "script", kNoneYet);
   }

   guarded(project, [&]
   {
      json::Object& section = live_section(project);
      const json::Object* now = section.child(CallCompiler::kScripts);
      json::Object kept_scripts;

      for (const std::string& one : CallCompiler::events())
      {
         std::string started = one == event ? script.value_or("") : now != nullptr ? now->text_or(one, "") : "";
         put(kept_scripts, one, is_filled(started) ? json::Value(started) : json::Value());
      }

      put(section, CallCompiler::kScripts,
          kept_scripts.empty() ? json::Value() : json::Value(std::move(kept_scripts)));
   });
}

// -- Names of other data ----------------------------------------------------------------------------------------------

std::vector<WordHolder> expressions(const LiveData& data)
{
   json::Object* section = data.child(kKey);
   std::vector<WordHolder> found;

   if (section == nullptr)
   {
      return found;
   }

   const std::vector<std::string>& words = CallCompiler::records();
   std::set<std::string> records(words.begin(), words.end());
   auto add = [&](json::Object* holder, const std::string& key, const std::string& label)
   {
      if (holder != nullptr && holder->text(key) != nullptr)
      {
         found.push_back({holder, key, label, records});
      }
   };

   for (json::Object* one : edit_objects(*section, kLists))
   {
      add(one, kAccepts, place_of_entry(kLists, *one) + kAccepts);
   }

   for (json::Object* one : edit_objects(*section, kMethods))
   {
      std::string where = place_of_entry(kMethods, *one);

      for (const std::string& row : kExpressionRows)
      {
         auto place = parts().find(row);
         bool is_part = place != parts().end();
         add(is_part ? edit_part_at(*one, place->second.path) : one, is_part ? place->second.key : row, where + row);
      }

      if (json::Object* changes = one->edit_child(kChanges))
      {
         for (const std::string& moment : changes->keys())
         {
            for (json::Object* row : edit_objects(*changes, moment))
            {
               add(row, kValue, message(where, moment, " ", battles::shown(row->get(kRole))));
            }
         }
      }
   }

   return found;
}

std::vector<std::string> follow_role(const LiveData& data, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   json::Object* section = data.child(kKey);

   for (json::Object* one : section != nullptr ? edit_objects(*section, kMethods) : std::vector<json::Object*>())
   {
      json::Object* changes = one->edit_child(kChanges);

      for (const std::string& moment : changes != nullptr ? changes->keys() : std::vector<std::string>())
      {
         for (json::Object* row : edit_objects(*changes, moment))
         {
            follower.follow(row, kRole, message(place_of_entry(kMethods, *one), kChanges, ".", moment));
         }
      }
   }

   return follower.found;
}

std::vector<std::string> follow_step_effect(const LiveData& data, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   json::Object* section = data.child(kKey);

   for (json::Object* one : section != nullptr ? edit_objects(*section, kMethods) : std::vector<json::Object*>())
   {
      follower.follow(one, kCheck, place_of_entry(kMethods, *one) + kCheck);
   }

   return follower.found;
}

std::vector<std::string> follow_script(const LiveData& data, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   json::Object* section = data.child(kKey);
   json::Object* scripts = section != nullptr ? section->edit_child(CallCompiler::kScripts) : nullptr;

   for (const std::string& key : scripts != nullptr ? scripts->keys() : std::vector<std::string>())
   {
      follower.follow(scripts, key, message(kKey, ".", CallCompiler::kScripts, ".", key));
   }

   return follower.found;
}

} // namespace jasper::battle_edits::calls
