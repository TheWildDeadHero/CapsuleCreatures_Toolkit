/// @file
/// See battle_references.h.
#include "battles/battle_references.h"

#include "battles/battle_kinds.h"
#include "battles/content/ai_edits.h"
#include "battles/content/growth_edits.h"
#include "battles/content/learnsets.h"
#include "battles/follower.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/categories.h"
#include "battles/structure/chart.h"
#include "battles/structure/combine_words.h"
#include "battles/structure/recruit.h"
#include "battles/structure/structure_words.h"
#include "bestiaries/bestiary_uses.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/stat_compiler.h"
#include "compilers/battles/unowned_items.h"

namespace jasper::battle_edits::battle_references
{

namespace
{

using battle_kinds::kItems;
using battle_kinds::kMoves;
using battle_kinds::kParties;
using battle_kinds::kSpecies;

constexpr const char* kMembers = "members";
constexpr const char* kForms = "forms";
constexpr const char* kRules = "rules";
constexpr const char* kImmune = "immune_types";
constexpr const char* kLearnset = "learnset";
constexpr const char* kBestiarySchema = "capsule.bestiary/1";

const std::vector<std::string>& type_tables()
{
   static const std::vector<std::string> kTables = {battles::stat_compiler::kCategoryByTypeKey, categories::kHitKey};
   return kTables;
}

/// Walks the manifests' own fields, kind by kind.
class Walker : public Follower
{
public:
   using Visit = std::function<void(const std::string& label, json::Object& one)>;
   using Uses = std::vector<std::string> (*)(json::Object&, const std::string&, const std::string&, const NewName&);

   Walker(const BattleProject& project, const std::string& old, const NewName& name)
      : Follower(old, name), project_(project), data_(project.live())
   {
   }

   void walk(const std::string& kind);

private:
   void types();
   void categories();
   void moves();
   void species();
   void items();

   /// The game's bestiary names creatures and moves of the battle too.
   void bestiary(const std::string& label, Uses uses);
   void each(const std::string& list, const std::string& noun, const Visit& visit);
   void members(const Visit& visit);

   /// The species' own list, and that of each of its forms.
   void each_form(const std::string& key);

   Visit one(const std::string& key);
   Visit list(const std::string& key);

   const BattleProject& project_;
   LiveData data_;
};

void Walker::walk(const std::string& kind)
{
   if (kind == battle_kinds::kTypes)
   {
      types();
   }
   else if (kind == battle_kinds::kCategories)
   {
      categories();
   }
   else if (kind == kMoves)
   {
      moves();
   }
   else if (kind == kSpecies)
   {
      species();
   }
   else if (kind == battle_kinds::kPassives)
   {
      each_form(kind);
   }
   else if (kind == kItems)
   {
      items();
   }
   else if (kind == battle_kinds::kTraits)
   {
      members(one("trait"));
   }
   else if (kind == battle_kinds::kPresenters)
   {
      each(kParties, "party", list(kind));
   }
}

Walker::Visit Walker::one(const std::string& key)
{
   return [this, key](const std::string& label, json::Object& entry) { follow(&entry, key, label); };
}

Walker::Visit Walker::list(const std::string& key)
{
   return [this, key](const std::string& label, json::Object& entry) { follow_list(&entry, key, label); };
}

void Walker::types()
{
   each(kMoves, "move", one("type"));
   each_form("types");
   each(battle_kinds::kStatuses, "status", [this](const std::string& label, json::Object& entry)
   {
      follow_list(&entry, kImmune, label);
      follow(&entry, "thawed_by_hit", label);
   });
   each(battle_kinds::kWeathers, "weather", list(kImmune));

   if (chart::follow_type(project_, old(), name()))
   {
      found.push_back(chart::kKey);
   }

   for (const std::string& table : type_tables())
   {
      json::Object* rule = data_.child(table);

      if (rule != nullptr && rule->contains(old()))
      {
         found.push_back(table);

         if (name())
         {
            rename_key(*rule, old(), *name());
         }
      }
   }
}

void Walker::categories()
{
   each(kMoves, "move", one("category"));

   if (json::Object* rules = data_.child(kRules))
   {
      follow(rules->edit_child("self_hit"), "category", "rules.self_hit.category");
   }

   for (const std::string& table : type_tables())
   {
      json::Object* rule = data_.child(table);

      for (const std::string& type : rule != nullptr ? rule->keys() : std::vector<std::string>())
      {
         follow(rule, type, table + " " + type);
      }
   }
}

void Walker::moves()
{
   each(kSpecies, "species", [this](const std::string& label, json::Object& entry)
   {
      json::Array* learned = entry.edit_array(kLearnset);

      for (size_t i = 0; learned != nullptr && i < learned->size(); i++)
      {
         const json::Array* row = (*learned)[i].array();

         if (row != nullptr && row->size() == battles::kPair && (*row)[1].is(old()))
         {
            found.push_back(label + " learnset");
            learned->edit(i).edit_array()->edit(1) = json::Value(now());
         }
      }
   });
   members(list(kMoves));
   follow(data_.child(kRules), "fallback_move", "rules.fallback_move");

   for (const std::string key : {learnsets::kTeachable, "combine_moves"})
   {
      each(kSpecies, "species", [this, &key](const std::string& label, json::Object& entry)
      {
         follow_list(&entry, key, label + " " + key);
      });
   }

   bestiary("Rename move " + old(), bestiary_uses::of_move);
}

void Walker::species()
{
   members(one("species"));
   bestiary("Rename species " + old(), bestiary_uses::of_species);
   growth_edits::follow_species(data_, *this);
}

void Walker::items()
{
   constexpr const char* kItem = "item";
   members(one(kItem));
   each(kSpecies, "species", [&](const std::string& label, json::Object& entry)
   {
      for (json::Object* row : edit_objects(entry, battles::UnownedItems::kKey))
      {
         follow(row, kItem, message(label, " ", battles::UnownedItems::kKey));
      }
   });
   each("shops", "shop", list(kItems));
   growth_edits::follow_item(data_, *this);
   each(kParties, "party", [this](const std::string& label, json::Object& entry)
   {
      follow_list(&entry, kItems, label + " items");
   });
   ai_edits::follow_item(project_, *this);
}

void Walker::bestiary(const std::string& label, Uses uses)
{
   std::optional<std::filesystem::path> path =
      name() == old() ? std::nullopt : bestiary_uses::file_for(project_.battle().path(), project_.workspace());

   if (!path)
   {
      return;
   }

   std::shared_ptr<Document> document = project_.follower(*path, kBestiarySchema);
   std::string file = path->filename().string();
   json::Object copy = document->data();
   std::vector<std::string> places = uses(copy, file, old(), std::nullopt);
   append(found, places);

   if (name() && !places.empty())
   {
      document->edit(label, [&] { uses(document->edit_data(), file, old(), name()); });
   }
}

void Walker::each(const std::string& list, const std::string& noun, const Visit& visit)
{
   for (json::Object* entry : data_.objects(list))
   {
      visit(noun + " " + battles::shown(entry->get(kName)), *entry);
   }
}

void Walker::members(const Visit& visit)
{
   each(kParties, "party", [&](const std::string& label, json::Object& party)
   {
      for (json::Object* member : edit_objects(party, kMembers))
      {
         visit(label, *member);
      }
   });
}

void Walker::each_form(const std::string& key)
{
   each(kSpecies, "species", [&](const std::string& label, json::Object& entry)
   {
      follow_list(&entry, key, label);

      for (json::Object* form : edit_objects(entry, kForms))
      {
         follow_list(form, key, label + " form " + battles::shown(form->get(kName)));
      }
   });
}

} // namespace

std::vector<std::string> follow(const BattleProject& project, const std::string& kind, const std::string& old,
                                const NewName& name)
{
   Walker walker(project, old, name);
   walker.walk(kind);
   std::vector<std::string>& found = walker.found;

   if (kind == kMoves)
   {
      append(found, structure_words::follow_move(project.live(), old, name));
   }
   else if (kind == battle_kinds::kPassives)
   {
      append(found, structure_words::follow_passive(project.live(), old, name));
   }
   else if (kind == kItems)
   {
      append(found, structure_words::follow_item(project.live(), old, name));
   }
   else if (kind == battle_kinds::kStatuses && recruit::follow_status(project, old, name))
   {
      found.push_back("recruit: status_bonus");
   }

   append(found, combine_words::follow_entry(project.live(), kind, old, name));

   if (battle_kinds::of(kind).is_logic)
   {
      append(found, logic_references::follow(project, {kind}, old, name));
   }

   if (project.plugins())
   {
      append(found, project.plugins()(kind, old, name, message("Rename ", battle_kinds::singular(kind), " ", old)));
   }

   return found;
}

} // namespace jasper::battle_edits::battle_references
