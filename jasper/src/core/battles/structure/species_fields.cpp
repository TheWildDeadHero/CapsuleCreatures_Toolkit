/// @file
/// See species_fields.h.
#include "battles/structure/species_fields.h"

#include <algorithm>

#include "battles/battle_kinds.h"
#include "battles/follower.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/combine_words.h"
#include "battles/structure/generation.h"
#include "battles/structure/named_list.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/recruit.h"
#include "battles/structure/structure_words.h"
#include "battles/structure/transformation.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/species_compiler.h"
#include "text.h"

namespace jasper::battle_edits
{

int64_t FieldInfo::max() const
{
   return species_fields::top_of(width);
}

namespace species_fields
{

namespace
{

using battle_kinds::kSpecies;
using battles::species_compiler::kMaxFieldBits;
using battles::species_compiler::kMaxFields;

constexpr const char* kOwn = "fields";
constexpr const char* kRename = "Rename species field";

const NamedList& list()
{
   static const NamedList kList = {kKey, "species field", kMaxFields, [](const BattleProject& project)
   {
      battles::species_compiler::compile_fields(project.data_of(kKey).get(kKey), "structure");
   }};
   return kList;
}

std::vector<std::string> in_logic(const BattleProject& project, const std::string& name)
{
   return logic_references::per_owner(logic_references::follow(project, {kKey}, name));
}

std::vector<const json::Object*> species(const BattleProject& project)
{
   return project.battle().data().objects(kSpecies);
}

std::vector<json::Object*> edit_species(const BattleProject& project)
{
   return edit_objects(project.battle().edit_data(), kSpecies);
}

const json::Object& species_entry(const BattleProject& project, const std::string& name)
{
   const json::Object* found = named(project.battle().data(), kSpecies, name);

   if (found == nullptr)
   {
      deny("no species ", json::repr(name));
   }

   return *found;
}

/// A field; throws DocumentError without it.
const json::Object& needed(const BattleProject& project, const std::string& name)
{
   const json::Object* found = contains(names(project), name) ? named(project.data_of(kKey), kKey, name) : nullptr;

   if (found == nullptr)
   {
      deny("no species field ", json::repr(name), " (fields: ", or_none(names(project)), ")");
   }

   return *found;
}

std::string check_name(const BattleProject& project, const std::string& name,
                       const std::optional<std::string>& current)
{
   std::string given = trimmed(name);

   if (!battles::is_identifier(given))
   {
      deny("a species field's name is a lower-case identifier (got ", json::repr(given), ")");
   }

   if (given != current && contains(names(project), given))
   {
      deny("there is already a species field ", json::repr(given));
   }

   return given;
}

void check_width(int64_t width)
{
   if (width < 1 || width > kMaxFieldBits)
   {
      deny("a species field is 1 to ", kMaxFieldBits, " bits wide, got ", width);
   }
}

void check_value(const json::Value& value, const json::Value& width, const std::string& what)
{
   const int64_t* number = value.integer();

   if (value.text() == nullptr && (number == nullptr || *number < 0 || *number > top_of(width)))
   {
      deny(what, ": 0 to ", top_of(width), " (", battles::shown(width), " bits), got ", json::repr(value));
   }
}

void check_named(const std::string& value, const std::string& name, const std::vector<std::string>& names)
{
   if (!contains(names, value))
   {
      deny(json::repr(value), " is not a value of ", json::repr(name), " (",
           names.empty() ? "none named" : join(names, ", "), ")");
   }
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

int64_t top_of(const json::Value& width)
{
   const int64_t* given = width.integer();
   int64_t bits = given != nullptr && *given > 0 && *given <= kMaxFieldBits ? *given : kMaxFieldBits;
   return (int64_t{1} << bits) - 1;
}

std::vector<FieldInfo> all(const BattleProject& project)
{
   return mapped(list().all(project), [](const json::Object* one)
   {
      return FieldInfo{one->text_or(kName, ""), one->get(kWidth), one->get(kDefault, 0), one->contains(kDefault),
                       one->texts(kValues)};
   });
}

std::vector<std::string> names(const BattleProject& project)
{
   return list().names(project);
}

std::vector<std::string> users(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> found;

   for (const json::Object* one : species(project))
   {
      const json::Object* own = one->child(kOwn);

      if (own != nullptr && own->contains(name))
      {
         found.push_back("species " + battles::shown(one->get(kName)));
      }
   }

   return found;
}

std::vector<std::string> readers(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> found = generation::field_readers(project, name);
   append(found, in_logic(project, name));
   append(found, combine_words::follow_species_field(project.live(), name, std::nullopt));
   return found;
}

std::vector<FieldValue> values_of(const BattleProject& project, const std::string& species)
{
   static const json::Object kNothing;
   const json::Object* own = species_entry(project, species).child(kOwn);
   const json::Object& given = own != nullptr ? *own : kNothing;
   return mapped(all(project), [&](const FieldInfo& field)
   {
      return FieldValue{field, given.get(field.name, field.usual), given.contains(field.name)};
   });
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add(const BattleProject& project, const std::string& name, int64_t width, std::optional<int64_t> usual,
         std::optional<int> at)
{
   std::string given = check_name(project, name, std::nullopt);
   check_width(width);

   if (count_of(names(project)) >= kMaxFields)
   {
      deny("at most ", kMaxFields, " species fields (the engine's limit)");
   }

   json::Object one = {{kName, given}, {kWidth, width}};

   if (usual)
   {
      check_value(*usual, width, given + " default");
      one.set(kDefault, *usual);
   }

   list().insert(project, one, at);
}

std::vector<std::string> remove(const BattleProject& project, const std::string& name)
{
   needed(project, name);
   auto refuse = [&](const std::vector<std::string>& found, const std::string& why)
   {
      if (!found.empty())
      {
         deny("species field ", json::repr(name), " ", why, join(found, ", "));
      }
   };
   refuse(generation::field_readers(project, name), "is read by the derived expression of ");
   refuse(in_logic(project, name), "is read by effect logic: ");
   refuse(structure_words::follow_species_field(project.live(), name, std::nullopt), "is read by the field rules: ");
   refuse(combine_words::follow_species_field(project.live(), name, std::nullopt),
          "is read by the combination methods: ");
   refuse(nurseries::follow_species_field(project.live(), name, std::nullopt), "is named by ");
   std::vector<std::string> lost = users(project, name);
   list().change(project, [&]
   {
      for (json::Object* one : edit_species(project))
      {
         json::Object* own = one->edit_child(kOwn);

         if (own != nullptr && own->remove(name) && own->empty())
         {
            one->remove(kOwn);
         }
      }

      json::Array& all = project.live(kKey).array_or_new(kKey);
      all.remove_at(static_cast<size_t>(place_of_named(all, name)));
   });
   return lost;
}

int rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   needed(project, old);
   std::string now = check_name(project, name, old);
   int count = 0;

   if (now == old)
   {
      return 0;
   }

   list().change(project, [&]
   {
      for (json::Object* one : edit_species(project))
      {
         json::Object* own = one->edit_child(kOwn);

         if (own != nullptr && own->contains(old))
         {
            rename_key(*own, old, now);
            count++;
         }
      }

      list().edit_entry(project, old).set(kName, now);
      count += count_of(logic_references::follow(project, {kKey}, old, now, kRename));
      count += count_of(structure_words::follow_species_field(project.live(), old, now));
      count += count_of(combine_words::follow_species_field(project.live(), old, now));
      count += count_of(nurseries::follow_species_field(project.live(), old, now));
      count += generation::rename_field(project, old, now);
      count += recruit::follow_field(project, old, now) ? 1 : 0;
      count += transformation::follow_field(project, old, now);
   });
   return count;
}

void move(const BattleProject& project, const std::string& name, int by)
{
   needed(project, name);
   list().move(project, name, by);
}

void set_width(const BattleProject& project, const std::string& name, int64_t width)
{
   const json::Object& one = needed(project, name);
   check_width(width);
   check_value(one.get(kDefault, 0), width, name + " default");

   for (const json::Object* entry : species(project))
   {
      const json::Object* own = entry->child(kOwn);

      if (own != nullptr && own->contains(name))
      {
         check_value(own->get(name), width, message("species ", battles::shown(entry->get(kName)), " ", name));
      }
   }

   list().change_entry(project, name, [&](json::Object& live) { live.set(kWidth, width); });
}

void set_default(const BattleProject& project, const std::string& name, const json::Value& value)
{
   const json::Object& one = needed(project, name);

   if (value.text() != nullptr)
   {
      check_named(*value.text(), name, one.texts(kValues));
   }
   else if (!value.is_null())
   {
      check_value(value, one.get(kWidth), name + " default");
   }

   list().change_entry(project, name, [&](json::Object& live)
   {
      put(live, kDefault, value == json::Value(0) ? json::Value() : value);
   });
}

void set_value(const BattleProject& project, const std::string& species, const std::string& name,
               const json::Value& value)
{
   needed(project, name);
   std::vector<FieldInfo> fields = all(project);
   const FieldInfo& field = *std::ranges::find(fields, name, &FieldInfo::name);

   if (value.text() != nullptr)
   {
      check_named(*value.text(), name, field.values);
   }
   else if (!value.is_null())
   {
      check_value(value, field.width, message("species ", species, " ", name));
   }

   species_entry(project, species);
   list().change(project, [&]
   {
      json::Object& one = *edit_named(project.battle().edit_data(), kSpecies, species);
      json::Object own = one.child(kOwn) != nullptr ? *one.child(kOwn) : json::Object();
      put(own, name, value == field.usual ? json::Value() : value);
      put(one, kOwn, own.empty() ? json::Value() : json::Value(std::move(own)));
   });
}

void set_values(const BattleProject& project, const std::string& name, const std::vector<std::string>& values)
{
   needed(project, name);
   list().change_entry(project, name, [&](json::Object& live)
   {
      put(live, kValues, values.empty() ? json::Value() : json::Value(json::Array::of(values)));
   });
}

int rename_value(const BattleProject& project, const std::string& name, const std::string& old,
                 const std::string& value)
{
   std::vector<std::string> values = needed(project, name).texts(kValues);
   std::string now = trimmed(value);
   check_named(old, name, values);

   if (now.empty() || (now != old && contains(values, now)))
   {
      deny("a value name of its own, got ", json::repr(now));
   }

   int count = 0;
   list().change(project, [&]
   {
      Follower follower(old, now);
      Follower in_field(old, now);
      json::Object& one = list().edit_entry(project, name);
      in_field.follow_list(&one, kValues, "");
      follower.follow(&one, kDefault, "");

      for (json::Object* entry : edit_species(project))
      {
         follower.follow(entry->edit_child(kOwn), name, "");
      }

      count = count_of(follower.found) +
              count_of(combine_words::follow_field_value(project.live(), name, old, now));
   });
   return count;
}

} // namespace species_fields
} // namespace jasper::battle_edits
