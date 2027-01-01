/// @file
/// See record_transfer.h.
#include "battles/structure/record_transfer.h"

#include "battles/structure/named_list.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "files.h"
#include "text.h"

namespace jasper::battle_edits
{

bool LayoutReport::is_hash_changed() const
{
   return hash && saved_hash && *hash != *saved_hash;
}

namespace record_transfer
{

namespace
{

using battles::CountRule;

/// The section, or null.
const json::Object* given_in(const BattleProject& project)
{
   const json::Object* layout = project.data_of(record::kKey).child(record::kKey);
   return layout != nullptr ? layout->child(kDefaults) : nullptr;
}

/// Changes the section, when there is one, and takes an empty one away.
void change(const BattleProject& project, const std::function<void(json::Object&)>& change)
{
   if (given_in(project) != nullptr)
   {
      json::Object& layout = *project.live(record::kKey).edit_child(record::kKey);
      change(*layout.edit_child(kDefaults));

      if (layout.child(kDefaults)->empty())
      {
         layout.remove(kDefaults);
      }
   }
}

std::optional<uint32_t> saved_hash(const BattleProject& project)
{
   try
   {
      if (!is_there(project.structure().path()))
      {
         return std::nullopt;
      }

      json::Object saved = json::load(project.structure().path());
      CompiledLayout compiled = record::compile(saved.get(record::kKey), count_of(saved.objects(stats::kKey)));
      return compiled.layout ? std::optional(compiled.layout->hash) : std::nullopt;
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

} // namespace

std::string text_of(const BattleProject& project, const RoleRow& row, bool has_values)
{
   if (row.is_unknown)
   {
      return "-";
   }

   if (!row.is_stored)
   {
      return "(computed on read: not transferred)";
   }

   if (row.is_custom)
   {
      return message("role:", row.name,
                     has_values ? " " + hash_text(battles::layout_compiler::role_key(row.name)) : "");
   }

   return row.rule == CountRule::Stat ? battles::listed(mapped(stats::rows(project), &StatRow::transfer), "-")
                                      : "by ID";
}

std::string hash_text(const std::optional<uint32_t>& value)
{
   return value ? hex_text(*value) : "?";
}

LayoutReport report(const BattleProject& project, const std::vector<std::string>& targets)
{
   CompiledLayout compiled = record::compile(project);
   int64_t party = record::party_size(project);
   LayoutReport made = {.problem = compiled.problem, .saved_hash = saved_hash(project)};

   if (compiled.layout)
   {
      made.bytes = compiled.layout->bytes;
      made.bits = compiled.layout->bits;
      made.hash = compiled.layout->hash;
   }

   for (const std::string& target : targets)
   {
      battles::PlatformLimits limits = battles::PlatformLimits::of(target);

      if (made.bytes)
      {
         made.budgets.push_back({target, *made.bytes, limits.max_record_bytes});

         if (*made.bytes > limits.max_record_bytes)
         {
            made.problems.push_back(message(target, ": the record needs ", *made.bytes,
                                            " bytes, the engine stores at most ", limits.max_record_bytes));
         }
      }

      if (party > limits.max_party_size)
      {
         made.problems.push_back(message(target, ": a party of ", party, ", the engine holds at most ",
                                         limits.max_party_size));
      }
   }

   return made;
}

std::vector<std::string> per_stat_roles(const BattleProject& project)
{
   return mapped(kept(record::rows(project), [](const RoleRow& row)
   {
      return !row.is_custom && row.rule == CountRule::Stat;
   }), &RoleRow::name);
}

std::vector<TransferDefaultRow> defaults(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object* section = given_in(project);
   const json::Object& given = section != nullptr ? *section : kNothing;
   std::vector<std::string> roles = per_stat_roles(project);

   return mapped(stats::names(project), [&](const std::string& stat)
   {
      const json::Value& value = given.get(stat);
      const json::Object* own = value.object();
      TransferDefaultRow row = {stat, {}, given.contains(stat), own == nullptr};

      for (const std::string& role : roles)
      {
         int64_t all = value.integer() != nullptr ? *value.integer() : 0;
         row.values.emplace_back(role, own != nullptr ? own->integer(role, 0) : all);
      }

      return row;
   });
}

void set_default(const BattleProject& project, const std::string& stat, const json::Value& value,
                 const std::optional<std::string>& role)
{
   if (!contains(stats::names(project), stat))
   {
      deny("no stat ", json::repr(stat));
   }

   std::vector<std::string> roles = per_stat_roles(project);

   if (role && !contains(roles, *role))
   {
      deny(json::repr(*role), " is no per-stat role of the layout (", or_none(roles), ")");
   }

   for (const std::string& one : role ? std::vector{*role} : roles)
   {
      if (!value.is_null())
      {
         within(value, 0, record::role_max(project, one), message(kDefaults, ".", stat, ".", one));
      }
   }

   record::kept_compiling(project, [&]
   {
      json::Object& layout = record::object_form(project);
      json::Object& given = layout.child_or_new(kDefaults);

      if (!role)
      {
         put(given, stat, value);
      }
      else
      {
         const json::Value& now = given.get(stat);
         json::Object own = now.object() != nullptr ? *now.object() : json::Object();

         if (now.integer() != nullptr)
         {
            for (const std::string& one : roles)
            {
               own.set(one, now);
            }
         }

         put(own, *role, value);
         put(given, stat, own.empty() ? json::Value() : json::Value(std::move(own)));
      }

      if (given.empty())
      {
         layout.remove(kDefaults);
      }
   });
}

void rename_stat(const BattleProject& project, const std::string& old, const std::string& name)
{
   change(project, [&](json::Object& given)
   {
      if (given.contains(old))
      {
         json::Value value = given.get(old);
         given.remove(old);
         given.set(name, std::move(value));
      }
   });
}

void drop_stat(const BattleProject& project, const std::string& name)
{
   change(project, [&](json::Object& given) { given.remove(name); });
}

void drop_role(const BattleProject& project, const std::string& role)
{
   change(project, [&](json::Object& given)
   {
      for (const std::string& stat : given.keys())
      {
         json::Object* own = given.edit_child(stat);

         if (own != nullptr && own->remove(role) && own->empty())
         {
            given.remove(stat);
         }
      }
   });
}

} // namespace record_transfer
} // namespace jasper::battle_edits
