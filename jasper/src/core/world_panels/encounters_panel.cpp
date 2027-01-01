/// @file
/// See encounters_panel.h.
#include "world_panels/encounters_panel.h"

#include <algorithm>

#include "compilers/encounter_compiler.h"
#include "compilers/movement_rules.h"
#include "documents/document.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// @name Sizes, in characters and lines
///@{
constexpr float kFilesWidth = 34;
constexpr float kTablesWidth = 56;
constexpr float kWorldListHeight = 4;
///@}

Node trigger_choice(const std::string& trigger, std::function<void(const std::string&)> pick)
{
   std::vector<std::string> names(encounter_compiler::kTriggers.begin(), encounter_compiler::kTriggers.end());
   return nodes::choice("Rolled by", names, trigger, std::move(pick))
      .with({.tip = "step: arriving on an encounter cell; script: game code, such as a lure or a search"});
}

} // namespace

std::string EncountersPanel::button_key(encounter_edits::Named kind, const std::string& action)
{
   return action + " " + encounter_edits::what(kind);
}

void EncountersPanel::appear(const std::optional<std::string>& map)
{
   MapPanel::appear(map);

   if (map && map_name() == *map)
   {
      shows_shared_ = false;
   }

   // The battle data may have been saved from its own page since.
   species_.reset();
   checked_.clear();
}

Node EncountersPanel::view()
{
   settle_map();
   std::vector<std::string> conditions = encounter_edits::conditions(data());
   std::erase_if(active_, [&](const std::string& name) { return !contains(conditions, name); });
   table_ = std::clamp(table_, 0, std::max(0, static_cast<int>(tables().size()) - 1));

   return nodes::split(true, {files_view().with({.width = kFilesWidth}), tables_view().with({.width = kTablesWidth}),
                              entries_view(conditions).with({.fills = true})})
      .with({.fills = true});
}

// -- what is shown ----------------------------------------------------------------------------------------------------

Document* EncountersPanel::file() const
{
   try
   {
      return shows_shared_        ? encounter_edits::shared_file(world())
             : map_name().empty() ? nullptr
                                  : encounter_edits::file(world(), map_name());
   }
   catch (const StudioError&)
   {
      // The problems under the entries say what is wrong with it.
      return nullptr;
   }
}

std::vector<const json::Object*> EncountersPanel::tables() const
{
   return encounter_edits::tables(file());
}

std::optional<json::Object> EncountersPanel::chosen() const
{
   std::vector<const json::Object*> shown = tables();
   auto place = static_cast<size_t>(table_);
   return place < shown.size() ? std::optional(*shown[place]) : std::nullopt;
}

const EncountersPanel::FoundSpecies& EncountersPanel::species()
{
   int revision = world().file().revision();

   if (!species_ || species_->revision != revision)
   {
      species_ = FoundSpecies{revision, {}, {}};

      try
      {
         species_->known = encounter_edits::species(world());
      }
      catch (const StudioError& e)
      {
         species_->error = e.what();
      }
   }

   return *species_;
}

void EncountersPanel::show(bool is_shared, const std::string& map)
{
   shows_shared_ = is_shared;
   table_ = 0;
   entry_ = -1;

   if (!is_shared)
   {
      show_map(map);
   }

   refresh();
}

// -- files and the world's settings -----------------------------------------------------------------------------------

Node EncountersPanel::files_view()
{
   // The tables of a file, or what is said without one.
   auto count = [&](const std::function<Document*()>& find, const std::string& unit, const std::string& none)
   {
      try
      {
         Document* found = find();
         return found != nullptr ? message(encounter_edits::tables(found).size(), unit) : none;
      }
      catch (const StudioError&)
      {
         return std::string("can't be read");
      }
   };

   ListNode files;
   files.selected = shows_shared_ ? kShared : map_name();
   files.entries.push_back({.id = kShared, .text = "Shared tables",
                            .detail = count([&] { return encounter_edits::shared_file(world()); }, "", "none yet")});

   for (const std::string& map : world().map_names())
   {
      files.entries.push_back({.id = map, .text = map,
                               .detail = count([&] { return encounter_edits::file(world(), map); }, " tables",
                                               "no encounters")});
   }

   files.select = [this](const std::string& id)
   {
      if (!id.empty())
      {
         show(id == kShared, id);
      }
   };

   return nodes::column({
      nodes::label("Encounter files"),
      Node{std::move(files)}.with({.key = kFiles, .fills = true}),
      follow_check(),
      nodes::group("World", world_view()),
   });
}

Node EncountersPanel::battle_label()
{
   std::optional<std::string> battle = encounter_edits::battle_file(data());

   if (!battle)
   {
      return nodes::label("Battle data: none yet (species can't be checked)", TextStyle::Muted);
   }

   const FoundSpecies& found = species();
   return found.error ? nodes::label("Battle data: " + *found.error, TextStyle::Error)
                      : nodes::label(message("Battle data: ", *battle, " (", found.known.names.size(),
                                             " species, levels up to ", found.known.level_max, ")"),
                                     TextStyle::Muted);
}

Node EncountersPanel::name_button(Named kind, const std::string& action, const std::string& tip,
                                  std::function<void()> click)
{
   return nodes::button(action, std::move(click)).with({.key = button_key(kind, action), .tip = tip});
}

Node EncountersPanel::method_list()
{
   ListNode list;
   list.selected = method_;

   for (const json::Object& method : encounter_edits::methods(data()))
   {
      std::string name = json::words(method.get("name"));
      std::vector<std::string> vehicles = method.texts("vehicles");
      list.entries.push_back({.id = name, .text = name,
                              .detail = encounter_edits::trigger(method) +
                                        (vehicles.empty() ? "" : ": " + join(vehicles, ", "))});
   }

   list.select = [this](const std::string& name)
   {
      method_ = name;
      refresh();
   };

   return Node{std::move(list)}.with({.key = kMethods, .height = kWorldListHeight});
}

Node EncountersPanel::condition_list()
{
   ListNode list;
   list.selected = condition_;

   for (const std::string& name : encounter_edits::conditions(data()))
   {
      list.entries.push_back({.id = name, .text = name});
   }

   list.select = [this](const std::string& name)
   {
      condition_ = name;
      refresh();
   };

   return Node{std::move(list)}.with({.key = kConditions, .height = kWorldListHeight});
}

Node EncountersPanel::world_view()
{
   bool has_method = !method_.empty();
   bool has_condition = !condition_.empty();

   return nodes::column({
      battle_label(),
      nodes::button("Battle data...", [this] { choose_battle(); })
         .with({.tip = "The battle manifest whose species encounters name"}),

      nodes::label("Methods (how creatures are met)"),
      method_list(),
      nodes::row({
         name_button(Named::Method, "Add", "A new method: a step on an encounter cell, or game code (a lure, a search)",
                     [this] { add_method(); }),
         name_button(Named::Method, "Edit", "What rolls it, and the movement modes it works for",
                     [this] { edit_method(); }).with({.enabled = has_method}),
         name_button(Named::Method, "Rename", "Renames it everywhere", [this] { rename(Named::Method); })
            .with({.enabled = has_method}),
         name_button(Named::Method, "Remove", "Only when no table uses it", [this] { remove(Named::Method); })
            .with({.enabled = has_method}),
      }),

      nodes::label("Conditions (switches game code sets)"),
      condition_list(),
      nodes::row({
         name_button(Named::Condition, "Add", "Such as night, rain or swarm", [this] { add_condition(); }),
         name_button(Named::Condition, "Rename", "Renames it everywhere", [this] { rename(Named::Condition); })
            .with({.enabled = has_condition}),
         name_button(Named::Condition, "Remove", "Only when no table uses it", [this] { remove(Named::Condition); })
            .with({.enabled = has_condition}),
      }),
   });
}

void EncountersPanel::choose_battle()
{
   std::filesystem::path folder = world().file().path().parent_path();

   open_file({"Battle data", {"json"}, folder}, [this, folder](const std::filesystem::path& path)
   {
      change("Battle data", [&](json::Object& world)
      {
         encounter_edits::set_battle(world, relative_path(path, folder));
      });
      refresh();
   });
}

void EncountersPanel::add_method()
{
   struct Fields
   {
      std::string name;
      std::string trigger = encounter_compiler::kStep;
   };

   auto fields = std::make_shared<Fields>();

   auto form = std::make_shared<FormPanel>([fields](const FormPanel& panel)
   {
      return nodes::column({
         nodes::text("Name", fields->name, [fields, &panel](const std::string& text)
         {
            fields->name = trimmed(text);
            panel.refresh();
         }).with({.tip = "Such as walk, swim or lure"}),
         trigger_choice(fields->trigger, [fields, &panel](const std::string& picked)
         {
            fields->trigger = picked;
            panel.refresh();
         }),
      });
   });

   show_form("Add method", form, "Add", [this, fields]
   {
      if (change("Add method", [&](json::Object& world)
      {
         encounter_edits::add_method(world, fields->name, fields->trigger);
      }))
      {
         method_ = fields->name;
         refresh();
      }
   });
}

void EncountersPanel::edit_method()
{
   struct Fields
   {
      std::string trigger;
      std::vector<std::string> modes;
   };

   std::string name = method_;
   std::vector<json::Object> methods = encounter_edits::methods(data());
   auto method = std::ranges::find_if(methods, [&](const json::Object& one) { return one.get("name").is(name); });

   if (method == methods.end())
   {
      return;
   }

   std::vector<std::string> classes = VehicleClass::names(data());
   std::vector<std::string> own = method->texts("vehicles");
   auto fields = std::make_shared<Fields>(Fields{encounter_edits::trigger(*method), own.empty() ? classes : own});

   auto form = std::make_shared<FormPanel>([fields, classes](const FormPanel& panel)
   {
      std::vector<Node> items = {
         trigger_choice(fields->trigger, [fields, &panel](const std::string& picked)
         {
            fields->trigger = picked;
            panel.refresh();
         }),
         nodes::label("Movement modes it works for"),
      };

      for (const std::string& mode : classes)
      {
         items.push_back(nodes::check(mode, contains(fields->modes, mode), [fields, mode, &panel](bool is_on)
         {
            std::erase(fields->modes, mode);

            if (is_on)
            {
               fields->modes.push_back(mode);
            }

            panel.refresh();
         }).with({.enabled = fields->trigger == encounter_compiler::kStep}));
      }

      return nodes::column(std::move(items));
   });

   show_form("Method " + name, form, "Change", [this, fields, classes, name]
   {
      std::vector<std::string> modes = classes;
      std::erase_if(modes, [&](const std::string& mode) { return !contains(fields->modes, mode); });

      // All of them are not listed: a mode added later is one of them too.
      bool is_every = fields->trigger != encounter_compiler::kStep || modes.size() == classes.size();

      change("Method", [&](json::Object& world)
      {
         encounter_edits::set_method(world, name, fields->trigger, is_every ? std::nullopt : std::optional(modes));
      });
   });
}

void EncountersPanel::add_condition()
{
   ask_text("Add condition", "Condition name, such as night, rain or swarm", "", [this](const std::string& name)
   {
      if (change("Add condition", [&](json::Object& world) { encounter_edits::add_condition(world, name); }))
      {
         condition_ = name;
         refresh();
      }
   });
}

std::string& EncountersPanel::chosen_name(Named kind)
{
   return kind == Named::Method ? method_ : condition_;
}

void EncountersPanel::rename(Named kind)
{
   std::string old_name = chosen_name(kind);
   std::string label = "Rename " + encounter_edits::what(kind);

   ask_text(label, "New name for " + old_name, old_name, [this, kind, old_name, label](const std::string& name)
   {
      if (name != old_name &&
          edit(label, world().file(), [&] { encounter_edits::rename(world(), kind, old_name, name); }))
      {
         chosen_name(kind) = name;
         refresh();
      }
   });
}

void EncountersPanel::remove(Named kind)
{
   std::string name = chosen_name(kind);

   if (edit("Remove " + encounter_edits::what(kind), world().file(),
            [&] { encounter_edits::remove(world(), kind, name); }))
   {
      chosen_name(kind).clear();
      refresh();
   }
}

} // namespace jasper
