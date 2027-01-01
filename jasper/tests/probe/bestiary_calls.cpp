/// @file
/// A game's bestiary, for compare_bestiary.py.
#include <functional>
#include <map>

#include "bestiaries/bestiary.h"
#include "bestiaries/bestiary_edits.h"
#include "bestiaries/bestiary_texts.h"
#include "bestiaries/bestiary_uses.h"
#include "bestiaries/bestiary_views.h"
#include "calls.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_compiler.h"
#include "compilers/bestiaries/bestiary_names.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "edit_run.h"
#include "files.h"
#include "pages/engine_folder.h"
#include "shapes.h"
#include "worlds/world.h"

namespace jasper::probe
{

namespace
{

using namespace bestiaries;
namespace edits = bestiary_edits;
namespace texts = bestiary_texts;
namespace views = bestiary_views;

constexpr size_t kShownEntries = 4;
constexpr const char* kRefused = "refused";

/// An edit of a bestiary; gives what is compared.
using Edit = std::function<json::Value(Bestiary& bestiary, const Arguments& given)>;

/// The bestiary a request gives in place of the file's.
ManifestSources given_sources(const json::Object& request)
{
   ManifestSources sources;

   if (const json::Object* data = request.child("data"))
   {
      sources.documents.emplace(real_path(*request.text("path")), *data);
   }

   return sources;
}

std::optional<std::filesystem::path> path_in(const json::Object& request, const char* key)
{
   const std::string* path = request.text(key);
   return path != nullptr ? std::optional<std::filesystem::path>(*path) : std::nullopt;
}

/// What something gives, or why it is refused.
template <typename Work>
json::Value told(Work work)
{
   try
   {
      return work();
   }
   catch (const DocumentError& error)
   {
      return json::Object{{kRefused, error.what()}};
   }
}

json::Array texts_of(const std::vector<std::string>& given)
{
   return json::Array::of(given);
}

json::Value fraction_row(const Fraction& value)
{
   return json::Array{value.n, value.d};
}

// -- compiled ---------------------------------------------------------------------------------------------------------

json::Value place_rows(const std::vector<HabitatPlace>& places)
{
   return rows(places, [](const HabitatPlace& place)
   {
      return json::Array{place.area, int64_t{place.methods}, int64_t{place.conditions},
                         rows(place.shares, fraction_row), row(place.tiers)};
   });
}

json::Value habitat_row(const Habitat& found)
{
   auto entry_row = [](const EntryHabitat& one)
   {
      json::Value changes = one.changes ? json::Value(json::Array{row(one.changes->added), row(one.changes->removed)})
                                        : json::Value();
      return json::Array{place_rows(one.computed), place_rows(one.places), one.is_hidden(), changes};
   };
   return json::Array{rows(found.entries, entry_row), texts_of(found.methods), texts_of(found.conditions),
                      texts_of(found.tiers)};
}

json::Value reveal_row(const Reveal& reveal)
{
   return rows(reveal.rules, [](const RevealRule& rule)
   {
      return json::Array{row(rule.subjects), rows(rule.tests, [](const RevealTest& test)
      {
         return json::Array{test.kind, test.parameter, test.least};
      })};
   });
}

json::Value held_row(const HeldItems& held)
{
   return json::Array{held.out_of, rows(held.entries, [](const std::vector<EntryItem>& items)
   {
      return rows(items, [](const EntryItem& item)
      {
         return json::Array{item.item, item.number, item.share, item.chance.percent_text()};
      });
   })};
}

json::Value research_row(const Research& research)
{
   return json::Array{rows(research.tasks, [](const ResearchTask& task)
   {
      return json::Array{task.name, task.event, task.move ? json::Value(*task.move) : json::Value(), task.counter,
                         rows(task.steps, [](const ResearchStep& step)
                         {
                            return json::Array{step.least, step.points};
                         }),
                         task.entries ? json::Value(row(*task.entries)) : json::Value()};
   }), row(research.levels)};
}

json::Value places_row(const Places& places)
{
   auto area_row = [](const std::optional<WorldTree::Place>& place)
   {
      if (!place)
      {
         return json::Value();
      }

      bool is_subregion = place->kind == WorldTree::kSubregion;
      return json::Value(json::Array{is_subregion ? json::Value(place->index) : json::Value(),
                                     place->region ? json::Value(*place->region) : json::Value(), place->world,
                                     place->label()});
   };
   auto dex_row = [](const std::optional<WorldTree::Place>& place)
   {
      return place ? json::Value(json::Array{place->kind, place->index}) : json::Value();
   };
   return json::Array{rows(places.areas, area_row), rows(places.dexes, dex_row)};
}

json::Value parameter_row(const Parameter& one)
{
   return json::Array{one.name, one.is_saved, one.is_list, one.kind, one.bytes, one.is_signed, one.lowest, one.highest,
                      texts_of(one.choices), texts_of(one.flags), one.most_items, one.most_characters,
                      int64_t{one.save_key}};
}

json::Value dump(const bestiaries::Compiled& found)
{
   auto optional = [](const auto& part, auto show) { return part ? show(*part) : json::Value(); };

   return json::Object
   {
      {"entries", rows(found.entries, [](const Entry& one)
      {
         return json::Array{one.key, text_or_null(one.species)};
      })},
      {"dexes", rows(found.dexes, [](const Dex& one)
      {
         return json::Array{one.name, one.entries ? json::Value(row(*one.entries)) : json::Value(),
                            one.scope ? json::Value(json::Array{one.scope->first, one.scope->second}) : json::Value()};
      })},
      {"params", rows(found.parameters, parameter_row)},
      {"areas", rows(found.areas, [](const Area& one) { return json::Array{one.name, texts_of(one.maps)}; })},
      {"functions", rows(found.functions, [](const Function& one)
      {
         return json::Array{one.name, one.kind, rows(one.tiers, [](const RarityTier& tier)
         {
            return json::Array{tier.name, fraction_row(tier.least)};
         })};
      })},
      {"species", row(found.species)},
      {"values", rows(found.values, [](const std::vector<json::Value>& of) { return json::Array(of); })},
      {"habitat", optional(found.habitat, habitat_row)},
      {"reveal", optional(found.reveal, reveal_row)},
      {"held", optional(found.held_items, held_row)},
      {"research", optional(found.research, research_row)},
      {"places", optional(found.places, places_row)},
      {"names", texts_of(found.species_names)},
      {"warnings", texts_of(found.warnings)},
      {"save", found.save_bytes()},
   };
}

template <typename Numbers>
json::Object numbers_object(const Numbers& numbers)
{
   json::Object made;

   for (const auto& [name, number] : numbers)
   {
      made.set(name, number);
   }

   return made;
}

json::Object places_object(const std::vector<std::string>& names)
{
   json::Object made;

   for (const std::string& name : names)
   {
      made.set(name, index_of(names, name));
   }

   return made;
}

// -- what the panel shows ---------------------------------------------------------------------------------------------

json::Value shown(const Bestiary& bestiary)
{
   const std::optional<std::string> error = bestiary.compiled().error;

   return json::Array
   {
      text_or_null(error),
      rows(bestiary.notices(), [](const Bestiary::Notice& one) { return json::Array{one.is_error, one.text}; }),
      texts_of(bestiary.unplaced_maps()), texts_of(bestiary.subjects()), texts_of(bestiary.counters()),
      rows(bestiary.map_names(), [&](const std::string& map) { return texts_of(bestiary.areas_of_map(map)); }),
      rows(bestiary.reveal_rules(), [](const json::Object* rule) { return texts::format_when(rule->get(kWhen)); }),
      rows(bestiary.tiers(), [](const json::Object* tier) { return texts::format_share(tier->get(kMin)); }),
      rows(bestiary.entry_keys(), [&](const std::string& key)
      {
         return rows(names_in(bestiary.parameters()), [&](const std::string& parameter)
         {
            return texts::shown_value(bestiary, key, parameter);
         });
      }),
   };
}

json::Value view_row(const views::HabitatView& view)
{
   auto habitat_rows = [](const std::vector<views::HabitatRow>& given)
   {
      return rows(given, [](const views::HabitatRow& one)
      {
         return json::Array{one.area, texts_of(one.methods), texts_of(one.conditions), texts_of(one.tiers),
                            rows(one.shares, texts::percent)};
      });
   };
   return json::Array{habitat_rows(view.computed), habitat_rows(view.areas), texts_of(view.added),
                      texts_of(view.removed), view.is_hidden};
}

json::Value entry_row(const Bestiary& bestiary, const std::string& key, const views::CounterValues& counters)
{
   return json::Array
   {
      told([&]
      {
         std::optional<views::HabitatView> view = views::habitat(bestiary, key);
         return view ? view_row(*view) : json::Value();
      }),
      told([&]
      {
         json::Object tiers;

         for (const auto& [map, tier] : views::map_tiers(bestiary, key))
         {
            tiers.set(map, tier ? json::Value(*tier) : json::Value());
         }

         return json::Value(tiers);
      }),
      told([&]
      {
         std::optional<std::vector<EntryItem>> items = views::held_items(bestiary, key);
         return items ? json::Value(rows(*items, [&](const EntryItem& item)
         {
            return json::Array{item.item, item.chance.percent_text(), item.share, views::held_item_outcomes(bestiary)};
         })) : json::Value();
      }),
      told([&]
      {
         return json::Value(rows(views::dex_states(), [&](const std::string& state)
         {
            return rows(views::reveal_preview(bestiary, state, counters, key), [](const auto& one)
            {
               return json::Array{one.first, one.second};
            });
         }));
      }),
      told([&]
      {
         std::optional<views::ResearchView> view = views::research_preview(bestiary, key, counters);
         return view ? json::Value(json::Array{rows(view->tasks, [](const views::TaskProgress& task)
         {
            return json::Array{task.task, task.counter, task.value, task.reached, task.steps, task.points};
         }), view->points, view->level, view->levels}) : json::Value();
      }),
      told([&]
      {
         return json::Value(rows(views::habitat_levels(bestiary, key), [](const views::HabitatLevel& level)
         {
            return json::Array{level.kind, level.name, level.is_lived_in, texts_of(level.areas)};
         }));
      }),
      told([&]
      {
         json::Object labels;

         for (const auto& [area, label] : views::area_places(bestiary))
         {
            labels.set(area, label);
         }

         return json::Value(labels);
      }),
   };
}

// -- edits ------------------------------------------------------------------------------------------------------------

/// A place in a list, or nothing.
edits::Place place_in(const Arguments& given, size_t index)
{
   std::optional<int64_t> place = given.amount(index);
   return place ? std::optional(static_cast<int>(*place)) : std::nullopt;
}

edits::OptionalTexts texts_in(const Arguments& given, size_t index)
{
   return given[index].array() != nullptr ? std::optional(given.texts(index)) : std::nullopt;
}

json::Object fields_in(const Arguments& given, size_t index)
{
   return given[index].object() != nullptr ? *given[index].object() : json::Object();
}

/// A name that may be missing, which counts as empty.
std::string name_in(const Arguments& given, size_t index)
{
   return given.name(index).value_or("");
}

/// The settings of a task, from an argument on.
edits::TaskSettings task_settings(const Arguments& given, size_t first)
{
   enum Setting : size_t
   {
      kEventAt, kCounterAt, kStepsAt, kPointsAt, kMoveAt, kEntriesAt,
   };

   const json::Array* steps = given[first + kStepsAt].array();
   return {.event = given.name(first + kEventAt), .counter = given.name(first + kCounterAt),
           .steps = steps != nullptr ? std::optional(*steps) : std::nullopt, .points = given[first + kPointsAt],
           .move = given.name(first + kMoveAt), .entries = texts_in(given, first + kEntriesAt)};
}

/// An edit that gives nothing.
template <typename Work>
Edit quiet(Work work)
{
   return [work](Bestiary& b, const Arguments& given)
   {
      work(b, given);
      return json::Value();
   };
}

// The numbers here are the places of an edit's arguments.
const std::map<std::string, Edit>& entry_edits()
{
   static const std::map<std::string, Edit> kEdits = {
      {"add_entry", [](auto& b, auto& a) { return edits::add_entry(b, name_in(a, 0), a.name(1), place_in(a, 2)); }},
      {"remove_entry", quiet([](auto& b, auto& a) { edits::remove_entry(b, a.text(0)); })},
      {"move_entry", [](auto& b, auto& a) { return edits::move_entry(b, a.text(0), a.number(1)); }},
      {"set_entry", quiet([](auto& b, auto& a) { edits::set_entry(b, a.text(0), a.name(1), a.name(2), a.flag(3)); })},
      {"fill_entries", [](auto& b, auto&) { return texts_of(edits::fill_entries(b)); }},
      {"add_dex", quiet([](auto& b, auto& a) { edits::add_dex(b, name_in(a, 0), texts_in(a, 1)); })},
      {"remove_dex", quiet([](auto& b, auto& a) { edits::remove_dex(b, a.text(0)); })},
      {"rename_dex", quiet([](auto& b, auto& a) { edits::rename_dex(b, a.text(0), name_in(a, 1)); })},
      {"move_dex", [](auto& b, auto& a) { return edits::move_dex(b, a.text(0), a.number(1)); }},
      {"set_dex", quiet([](auto& b, auto& a) { edits::set_dex(b, a.text(0), texts_in(a, 1)); })},
      {"dex_add_entry",
       quiet([](auto& b, auto& a) { edits::add_to_dex(b, a.text(0), a.text(1), place_in(a, 2)); })},
      {"dex_remove_entry", quiet([](auto& b, auto& a) { edits::remove_from_dex(b, a.text(0), a.text(1)); })},
      {"dex_move_entry", [](auto& b, auto& a) { return edits::move_in_dex(b, a.text(0), a.text(1), a.number(2)); }},
   };
   return kEdits;
}

const std::map<std::string, Edit>& parameter_edits()
{
   static const std::map<std::string, Edit> kEdits = {
      {"add_param", quiet([](auto& b, auto& a)
      {
         edits::add_parameter(b, name_in(a, 0), a.text(1), fields_in(a, 2), place_in(a, 3));
      })},
      {"remove_param", [](auto& b, auto& a) { return edits::remove_parameter(b, a.text(0)); }},
      {"rename_param", [](auto& b, auto& a) { return edits::rename_parameter(b, a.text(0), name_in(a, 1)); }},
      {"move_param", [](auto& b, auto& a) { return edits::move_parameter(b, a.text(0), a.number(1)); }},
      {"set_param", [](auto& b, auto& a)
      {
         return edits::set_parameter(b, a.text(0), a.name(1), fields_in(a, 2), a.flag(3));
      }},
      {"set_value", quiet([](auto& b, auto& a) { edits::set_value(b, a.text(0), a.text(1), a[2]); })},
      {"add_area", quiet([](auto& b, auto& a) { edits::add_area(b, name_in(a, 0), a.texts(1)); })},
      {"remove_area", quiet([](auto& b, auto& a) { edits::remove_area(b, a.text(0)); })},
      {"rename_area", [](auto& b, auto& a) { return edits::rename_area(b, a.text(0), name_in(a, 1)); }},
      {"move_area", [](auto& b, auto& a) { return edits::move_area(b, a.text(0), a.number(1)); }},
      {"set_area_map", quiet([](auto& b, auto& a) { edits::set_area_map(b, a.text(0), a.text(1), a.flag(2)); })},
   };
   return kEdits;
}

const std::map<std::string, Edit>& function_edits()
{
   static const std::map<std::string, Edit> kEdits = {
      {"add_function", quiet([](auto& b, auto& a) { edits::add_function(b, name_in(a, 0), a.text(1)); })},
      {"remove_function", [](auto& b, auto& a) { return edits::remove_function(b, a.text(0)); }},
      {"rename_function", [](auto& b, auto& a) { return edits::rename_function(b, a.text(0), name_in(a, 1)); }},
      {"set_override", quiet([](auto& b, auto& a)
      {
         const bool* hidden = a[4].flag();
         edits::change_habitat(b, a.text(0), a.texts(1), a.texts(2), a.texts(3),
                               hidden != nullptr ? std::optional(*hidden) : std::nullopt);
      })},
      {"add_tier", quiet([](auto& b, auto& a)
      {
         edits::add_tier(b, name_in(a, 0), texts::parse_share(a.text(1)), place_in(a, 2));
      })},
      {"remove_tier", quiet([](auto& b, auto& a) { edits::remove_tier(b, a.text(0)); })},
      {"set_tier", quiet([](auto& b, auto& a)
      {
         edits::set_tier(b, a.text(0), a.name(1), a.name(2) ? texts::parse_share(a.text(2)) : json::Value());
      })},
      {"move_tier", [](auto& b, auto& a) { return edits::move_tier(b, a.text(0), a.number(1)); }},
      {"clear_tiers", [](auto& b, auto&) { return edits::clear_tiers(b); }},
      {"add_rule", [](auto& b, auto& a)
      {
         return edits::add_rule(b, a.texts(0), texts::parse_when(a.text(1)), place_in(a, 2));
      }},
      {"remove_rule", quiet([](auto& b, auto& a) { edits::remove_rule(b, a.number(0)); })},
      {"set_rule", quiet([](auto& b, auto& a)
      {
         edits::set_rule(b, a.number(0), texts_in(a, 1), a.name(2) ? texts::parse_when(a.text(2)) : json::Value());
      })},
      {"move_rule", [](auto& b, auto& a) { return edits::move_rule(b, a.number(0), a.number(1)); }},
      {"add_task",
       [](auto& b, auto& a) { return edits::add_task(b, name_in(a, 0), task_settings(a, 1), place_in(a, 7)); }},
      {"remove_task", quiet([](auto& b, auto& a) { edits::remove_task(b, a.text(0)); })},
      {"set_task", quiet([](auto& b, auto& a) { edits::set_task(b, a.text(0), a.name(1), task_settings(a, 2)); })},
      {"move_task", [](auto& b, auto& a) { return edits::move_task(b, a.text(0), a.number(1)); }},
      {"set_levels", quiet([](auto& b, auto& a) { edits::set_levels(b, *a[0].array()); })},
   };
   return kEdits;
}

const Edit& edit_named(const std::string& name)
{
   for (const std::map<std::string, Edit>* known : {&entry_edits(), &parameter_edits(), &function_edits()})
   {
      if (auto found = known->find(name); found != known->end())
      {
         return found->second;
      }
   }

   throw std::logic_error("no edit " + name);
}

EngineFinder engine_in(const json::Object& request)
{
   return [engine = std::filesystem::path(*request.text("engine"))] { return engine; };
}

} // namespace

json::Value compile_bestiary(const json::Object& request)
{
   CodePage page = engine_folder::default_page(*request.text("engine"));
   return dump(bestiaries::compile(*request.text("path"),
                                   {.world = path_in(request, "world"), .battle = path_in(request, "battle"),
                                    .page = page, .dex_entries = request.get("dex"),
                                    .sources = given_sources(request)}));
}

json::Value name_bestiary(const json::Object& request)
{
   bestiaries::Names found = bestiaries::Names::load(*request.text("path"), given_sources(request));
   const ScriptBestiary& scripts = found.scripts;

   return json::Object
   {
      {"entries", numbers_object(scripts.entries)},
      {"params", numbers_object(scripts.parameters)},
      {"save_params", texts_of(scripts.saved_parameters)},
      {"functions", numbers_object(scripts.functions)},
      {"areas", numbers_object(scripts.areas)},
      {"dexes", numbers_object(scripts.dexes)},
      {"tiers", places_object(found.tiers)},
      {"tasks", places_object(found.tasks)},
      {"ids", numbers_object(scripts.constants)},
   };
}

json::Value find_bestiary_uses(const json::Object& request)
{
   json::Object data = child(request, "data");
   const std::string& name = *request.text("name");
   const std::string* given = request.text("new");
   std::optional<std::string> new_name = given != nullptr ? std::optional(*given) : std::nullopt;
   json::Array species = texts_of(bestiary_uses::of_species(data, "b", name, new_name));
   json::Array moves = texts_of(bestiary_uses::of_move(data, "b", name, new_name));
   return json::Array{species, moves, data};
}

json::Value edit_bestiary(const json::Object& request)
{
   World world(*request.text("path"));
   std::unique_ptr<Bestiary> bestiary = Bestiary::for_world(world, engine_in(request));
   Document& document = bestiary->document();
   json::Array outcome;

   for (const json::Value& step : *request.array("edits"))
   {
      outcome.add(told([&]
      {
         json::Value result;
         document.edit("edit", [&]
         {
            result = edit_named(*(*step.array())[0].text())(*bestiary, Arguments(*step.array(), ""));
         });
         return result;
      }));
   }

   views::CounterValues counters;

   for (const auto& [name, value] : child(request, "counters"))
   {
      counters[name] = *value.integer();
   }

   std::vector<std::string> keys = bestiary->entry_keys();
   keys.resize(std::min(keys.size(), kShownEntries));
   outcome.add(shown(*bestiary));
   outcome.add(rows(keys, [&](const std::string& key) { return entry_row(*bestiary, key, counters); }));
   world.save_all();
   return outcome;
}

json::Value create_bestiary(const json::Object& request)
{
   World world(*request.text("path"));
   auto create = [&]
   {
      return told([&]
      {
         json::Value result;
         world.file().edit("edit", [&] { result = shown(*Bestiary::create(world, engine_in(request))); });
         return result;
      });
   };
   json::Value first = create();
   json::Value second = create();
   world.save_all();
   return json::Array{first, second};
}

json::Value read_bestiary_texts(const json::Object& request)
{
   const json::Object& declaration = child(request, "declaration");

   return rows(request.texts("texts"), [&](const std::string& text)
   {
      json::Value value = told([&] { return texts::parse_value(declaration, text); });
      return json::Array{value, told([&] { return texts::parse_share(text); }),
                         told([&] { return texts::parse_when(text); }), told([&] { return texts::parse_points(text); }),
                         texts::format_value(declaration, value)};
   });
}

json::Value show_bestiary_share(const json::Object& request)
{
   return texts::percent(Fraction::of(request.integer("above", 0), request.integer("below", 1)));
}

} // namespace jasper::probe
