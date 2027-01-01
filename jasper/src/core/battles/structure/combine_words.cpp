/// @file
/// See combine_words.h.
#include "battles/structure/combine_words.h"

#include <set>

#include "battles/battle_kinds.h"
#include "battles/follower.h"
#include "battles/structure/calls.h"
#include "battles/structure/nurseries.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/value_scope.h"
#include "text.h"

namespace jasper::battle_edits::combine_words
{

namespace
{

using battles::CombineCompiler;
using battles::ValueScope;

constexpr const char* kMethods = CombineCompiler::kKey;
constexpr const char* kTypeKey = "type";

std::string shown_role(const json::Object& slot)
{
   const json::Value& role = slot.get(kRole);
   return role.is_null() ? std::string() : battles::shown(role);
}

/// What the place of something in a method starts with.
std::string place_in(const json::Object& method)
{
   return message(kMethods, " ", battles::shown(method.get(kName)), ": ");
}

/// A name as expressions write it behind a prefix.
std::string word_of(const char* prefix, const std::string& name)
{
   return prefix + lowered(battles::ident(name));
}

/// Something with expressions: a method, or the nurseries or calls together.
struct Reader
{
   json::Object* method;                      ///< Null for the nurseries and calls.
   std::set<std::string> records;             ///< The words that stand for a creature.
   std::vector<WordHolder> expressions;
   std::vector<WordHolder> conditions = {};

   /// The words that stand for a creature or a species.
   std::set<std::string> part_records() const
   {
      std::set<std::string> found = records;
      found.insert({ValueScope::kCandidate, ValueScope::kResult});
      return found;
   }
};

Reader reader_of(json::Object& method)
{
   std::vector<std::string> names = roles(method);
   return {.method = &method, .records = {names.begin(), names.end()}, .expressions = expressions(method),
           .conditions = conditions(method)};
}

std::vector<Reader> readers(const LiveData& data)
{
   std::vector<Reader> found;

   for (json::Object* method : data.objects(kMethods))
   {
      found.push_back(reader_of(*method));
   }

   for (std::vector<WordHolder>& own : std::vector{nurseries::expressions(data), calls::expressions(data)})
   {
      if (!own.empty())
      {
         std::set<std::string> records = own[0].records;
         found.push_back({.method = nullptr, .records = std::move(records), .expressions = std::move(own)});
      }
   }

   return found;
}

/// Replaces words in the texts of a reader.
/// @param with_conditions  whether its conditions are texts to look at too
/// @return the places that have a word the renaming knows
std::vector<std::string> rewrite(const Reader& reader, const structure_words::Renaming& renamed, bool writes,
                                 bool with_conditions)
{
   std::vector<WordHolder> holders = reader.expressions;

   if (with_conditions)
   {
      append(holders, reader.conditions);
   }

   std::vector<std::string> found;

   for (const WordHolder& one : holders)
   {
      bool is_found = false;
      std::string text = structure_words::with_words(*one.holder->text(one.key), [&](const std::string& word)
      {
         std::optional<std::string> now = renamed(word);
         is_found = is_found || now.has_value();
         return now.value_or(word);
      });

      if (is_found)
      {
         found.push_back(one.label);

         if (writes)
         {
            one.holder->set(one.key, text);
         }
      }
   }

   return found;
}

/// A word's parts around its first point; the second is empty without one.
struct Dotted
{
   explicit Dotted(const std::string& word) :
      record(split_once(word, '.').first), part(split_once(word, '.').second),
      has_point(word.find('.') != std::string::npos)
   {
   }

   std::string record;
   std::string part;
   bool has_point;
};

/// Renames a whole word.
std::vector<std::string> follow_word(const LiveData& data, const std::string& old, const NewName& name)
{
   std::vector<std::string> found;

   for (const Reader& reader : readers(data))
   {
      append(found, rewrite(reader, [&](const std::string& word)
      {
         return word == old ? std::optional(name.value_or(old)) : std::nullopt;
      }, name.has_value(), true));
   }

   return found;
}

/// Renames what stands behind the point of a creature's word.
/// @param with_species  whether the words of species count too
std::vector<std::string> follow_part(const LiveData& data, const std::string& old, const NewName& name,
                                     bool with_species)
{
   std::vector<std::string> found;

   for (const Reader& reader : readers(data))
   {
      std::set<std::string> records = with_species ? reader.part_records() : reader.records;
      append(found, rewrite(reader, [&](const std::string& word)
      {
         Dotted dotted(word);
         bool is_it = dotted.has_point && dotted.part == old && records.contains(dotted.record);
         return is_it ? std::optional(dotted.record + "." + name.value_or(old)) : std::nullopt;
      }, name.has_value(), false));
   }

   return found;
}

/// Renames the question whether something has a type.
std::vector<std::string> follow_has_type(const LiveData& data, const std::string& old, const NewName& name)
{
   std::string from = ValueScope::type_word(old);
   std::string to = ValueScope::type_word(name.value_or(old));
   std::vector<std::string> found;

   for (const Reader& reader : readers(data))
   {
      std::set<std::string> records = reader.part_records();
      append(found, rewrite(reader, [&](const std::string& word) -> std::optional<std::string>
      {
         if (word == from)
         {
            return to;
         }

         Dotted dotted(word);
         bool is_it = dotted.has_point && dotted.part == from && records.contains(dotted.record);
         return is_it ? std::optional(dotted.record + "." + to) : std::nullopt;
      }, name.has_value(), true));
   }

   return found;
}

/// Follows a name in the recipes' conditions on an input.
void follow_recipes(Follower& follower, json::Object& method, std::string_view key)
{
   std::vector<json::Object*> all = edit_rules(method);

   for (size_t i = 0; i < all.size(); i++)
   {
      for (json::Object* matcher : edit_objects(*all[i], kRecipe))
      {
         follower.follow(matcher, key, message(place_in(method), "rule ", i, " ", kRecipe));
      }
   }
}

/// Follows a name in the cells of the tables that are looked up by a key.
void follow_cells(Follower& follower, json::Object& method, std::string_view key)
{
   for (const auto& [name, table] : edit_tables(method))
   {
      json::Array* cells = table->get(kKey).is(key) ? table->edit_array(kCells) : nullptr;

      for (size_t i = 0; cells != nullptr && i < cells->size(); i++)
      {
         const json::Array* given = (*cells)[i].array();

         if (given == nullptr || !given->contains(follower.old()))
         {
            continue;
         }

         follower.found.push_back(message(place_in(method), "table ", name));

         if (follower.name())
         {
            json::Array& cell = *cells->edit(i).edit_array();

            for (json::Value& value : cell.edit_all())
            {
               value = value.is(follower.old()) ? json::Value(*follower.name()) : value;
            }
         }
      }
   }
}

void follow_species(Follower& follower, json::Object& method)
{
   std::vector<json::Object*> all = edit_rules(method);

   for (size_t i = 0; i < all.size(); i++)
   {
      std::string place = message(place_in(method), "rule ", i, " ");
      follower.follow_list(all[i], kRecipe, place + kRecipe);
      follower.follow(all[i], kResult, place + kResult);
   }
}

void follow_item(Follower& follower, json::Object& method)
{
   std::vector<json::Object*> all = edit_slots(method);

   for (size_t i = 0; i < all.size(); i++)
   {
      if (!contains(items(*all[i]), follower.old()))
      {
         continue;
      }

      follower.found.push_back(message(place_in(method), "slot ", i, " ", CombineCompiler::kItem));

      if (!follower.name())
      {
         continue;
      }

      if (json::Array* list = all[i]->edit_array(CombineCompiler::kItem))
      {
         for (json::Value& value : list->edit_all())
         {
            value = value.is(follower.old()) ? json::Value(*follower.name()) : value;
         }
      }
      else
      {
         all[i]->set(CombineCompiler::kItem, *follower.name());
      }
   }

   follow_recipes(follower, method, CombineCompiler::kItem);
}

} // namespace

std::vector<const json::Object*> slots(const json::Object& method)
{
   const json::Object* inputs = method.child(kInputs);
   return inputs != nullptr ? inputs->objects(kSlots) : std::vector<const json::Object*>();
}

std::vector<json::Object*> edit_slots(json::Object& method)
{
   json::Object* inputs = method.edit_child(kInputs);
   return inputs != nullptr ? edit_objects(*inputs, kSlots) : std::vector<json::Object*>();
}

std::vector<const json::Object*> rules(const json::Object& method)
{
   return method.objects(kResults);
}

std::vector<json::Object*> edit_rules(json::Object& method)
{
   return edit_objects(method, kResults);
}

std::vector<std::pair<std::string, const json::Object*>> tables(const json::Object& method)
{
   std::vector<std::pair<std::string, const json::Object*>> found;
   const json::Object* all = method.child(kTables);

   for (const std::string& name : all != nullptr ? all->keys() : std::vector<std::string>())
   {
      if (const json::Object* table = all->child(name))
      {
         found.emplace_back(name, table);
      }
   }

   return found;
}

std::vector<std::pair<std::string, json::Object*>> edit_tables(json::Object& method)
{
   std::vector<std::pair<std::string, json::Object*>> found;
   json::Object* all = method.edit_child(kTables);

   for (const std::string& name : all != nullptr ? all->keys() : std::vector<std::string>())
   {
      if (json::Object* table = all->edit_child(name))
      {
         found.emplace_back(name, table);
      }
   }

   return found;
}

std::vector<const json::Object*> lists(const json::Object& method)
{
   return method.objects(CombineCompiler::kLists);
}

std::vector<json::Object*> edit_lists(json::Object& method)
{
   return edit_objects(method, CombineCompiler::kLists);
}

std::vector<const json::Object*> sources(const json::Object& method)
{
   const json::Object* moves = method.child(kMoves);
   return moves != nullptr ? moves->objects(kSources) : std::vector<const json::Object*>();
}

std::vector<json::Object*> edit_sources(json::Object& method)
{
   json::Object* moves = method.edit_child(kMoves);
   return moves != nullptr ? edit_objects(*moves, kSources) : std::vector<json::Object*>();
}

std::vector<std::string> roles(const json::Object& method)
{
   return mapped(slots(method), [](const json::Object* slot) { return shown_role(*slot); });
}

std::vector<std::string> record_roles(const json::Object& method)
{
   std::vector<std::string> found;

   for (const json::Object* slot : slots(method))
   {
      if (!is_item_slot(*slot))
      {
         found.push_back(shown_role(*slot));
      }
   }

   return found;
}

bool is_item_slot(const json::Object& slot)
{
   return slot.contains(CombineCompiler::kItem);
}

std::vector<std::string> items(const json::Object& slot)
{
   const json::Value& given = slot.get(CombineCompiler::kItem);

   if (const json::Array* list = given.array())
   {
      return mapped(*list, [](const json::Value& item) { return battles::shown(item); });
   }

   return given.is_null() ? std::vector<std::string>() : std::vector<std::string>{battles::shown(given)};
}

std::vector<WordHolder> conditions(json::Object& method)
{
   std::vector<WordHolder> found;
   std::vector<json::Object*> all_slots = edit_slots(method);

   for (size_t i = 0; i < all_slots.size(); i++)
   {
      if (all_slots[i]->text(kRequires) != nullptr)
      {
         found.push_back({.holder = all_slots[i], .key = kRequires,
                          .label = message(place_in(method), "slot ", i, " ", kRequires)});
      }
   }

   std::vector<json::Object*> all_rules = edit_rules(method);

   for (size_t i = 0; i < all_rules.size(); i++)
   {
      json::Array* recipe = all_rules[i]->edit_array(kRecipe);

      for (size_t k = 0; recipe != nullptr && k < recipe->size(); k++)
      {
         const json::Object* matcher = (*recipe)[k].object();

         if (matcher != nullptr && matcher->text(kWhen) != nullptr)
         {
            found.push_back({.holder = recipe->edit(k).edit_object(), .key = kWhen,
                             .label = message(place_in(method), "rule ", i, " input ", k, " ", kWhen)});
         }
      }
   }

   return found;
}

std::vector<WordHolder> expressions(json::Object& method)
{
   std::vector<std::string> names = roles(method);
   std::set<std::string> records(names.begin(), names.end());
   std::string where = place_in(method);
   std::vector<WordHolder> found;

   auto add = [&](json::Object* holder, const char* key, const std::string& label)
   {
      if (holder != nullptr && holder->text(key) != nullptr)
      {
         found.push_back({.holder = holder, .key = key, .label = where + label, .records = records});
      }
   };

   std::vector<json::Object*> all_slots = edit_slots(method);

   for (size_t i = 0; i < all_slots.size(); i++)
   {
      add(all_slots[i], CombineCompiler::kQuantity, message("slot ", i, " ", CombineCompiler::kQuantity));
   }

   add(method.edit_child("odds"), kValue, "odds");
   add(method.edit_child("fee"), kValue, "fee");
   add(&method, "level", "level");
   std::vector<json::Object*> all_rules = edit_rules(method);

   for (size_t i = 0; i < all_rules.size(); i++)
   {
      std::string rule = message("rule ", i, " ");

      for (const char* key : {kWhen, "expression", "weight"})
      {
         add(all_rules[i], key, rule + key);
      }

      add(all_rules[i]->edit_child("chance"), kValue, rule + "chance");
      add(all_rules[i], kPick, rule + kPick);
      add(all_rules[i]->edit_child(kPick), "where", rule + kPick);
   }

   for (json::Object* list : edit_lists(method))
   {
      add(list, kAmount, message("list ", battles::shown(list->get(kRole)), " ", kAmount));
   }

   return found;
}

std::vector<std::string> follow_entry(const LiveData& data, const std::string& kind, const std::string& old,
                                      const NewName& name)
{
   bool is_type = kind == battle_kinds::kTypes;
   bool is_species = kind == battle_kinds::kSpecies;
   Follower follower(old, name);

   for (json::Object* method : data.objects(kMethods))
   {
      if (kind == battle_kinds::kItems)
      {
         follow_item(follower, *method);
      }
      else if (is_species)
      {
         follow_species(follower, *method);
      }
      else if (is_type)
      {
         follow_recipes(follower, *method, kTypeKey);
         follow_cells(follower, *method, kTypeKey);
      }
   }

   if (is_species || is_type)
   {
      const char* prefix = is_species ? ValueScope::kSpeciesWord : ValueScope::kTypeWord;
      append(follower.found, follow_word(data, word_of(prefix, old),
                                         name ? std::optional(word_of(prefix, *name)) : std::nullopt));
   }

   if (is_type)
   {
      append(follower.found, follow_has_type(data, old, name));
   }

   return follower.found;
}

std::vector<std::string> follow_species_field(const LiveData& data, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   follower.found = follow_part(data, old, name, true);

   for (const Reader& reader : readers(data))
   {
      std::set<std::string> parts = reader.part_records();
      append(follower.found, rewrite(reader, [&](const std::string& word)
      {
         // A named value of the field: FIELD.VALUE
         Dotted dotted(word);
         bool is_it = dotted.has_point && dotted.record == old && !parts.contains(old);
         return is_it ? std::optional(name.value_or(old) + "." + dotted.part) : std::nullopt;
      }, name.has_value(), true));

      if (reader.method == nullptr)
      {
         continue;
      }

      std::string where = place_in(*reader.method);

      for (const auto& [table_name, table] : edit_tables(*reader.method))
      {
         follower.follow(table, kKey, message(where, "table ", table_name, " ", kKey));
      }

      std::vector<json::Object*> all = edit_rules(*reader.method);

      for (size_t i = 0; i < all.size(); i++)
      {
         for (json::Object* matcher : edit_objects(*all[i], kRecipe))
         {
            if (!matcher->contains(old))
            {
               continue;
            }

            follower.found.push_back(message(where, "rule ", i, " ", kRecipe));

            if (name)
            {
               json::Value value = matcher->get(old);
               matcher->remove(old);
               matcher->set(*name, std::move(value));
            }
         }

         follower.follow(all[i]->edit_child(kPick), kOrder, message(where, "rule ", i, " ", kPick, " ", kOrder));
      }
   }

   return follower.found;
}

std::vector<std::string> follow_field_value(const LiveData& data, const std::string& field, const std::string& old,
                                            const std::string& name)
{
   Follower follower(old, name);
   follower.found = follow_word(data, field + "." + old, field + "." + name);

   for (json::Object* method : data.objects(kMethods))
   {
      follow_cells(follower, *method, field);
      follow_recipes(follower, *method, field);
   }

   return follower.found;
}

std::vector<std::string> follow_role(const LiveData& data, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   std::vector<std::string> from = structure_words::role_words(old);
   std::vector<std::string> to = structure_words::role_words(name.value_or(old));

   for (size_t i = 0; i < from.size(); i++)
   {
      append(follower.found, follow_part(data, from[i], name ? std::optional(to[i]) : std::nullopt, false));
   }

   for (json::Object* method : data.objects(kMethods))
   {
      std::vector<json::Object*> all = edit_lists(*method);

      for (size_t i = 0; i < all.size(); i++)
      {
         std::string place = message(place_in(*method), "list ", i, " ");
         follower.follow(all[i], kRole, place + kRole);
         follower.follow(all[i], kAmounts, place + kAmounts);
      }
   }

   return follower.found;
}

std::vector<std::string> follow_context(const LiveData& data, const std::string& old, const NewName& name)
{
   return follow_word(data, old, name);
}

std::vector<std::string> rename_slot(json::Object& method, const std::string& old, const std::string& name)
{
   Reader reader = reader_of(method);
   return rewrite(reader, [&](const std::string& word)
   {
      Dotted dotted(word);
      return dotted.has_point && dotted.record == old ? std::optional(name + "." + dotted.part) : std::nullopt;
   }, true, false);
}

std::vector<std::string> rename_from(json::Object& method, const std::string& old, const std::string& name)
{
   constexpr const char* kFrom = "from";
   Follower follower(old, name);

   for (json::Object* source : edit_sources(method))
   {
      follower.follow(source, kFrom, message(place_in(method), "move source ", battles::shown(source->get("kind")),
                                             " from"));
   }

   for (json::Object* list : edit_lists(method))
   {
      follower.follow(list, kFrom, message(place_in(method), "list ", battles::shown(list->get(kRole)), " from"));
   }

   return follower.found;
}

} // namespace jasper::battle_edits::combine_words
