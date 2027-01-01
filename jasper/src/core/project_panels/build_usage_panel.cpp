/// @file
/// See build_usage_panel.h.
#include "project_panels/build_usage_panel.h"

#include <algorithm>

#include "text.h"

namespace jasper
{

namespace
{

/// The states an effect item can have, by their places among the choices.
enum EffectState : int
{
   kAnyState,
   kUsed,
   kUnused,
   kExcluded,
   kSuggested,
};

const std::vector<std::string> kStates = {"Any state", "Used", "Not used", "Excluded", "Can be excluded"};

/// The orders of effect items, by their places among the choices.
enum EffectOrder : int
{
   kAsInEngine,
   kByName,
   kByKind,
   kMostUsed,
   kCoreFirst,
   kExcludedFirst,
};

const std::vector<std::string> kOrders = {"Engine's order", "By name", "By kind", "Most used first", "Core first",
                                          "Excluded first"};

/// Whether an effect item is in a state.
/// @param is_excluded  whether the saved manifest leaves it out
bool has_state(const ItemUsage& item, bool is_excluded, int state)
{
   switch (state)
   {
   case kUsed:
      return !is_excluded && item.uses > 0;

   case kUnused:
      return !is_excluded && item.uses == 0;

   case kExcluded:
      return is_excluded;

   case kSuggested:
      return !is_excluded && item.uses == 0 && item.is_suggested;

   default:
      return true;
   }
}

/// The cell that leaves an item out; what the game uses can't be.
TableNode::Cell exclude_box(const ItemUsage& item)
{
   return {.text = "", .ticked = item.is_excluded, .is_fixed = item.uses != 0 && !item.is_excluded};
}

TextStyle style_of(const std::string& level)
{
   return level == "error" ? TextStyle::Error : level == "warning" ? TextStyle::Warning : TextStyle::Muted;
}

} // namespace

void BuildUsagePanel::read()
{
   usage_.reset();
   manifest_.reset();
   problem_.clear();

   try
   {
      manifest_ = build_usage::read_manifest(project());

      if (!folder().chosen())
      {
         throw UsageError("choose the build folder that built the game");
      }

      usage_ = build_usage::read(*folder().chosen(), build_usage::game_name(project()), engine());
   }
   catch (const StudioError& e)
   {
      problem_ = e.what();
   }

   fill();
}

void BuildUsagePanel::fill()
{
   modules_.clear();
   operations_.clear();
   effects_.clear();

   if (!usage_)
   {
      return;
   }

   try
   {
      modules_ = build_usage::modules(*usage_, manifest_);
      operations_ = build_usage::script_operations(*usage_, manifest_, engine());
      effects_ = build_usage::effect_items(*usage_, manifest_, engine());
   }
   catch (const StudioError& e)
   {
      problem_ = e.what();
   }
}

Node BuildUsagePanel::view()
{
   std::vector<Node> items = {folder_row()};
   std::vector<Node> lines = notes();
   std::ranges::move(lines, std::back_inserter(items));

   items.push_back(nodes::split(true, {
      nodes::group("Engine modules", module_table()),
      nodes::group("Script ops", operation_table()),
      nodes::group("Effect items", effect_list()),
   }).with({.fills = true}));

   items.push_back(nodes::row({
      nodes::button("Read", [this]
      {
         read();
         refresh();
      }).with({.tip = "Read the folder's usage files again (after a build); choices that are not saved are lost"}),
      nodes::button("Exclude all suggested", [this] { take_suggestion(); })
         .with({.tip = "Tick every module, op and effect item the last build says the game can leave out",
                .enabled = usage_.has_value()}),
      nodes::button("Clear", [this] { clear(); }).with({.tip = "Exclude nothing", .enabled = usage_.has_value()}),
      nodes::button("Save", [this] { save(); })
         .with({.tip = "Write the game's exclusion manifest; the next build checks it and leaves out its modules",
                .enabled = usage_.has_value()}),
   }));

   return nodes::column(std::move(items)).with({.fills = true});
}

std::vector<Node> BuildUsagePanel::notes() const
{
   std::vector<Node> lines;

   if (!problem_.empty())
   {
      lines.push_back(nodes::label(problem_, TextStyle::Error));
   }

   if (!usage_)
   {
      return lines;
   }

   try
   {
      std::optional<std::filesystem::path> file = build_usage::manifest_file(project());
      lines.push_back(nodes::label(file ? message("Manifest: ", file->string())
                                        : message("The project names no manifest: Save creates ",
                                                  build_usage::kStandardManifest, ".")));
   }
   catch (const UsageError& e)
   {
      lines.push_back(nodes::label(e.what(), TextStyle::Error));
   }

   if (!usage_->suggestion)
   {
      lines.push_back(nodes::label("The build wrote no suggestion: build the game with an engine that has the "
                                   "exclusion manifest.", TextStyle::Warning));
   }

   lines.push_back(nodes::label(usage_->listing.empty()
                                   ? "No GBA symbol listing in the folder: no bytes."
                                   : message("GBA bytes from ", usage_->listing.filename().string(), ".")));

   if (!usage_->findings.empty())
   {
      lines.push_back(nodes::label("The last build's check:", TextStyle::Heading));

      for (const BuildUsage::Finding& finding : usage_->findings)
      {
         lines.push_back(nodes::label(message(finding.level, ": ", finding.text), style_of(finding.level)));
      }
   }

   return lines;
}

Node BuildUsagePanel::module_table()
{
   TableNode table;
   table.columns = {{"Module"}, {"Used by"}, {"Game code"}, {"GBA bytes"}, {"Excluded"}};

   for (const ModuleUsage& module : modules_)
   {
      std::vector<TableNode::Cell> row = {{module.name}, {join(module.used_by, ", ")}, {module.is_called ? "yes" : ""},
                                          {module.gba_bytes ? to_text(*module.gba_bytes) : ""}, {}};

      if (module.is_excludable)
      {
         row.back().ticked = module.is_excluded;
         row.back().is_fixed = !module.is_suggested && !module.is_excluded;
      }

      table.rows.push_back(std::move(row));
   }

   table.tick = [this](int row, int, bool is_ticked)
   {
      modules_.at(static_cast<size_t>(row)).is_excluded = is_ticked;
      refresh();
   };
   return Node{std::move(table)}.with({.key = kModules, .fills = true});
}

Node BuildUsagePanel::operation_table()
{
   TableNode table;
   table.columns = {{"Script op"}, {"Emitted"}, {"Excluded"}};

   for (const ItemUsage& item : operations_)
   {
      table.rows.push_back({{item.name}, {item.uses != 0 ? to_text(item.uses) : ""}, exclude_box(item)});
   }

   table.tick = [this](int row, int, bool is_ticked)
   {
      operations_.at(static_cast<size_t>(row)).is_excluded = is_ticked;
      refresh();
   };
   return Node{std::move(table)}.with({.key = kOperations, .fills = true});
}

Node BuildUsagePanel::effect_list()
{
   std::vector<size_t> shown = shown_effects();
   std::vector<std::string> kinds = {"All kinds"};
   std::ranges::transform(build_usage::kEffectLists, std::back_inserter(kinds), &build_usage::EffectList::word);
   return nodes::column({
      nodes::text("Filter", effect_name_, [this](const std::string& text)
      {
         effect_name_ = trimmed(text);
         refresh();
      }).with({.key = kEffectName, .tip = "Show the effect items whose name contains this"}),
      nodes::row({nodes::choice_at("", kinds, effect_kind_, chooses(effect_kind_))
                     .with({.key = kEffectKind, .tip = "Show one kind of effect item: ops, reads or hooks",
                            .fills = true}),
                  nodes::choice_at("", kStates, effect_state_, chooses(effect_state_))
                     .with({.key = kEffectState, .tip = "Show the items the logic uses, does not use, the manifest "
                                                        "excludes, or the build offers to exclude", .fills = true})}),
      nodes::row({nodes::choice_at("", kOrders, effect_order_, chooses(effect_order_))
                     .with({.key = kEffectOrder, .tip = "The order of the items", .fills = true}),
                  nodes::label(message(shown.size(), " of ", effects_.size()))}),
      effect_table(shown),
   }).with({.fills = true});
}

std::function<void(int)> BuildUsagePanel::chooses(int& choice)
{
   return [this, &choice](int index)
   {
      choice = index;
      refresh();
   };
}

std::vector<size_t> BuildUsagePanel::shown_effects() const
{
   std::vector<size_t> shown;
   std::string wanted = lowered(effect_name_);

   for (size_t i = 0; i < effects_.size(); i++)
   {
      const ItemUsage& item = effects_[i];
      bool is_kind = effect_kind_ == 0 || build_usage::kEffectLists.at(static_cast<size_t>(effect_kind_ - 1)).key ==
                                             item.list;

      if (is_kind && lowered(item.name).find(wanted) != std::string::npos &&
          has_state(item, contains(build_usage::names(manifest_, item.list), item.name), effect_state_))
      {
         shown.push_back(i);
      }
   }

   // Those alike stay in the engine's order.
   auto sort_by = [&](const auto& key)
   {
      std::ranges::stable_sort(shown, {}, [&](size_t i) { return key(effects_[i]); });
   };

   switch (effect_order_)
   {
   case kByName:
      sort_by([](const ItemUsage& item) { return lowered(item.name); });
      break;

   case kByKind:
      sort_by([](const ItemUsage& item) { return build_usage::kind_of(item); });
      break;

   case kMostUsed:
      sort_by([](const ItemUsage& item) { return -item.uses; });
      break;

   case kCoreFirst:
      sort_by([](const ItemUsage& item) { return !item.is_core; });
      break;

   case kExcludedFirst:
      sort_by([](const ItemUsage& item) { return !item.is_excluded; });
      break;

   default:
      break;
   }

   return shown;
}

Node BuildUsagePanel::effect_table(const std::vector<size_t>& shown)
{
   TableNode table;
   table.columns = {{"Effect item"}, {"Kind"}, {"Uses"}, {"Core"}, {"Excluded"}};

   for (size_t i : shown)
   {
      const ItemUsage& item = effects_[i];
      table.rows.push_back({{item.name}, {build_usage::kind_of(item)}, {to_text(item.uses)},
                            {item.is_core ? "core" : ""}, exclude_box(item)});
   }

   table.tick = [this, shown](int row, int, bool is_ticked)
   {
      effects_.at(shown.at(static_cast<size_t>(row))).is_excluded = is_ticked;
      refresh();
   };
   return Node{std::move(table)}
      .with({.key = kEffects, .tip = "Core: nearly every effect program needs it; only a game without effect logic "
                                     "leaves it out", .fills = true});
}

void BuildUsagePanel::take_suggestion()
{
   if (!usage_ || !usage_->suggestion)
   {
      say("Exclude all suggested: the build folder has no suggestion for this game");
      return;
   }

   for (ModuleUsage& module : modules_)
   {
      module.is_excluded = module.is_excludable && module.is_suggested;
   }

   for (std::vector<ItemUsage>* items : {&operations_, &effects_})
   {
      for (ItemUsage& item : *items)
      {
         item.is_excluded = item.is_suggested;
      }
   }

   refresh();
}

void BuildUsagePanel::clear()
{
   for (ModuleUsage& module : modules_)
   {
      module.is_excluded = false;
   }

   for (std::vector<ItemUsage>* items : {&operations_, &effects_})
   {
      for (ItemUsage& item : *items)
      {
         item.is_excluded = false;
      }
   }

   refresh();
}

void BuildUsagePanel::save()
{
   build_usage::Chosen chosen;
   size_t effect_count = 0;

   for (const ModuleUsage& module : modules_)
   {
      if (module.is_excludable && module.is_excluded)
      {
         chosen[build_usage::kModules].push_back(module.name);
      }
   }

   for (const std::vector<ItemUsage>* items : {&operations_, &effects_})
   {
      for (const ItemUsage& item : *items)
      {
         if (item.is_excluded)
         {
            chosen[item.list].push_back(item.name);
            effect_count += items == &effects_ ? 1 : 0;
         }
      }
   }

   attempt("Save", [&]
   {
      json::Object manifest = build_usage::make_manifest(*usage_, chosen, manifest_);
      build_usage::Saved saved = build_usage::save(project(), manifest);
      manifest_ = manifest;
      problem_.clear();
      fill();
      say(message("Wrote ", saved.file.filename().string(), ": ", chosen[build_usage::kModules].size(), " modules, ",
                  chosen[build_usage::kScriptOps].size(), " script ops, ", effect_count, " effect items excluded",
                  saved.is_new ? "; the project now names it (save the project)" : "",
                  " - the next build checks it"));
   });
}

} // namespace jasper
