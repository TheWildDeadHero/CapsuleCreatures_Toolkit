/// @file
/// See record.h.
#include "battles/structure/record.h"

#include <algorithm>

#include "battles/battle_kinds.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/generation.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/structure/record_transfer.h"
#include "battles/structure/recruit.h"
#include "battles/structure/resources.h"
#include "battles/structure/stats.h"
#include "battles/structure/structure_words.h"
#include "battles/structure/transformation.h"
#include "battles/targets.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/generation_compiler.h"
#include "compilers/battles/rules_compiler.h"
#include "text.h"

namespace jasper::battle_edits
{

std::optional<int64_t> RoleRow::bits() const
{
   return !width || !count ? std::nullopt : std::optional(is_stored ? *width * *count : 0);
}

std::string RoleRow::kind() const
{
   return is_unknown ? "unknown" : is_custom ? "custom" : "engine";
}

namespace record
{

namespace
{

using battles::CountRule;
using battles::EngineRole;
using battles::RecordLayout;
namespace layouts = battles::layout_compiler;

constexpr const char* kCustom = "custom";
constexpr const char* kRoles = "roles";
constexpr const char* kRole = "role";
constexpr const char* kStored = "stored";
constexpr const char* kPartyMax = "party_max";

/// Limits that only the platforms' own checks go below.
const battles::PlatformLimits& unlimited()
{
   static const battles::PlatformLimits kLimits = []
   {
      battles::PlatformLimits limits = battles::PlatformLimits::kUsual;
      limits.max_record_bytes = battles::kU16Max;
      limits.max_party_size = 0;

      for (const std::string& platform : battles::PlatformLimits::platforms())
      {
         limits.max_party_size = std::max(limits.max_party_size, battles::PlatformLimits::of(platform).max_party_size);
      }

      return limits;
   }();
   return kLimits;
}

std::optional<int64_t> number_in(const json::Value& value)
{
   return value.integer() != nullptr ? std::optional(*value.integer()) : std::nullopt;
}

int64_t highest_of(int64_t width)
{
   return (int64_t{1} << width) - 1;
}

const json::Array& listed(const BattleProject& project)
{
   static const json::Array kNothing;
   const json::Object& data = project.data_of(kKey);
   const json::Object* layout = data.child(kKey);
   const json::Array* list = layout != nullptr ? layout->array(kRoles) : data.array(kKey);
   return list != nullptr ? *list : kNothing;
}

json::Array& entries(const BattleProject& project)
{
   return object_form(project).array_or_new(kRoles);
}

std::optional<std::string> name_of(const json::Value& entry)
{
   const json::Object* one = entry.object();
   const json::Value& name = one == nullptr ? entry : one->contains(kCustom) ? one->get(kCustom) : one->get(kRole);
   return name.text() != nullptr ? std::optional(*name.text()) : std::nullopt;
}

bool is_custom(const json::Value& entry)
{
   return entry.object() != nullptr
             ? entry.object()->contains(kCustom)
             : entry.text() != nullptr && contains(RecordLayout::retired_roles(), *entry.text());
}

bool is_stored(const json::Value& entry)
{
   const json::Object* one = entry.object();
   return one == nullptr || !one->contains(kCustom) || !(one->get(kStored) == json::Value(false));
}

const EngineRole* engine_role(const std::string& name)
{
   auto found = std::ranges::find(RecordLayout::engine_roles(), name, &EngineRole::name);
   return found != RecordLayout::engine_roles().end() ? &*found : nullptr;
}

/// The place of a role; throws DocumentError without it.
int needed(const BattleProject& project, const std::string& name)
{
   int place = place_of_first(listed(project), [&](const json::Value& one) { return name_of(one) == name; });

   if (place < 0)
   {
      deny("the record holds no role ", json::repr(name), " (roles: ", or_none(role_names(project)), ")");
   }

   return place;
}

const json::Value& entry_at(const BattleProject& project, int place)
{
   return listed(project)[static_cast<size_t>(place)];
}

/// A custom role to change. A bare former name becomes the custom role of its old shape.
json::Object& custom_entry(const BattleProject& project, int place)
{
   json::Value& entry = entries(project).edit(static_cast<size_t>(place));

   if (const std::string* name = entry.text())
   {
      const EngineRole& former = *engine_role(*name);
      json::Object made = {{kCustom, *name}, {kWidth, former.width}};
      put(made, kCount, former.count == 1 ? json::Value() : json::Value(former.count));
      entry = std::move(made);
   }

   return *entry.edit_object();
}

int64_t setting(const BattleProject& project, const std::string& key, int64_t usual)
{
   const json::Object* layout = project.data_of(kKey).child(kKey);
   return layout != nullptr ? layout->integer(key, usual) : usual;
}

void put_in_order(json::Object& layout)
{
   for (const char* key : {kRoles, kMoveSlots, kPartySize})
   {
      if (layout.contains(key))
      {
         put_first(layout, key, json::Value(layout.get(key)));
      }
   }
}

void set_setting(const BattleProject& project, const std::string& key, const json::Value& value)
{
   json::Object& layout = object_form(project);
   layout.set(key, value);
   put_in_order(layout);
}

std::string check_name(const BattleProject& project, const std::string& name,
                       const std::optional<std::string>& current)
{
   std::string given = trimmed(name);

   if (!battles::is_identifier(given))
   {
      deny("a custom role's name is a lower-case identifier (got ", json::repr(given), ")");
   }

   if (contains(RecordLayout::role_names(), given) && !contains(RecordLayout::retired_roles(), given))
   {
      deny(json::repr(given), " is an engine role (add it as one)");
   }

   if (given != current && contains(role_names(project), given))
   {
      deny("the record already holds a role ", json::repr(given));
   }

   return given;
}

/// Refuses a change while entries are larger than it allows.
void refuse_larger(std::vector<std::string> over, const std::string& why)
{
   if (!over.empty())
   {
      over.resize(std::min(over.size(), kShownUsers));
      deny(join(over, ", "), why);
   }
}

void set_engine(const BattleProject& project, int place, const EngineRole& engine, const std::string& key,
                const json::Value& value)
{
   std::string name = json::repr(engine.name);

   if (key == kDefault)
   {
      deny(name, " is an engine role: only custom roles have a default here");
   }

   if (key == kWidth && !value.is_null())
   {
      if (!engine.max_width)
      {
         deny("the width of role ", name, " is fixed (", engine.width, " bits)");
      }

      within(value, 1, *engine.max_width, engine.name + " width");
   }

   if (key == kCount && !value.is_null())
   {
      if (!engine.max_count)
      {
         deny("the count of role ", name, " is fixed by the layout (",
              engine.rule == CountRule::Move ? kMoveSlots : engine.rule == CountRule::Stat ? "the stats" : "1", ")");
      }

      within(value, 1, *engine.max_count, engine.name + " count");
   }

   json::Value& entry = entries(project).edit(static_cast<size_t>(place));
   json::Object one = entry.object() != nullptr ? *entry.object() : json::Object{{kRole, engine.name}};
   put(one, key, value);
   bool is_plain = one.size() == 1 && one.contains(kRole);
   entry = is_plain ? json::Value(engine.name) : json::Value(std::move(one));
}

void set_custom(json::Object& one, const std::string& key, const json::Value& value)
{
   std::optional<int64_t> width = number_in(one.get(kWidth));

   if (key == kWidth)
   {
      if (value.is_null())
      {
         deny("a custom role needs a width (1-", layouts::kMaxRoleBits, " bits)");
      }

      width = within(value, 1, layouts::kMaxRoleBits, kWidth);
      std::optional<int64_t> usual = number_in(one.get(kDefault));

      if (usual && *usual > highest_of(*width))
      {
         deny("the default ", *usual, " does not fit in ", *width, " bits");
      }
   }

   if (key == kCount && !value.is_null())
   {
      within(value, 1, layouts::kMaxCustomCount, kCount);
   }

   if (key == kDefault && !value.is_null())
   {
      within(value, 0, highest_of(width.value_or(layouts::kMaxRoleBits)), kDefault);
   }

   put(one, key, value);
}

RoleRow custom_row(const json::Value& entry, const std::string& name)
{
   const json::Object* given = entry.object();
   bool is_former = given == nullptr;
   const EngineRole* former = is_former ? engine_role(name) : nullptr;
   RoleRow row = {.index = 0, .name = name, .is_custom = true, .is_former = is_former, .is_stored = is_stored(entry)};
   row.max_width = layouts::kMaxRoleBits;
   row.can_set_width = true;
   row.max_count = layouts::kMaxCustomCount;
   row.can_set_count = true;
   row.width = is_former ? std::optional<int64_t>(former->width) : number_in(given->get(kWidth));
   row.count = is_former ? std::optional<int64_t>(former->count) : number_in(given->get(kCount, 1));
   row.usual = is_former ? std::optional<int64_t>(0) : number_in(given->get(kDefault, 0));
   return row;
}

RoleRow engine_row(const BattleProject& project, const json::Value& entry, const EngineRole& engine)
{
   static const json::Object kNothing;
   const json::Object& given = entry.object() != nullptr ? *entry.object() : kNothing;
   RoleRow row = {.index = 0, .name = engine.name};
   row.id = RecordLayout::number_of(engine.name);
   row.width = number_in(given.get(kWidth, engine.width));
   row.max_width = engine.max_width.value_or(engine.width);
   row.can_set_width = engine.max_width.has_value();
   row.rule = engine.rule;
   row.can_set_count = engine.max_count.has_value();
   row.max_count = engine.max_count.value_or(engine.count);
   row.count = engine.rule == CountRule::Stat ? std::optional<int64_t>(count_of(stats::names(project)))
               : engine.rule == CountRule::Move ? std::optional(move_slots(project))
                                                : number_in(given.get(kCount, engine.count));
   return row;
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

bool states(const BattleProject& project, const std::string& key)
{
   const json::Object* layout = project.data_of(kKey).child(kKey);
   return layout != nullptr && layout->get(key).integer() != nullptr;
}

int64_t move_slots(const BattleProject& project)
{
   return setting(project, kMoveSlots, layouts::kDefaultMoveSlots);
}

int64_t party_size(const BattleProject& project)
{
   return setting(project, kPartySize, layouts::kDefaultPartySize);
}

int64_t max_party_size(const std::vector<std::string>& targets)
{
   return targets::least(targets::or_usual(targets), &battles::PlatformLimits::max_party_size);
}

std::vector<std::string> role_names(const BattleProject& project)
{
   std::vector<std::string> found;

   for (const json::Value& one : listed(project))
   {
      if (std::optional<std::string> name = name_of(one))
      {
         found.push_back(*name);
      }
   }

   return found;
}

std::vector<std::string> free_roles(const BattleProject& project)
{
   return without(without(RecordLayout::role_names(), RecordLayout::retired_roles()), role_names(project));
}

CompiledLayout compile(const BattleProject& project)
{
   return compile(project.data_of(kKey).get(kKey), count_of(stats::names(project)));
}

CompiledLayout compile(const json::Value& layout, int stats)
{
   try
   {
      return {.layout = layouts::compile(manifests::strip(layout), kKey, unlimited(), stats)};
   }
   catch (const ManifestError& error)
   {
      return {.problem = error.what()};
   }
}

std::vector<RoleRow> rows(const BattleProject& project)
{
   const json::Array& list = listed(project);
   auto stored = static_cast<int>(std::ranges::count_if(list, [](const json::Value& one)
   {
      return is_custom(one) && is_stored(one);
   }));
   int next_stored = RecordLayout::kFirstCustom;
   int next_unstored = RecordLayout::kFirstCustom + stored;
   std::vector<RoleRow> found;

   for (const json::Value& one : list)
   {
      std::string name = name_of(one).value_or("");
      const EngineRole* engine = engine_role(name);
      RoleRow row = {.index = 0, .name = name, .is_unknown = true};

      if (is_custom(one))
      {
         row = custom_row(one, name);
         row.id = row.is_stored ? next_stored++ : next_unstored++;
      }
      else if (engine != nullptr)
      {
         row = engine_row(project, one, *engine);
      }

      row.index = count_of(found);
      row.is_required = !row.is_unknown && contains(layouts::required_roles(), name);
      found.push_back(std::move(row));
   }

   return found;
}

std::vector<std::string> unstored_roles(const BattleProject& project)
{
   return mapped(kept(rows(project), [](const RoleRow& row) { return !row.is_stored; }), &RoleRow::name);
}

int64_t role_max(const BattleProject& project, const std::string& name)
{
   if (std::optional<RecordLayout> layout = compile(project).layout)
   {
      return layout->highest_value(name);
   }

   std::vector<RoleRow> all = rows(project);
   auto found = std::ranges::find(all, name, &RoleRow::name);
   const EngineRole* engine = engine_role(name);
   int64_t width = found != all.end() && found->width ? *found->width
                   : engine != nullptr ? engine->width : layouts::kMaxRoleBits;
   return highest_of(width);
}

std::vector<std::pair<std::string, int64_t>> stat_inputs(const BattleProject& project)
{
   std::vector<std::string> held = role_names(project);
   std::vector<std::pair<std::string, int64_t>> found;

   for (const auto& [input, role] : battles::rules_compiler::stat_input_roles())
   {
      if (contains(held, role))
      {
         found.emplace_back(input, role_max(project, role));
      }
   }

   return found;
}

void check_stat_input(const BattleProject& project, const std::string& input, const std::vector<int64_t>& values)
{
   const auto& roles = battles::rules_compiler::stat_input_roles();
   auto role = std::ranges::find(roles, input, [](const auto& one) { return one.first; });
   int64_t most = role_max(project, role->second);

   for (int64_t value : values)
   {
      if (value < 0 || value > most)
      {
         deny(input, ": 0 to ", most, " (the record layout's ", role->second, " width), got ", value);
      }
   }
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void set_move_slots(const BattleProject& project, const json::Value& value)
{
   int64_t count = within(value, 1, layouts::kMaxMoveSlots, kMoveSlots);

   if (count == move_slots(project) && states(project, kMoveSlots))
   {
      return;
   }

   std::vector<std::string> over;

   for (const json::Object* party : project.data_of(battle_kinds::kParties).objects(battle_kinds::kParties))
   {
      const json::Array* members = party->array("members");

      for (size_t i = 0; members != nullptr && i < members->size(); i++)
      {
         const json::Object* member = (*members)[i].object();
         const json::Array* moves = member != nullptr ? member->array("moves") : nullptr;

         if (moves != nullptr && static_cast<int64_t>(moves->size()) > count)
         {
            over.push_back(message(battles::shown(party->get(kName)), " member ", i + 1));
         }
      }
   }

   refuse_larger(over, message(" name(s) more than ", count, " moves"));
   kept_compiling(project, [&] { set_setting(project, kMoveSlots, value); });
}

void set_party_size(const BattleProject& project, const json::Value& value, const std::vector<std::string>& targets)
{
   int64_t size = within(value, 1, max_party_size(targets),
                         message(kPartySize, " (on ", join(targets::or_usual(targets), ", "), ")"));

   if (size == party_size(project) && states(project, kPartySize))
   {
      return;
   }

   std::vector<std::string> over;

   for (const json::Object* party : project.data_of(battle_kinds::kParties).objects(battle_kinds::kParties))
   {
      const json::Array* members = party->array("members");

      if (members != nullptr && static_cast<int64_t>(members->size()) > size)
      {
         over.push_back(battles::shown(party->get(kName)));
      }
   }

   for (const json::Object* format : project.data_of(battle_kinds::kFormats).objects(battle_kinds::kFormats))
   {
      if (format->integer(kPartyMax, 0) > size)
      {
         over.push_back(message("format ", battles::shown(format->get(kName)), " (", kPartyMax, ")"));
      }
   }

   refuse_larger(over, message(": larger than a party of ", size));
   kept_compiling(project, [&] { set_setting(project, kPartySize, value); });
}

void add_engine_role(const BattleProject& project, const std::string& name, std::optional<int> at)
{
   if (contains(RecordLayout::retired_roles(), name))
   {
      deny(json::repr(name), " is a custom role now (add it as a custom role)");
   }

   if (!contains(RecordLayout::role_names(), name))
   {
      deny("unknown engine role ", json::repr(name), " (engine roles: ",
           join(without(RecordLayout::role_names(), RecordLayout::retired_roles()), ", "), ")");
   }

   if (contains(role_names(project), name))
   {
      deny("the record already holds ", json::repr(name));
   }

   kept_compiling(project, [&] { insert_entry(entries(project), name, at); });
}

void add_custom_role(const BattleProject& project, const NewRole& wanted)
{
   std::string name = check_name(project, wanted.name, std::nullopt);

   if (std::ranges::count_if(listed(project), is_custom) >= layouts::kMaxCustomRoles)
   {
      deny("at most ", layouts::kMaxCustomRoles, " custom roles");
   }

   int64_t width = within(wanted.width, 1, layouts::kMaxRoleBits, kWidth);
   json::Object one = {{kCustom, name}, {kWidth, width}};

   if (!wanted.count.is_null())
   {
      one.set(kCount, within(wanted.count, 1, layouts::kMaxCustomCount, kCount));
   }

   if (!wanted.usual.is_null())
   {
      one.set(kDefault, within(wanted.usual, 0, highest_of(width), kDefault));
   }

   kept_compiling(project, [&] { insert_entry(entries(project), one, wanted.at); });
}

void remove(const BattleProject& project, const std::string& name)
{
   int place = needed(project, name);

   if (contains(layouts::required_roles(), name))
   {
      deny("battles need the role ", json::repr(name));
   }

   if (std::vector<std::string> held = resources::of_role(project, name); !held.empty())
   {
      deny("role ", json::repr(name), " holds ", join(held, ", "), ": change that on the Resources page first");
   }

   std::vector<std::string> users = logic_references::per_owner(logic_references::follow(project, {kRoles}, name));
   append(users, structure_words::follow_role(project.live(), name, std::nullopt));

   if (!users.empty())
   {
      users.resize(std::min(users.size(), kShownUsers));
      deny("role ", json::repr(name), " is still used by: ", join(users, ", "));
   }

   generation::drop_role(project, name, is_custom(entry_at(project, place)));
   kept_compiling(project, [&] { entries(project).remove_at(static_cast<size_t>(place)); });
   record_transfer::drop_role(project, name);
}

void move_to(const BattleProject& project, const std::string& name, int to)
{
   int from = needed(project, name);
   int place = std::clamp(to, 0, static_cast<int>(listed(project).size()) - 1);

   if (place != from)
   {
      kept_compiling(project, [&] { place_entry(entries(project), from, place); });
   }
}

void move(const BattleProject& project, const std::string& name, int by)
{
   int to = needed(project, name) + by;

   if (to >= 0 && to < static_cast<int>(listed(project).size()))
   {
      move_to(project, name, to);
   }
}

void rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   int place = needed(project, old);

   if (!is_custom(entry_at(project, place)))
   {
      deny(json::repr(old), " is an engine role: its name is fixed");
   }

   std::string now = check_name(project, name, old);

   if (now == old)
   {
      return;
   }

   std::optional<RecordLayout> before = compile(project).layout;
   kept_compiling(project, [&]
   {
      custom_entry(project, place).set(kCustom, now);
      resources::rename_role(project, old, now);
      recruit::follow_role(project, old, now);
      transformation::follow_role(project, old, now);
      structure_words::follow_role(project.live(), old, now);
   });
   generation::rename_role(project, old, now, before);
   logic_references::follow(project, {kRoles}, old, now, "Rename role");
}

void set(const BattleProject& project, const std::string& name, const std::string& key, const json::Value& value)
{
   int place = needed(project, name);
   const EngineRole* engine = engine_role(name);

   if (is_custom(entry_at(project, place)))
   {
      kept_compiling(project, [&] { set_custom(custom_entry(project, place), key, value); });
   }
   else if (engine != nullptr)
   {
      kept_compiling(project, [&] { set_engine(project, place, *engine, key, value); });
   }
   else
   {
      deny("unknown role ", json::repr(name));
   }
}

std::optional<std::string> stored_problem(const BattleProject& project, const std::string& name)
{
   const std::vector<std::string>& allowed = battles::generation_compiler::unstored_ways();
   const json::Array& entries = generation::entries(project);
   std::vector<std::string> ways = mapped(generation::fillers(project, name), [&](int place)
   {
      return generation::way_of(entries[static_cast<size_t>(place)]).value_or("None");
   });

   if (ways.size() == 1 && contains(allowed, ways[0]))
   {
      return std::nullopt;
   }

   return message("role ", json::repr(name), " is computed on read when unstored: give it exactly one ",
                  join(allowed, " or "), " generation entry first (Progression page; it has ",
                  ways.empty() ? "none" : join(ways, ", "), ")");
}

void set_stored(const BattleProject& project, const std::string& name, bool stored)
{
   int place = needed(project, name);

   if (!is_custom(entry_at(project, place)))
   {
      deny(json::repr(name), " is an engine role: the record always holds it");
   }

   if (is_stored(entry_at(project, place)) == stored)
   {
      return;
   }

   if (!stored)
   {
      if (std::optional<std::string> problem = stored_problem(project, name))
      {
         throw DocumentError(*problem);
      }
   }

   std::optional<std::string> before = generation::problem_of(project, generation::kKey);
   kept_compiling(project, [&]
   {
      put(custom_entry(project, place), kStored, stored ? json::Value() : json::Value(false));
   });

   if (!before)
   {
      if (std::optional<std::string> now = generation::problem_of(project, generation::kKey))
      {
         throw DocumentError(*now);
      }
   }
}

json::Object& object_form(const BattleProject& project)
{
   json::Object& data = project.live(kKey);

   if (data.child(kKey) == nullptr)
   {
      json::Array roles = data.array(kKey) != nullptr ? *data.array(kKey) : json::Array();
      data.set(kKey, json::Object{{kPartySize, party_size(project)}, {kMoveSlots, move_slots(project)},
                                  {kRoles, std::move(roles)}});
   }
   else if (!states(project, kPartySize) || !states(project, kMoveSlots))
   {
      int64_t party = party_size(project);
      int64_t slots = move_slots(project);
      json::Object& layout = *data.edit_child(kKey);
      layout.set(kPartySize, party);
      layout.set(kMoveSlots, slots);
      put_in_order(layout);
   }

   return *data.edit_child(kKey);
}

void kept_compiling(const BattleProject& project, const std::function<void()>& change)
{
   keep_valid([&] { return compile(project).problem; }, change);
}

} // namespace record
} // namespace jasper::battle_edits
