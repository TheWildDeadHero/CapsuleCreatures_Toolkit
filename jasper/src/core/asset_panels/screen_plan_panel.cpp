/// @file
/// See screen_plan_panel.h.
#include "asset_panels/screen_plan_panel.h"

#include <algorithm>

#include "asset_panels/plan_item_form.h"
#include "assets/screens/plans/plan_checks.h"
#include "assets/screens/plans/plan_export.h"
#include "assets/screens/plans/plan_files.h"
#include "assets/screens/plans/plan_memory.h"
#include "assets/screens/plans/plan_picture.h"
#include "compilers/assets/asset_compiler.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kItemsWidth = 54;
constexpr float kFormWidth = 36;
constexpr float kTransitionRows = 5;
constexpr int kZoom = 2;
constexpr char kPlaceMark = '/';
constexpr const char* kNoFade = "(no transition)";
constexpr const char* kNewName = "menu";

std::string id_of(const std::string& section, int index)
{
   return index < 0 ? section : message(section, "/", index);
}

} // namespace

ScreenPlanPanel::ScreenPlanPanel(AssetSession& session)
   : AssetPanel(session),
     words_(PlanWords::of(session.engine())),
     plan_({}, words_),
     bar_([this] { return picture(); }, "Call")
{
   adopt(bar_);
}

Document* ScreenPlanPanel::own_document()
{
   return file_.get();
}

void ScreenPlanPanel::stop()
{
   bar_.stop();
}

void ScreenPlanPanel::documents_changed()
{
   try
   {
      files_ = plan_files::of(manifest().path());

      if (file_ == nullptr && !files_.empty())
      {
         file_ = session().other_file(files_.front(), ScreenPlan::kSchema);
      }
   }
   catch (const StudioError& e)
   {
      say(e.what());
   }

   plan_ = ScreenPlan(file_ != nullptr ? file_->data() : json::Object(), words_);
   find_assets();
   set_range();

   if (index_ >= static_cast<int>(plan_.data().objects(section_).size()))
   {
      index_ = -1;
   }
}

void ScreenPlanPanel::find_assets()
{
   other_manifest_.reset();
   sources_.reset();
   has_assets_ = true;

   if (file_ != nullptr)
   {
      try
      {
         std::filesystem::path path = plan_files::manifest_of(*file_);

         if (path != real_path(manifest().path()))
         {
            other_manifest_ = Document::open(path, assets::kSchema);
         }
      }
      catch (const StudioError&)
      {
         // The problems say that it is missing.
         has_assets_ = false;
      }
   }

   if (const Document* held = assets())
   {
      sources_.emplace(*held, session().rules());
   }
}

const Document* ScreenPlanPanel::assets() const
{
   return !has_assets_ ? nullptr : other_manifest_ != nullptr ? other_manifest_.get() : &manifest();
}

const json::Object* ScreenPlanPanel::item() const
{
   std::vector<const json::Object*> items = plan_.data().objects(section_);
   return index_ >= 0 && index_ < static_cast<int>(items.size()) ? items[static_cast<size_t>(index_)] : nullptr;
}

void ScreenPlanPanel::show_plan(const std::filesystem::path& path)
{
   attempt("Open screen plan", [&]
   {
      file_ = session().other_file(path, ScreenPlan::kSchema);
      section_ = plan_fields::kLayers;
      index_ = -1;
      bar_.stop();
      documents_changed();
   });
}

bool ScreenPlanPanel::change(const std::string& label, const std::function<void(PlanEdits& edits)>& edits) const
{
   return file_ != nullptr && edit_in(*file_, label, [&]
   {
      PlanEdits plan(*file_, words_);
      edits(plan);
   });
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node ScreenPlanPanel::view()
{
   return nodes::column({
      file_row(),
      nodes::split(true, {nodes::scroll(items_view()).with({.width = kItemsWidth}),
                          nodes::scroll(form()).with({.width = kFormWidth}), preview().with({.fills = true})})
         .with({.fills = true}),
   }).with({.fills = true});
}

Node ScreenPlanPanel::file_row()
{
   std::vector<std::filesystem::path> paths = files_;
   int chosen = -1;

   if (file_ != nullptr)
   {
      std::filesystem::path open = real_path(file_->path());
      auto found =
         std::ranges::find_if(paths, [&](const std::filesystem::path& path) { return real_path(path) == open; });
      chosen = static_cast<int>(found - paths.begin());

      if (found == paths.end())
      {
         paths.push_back(file_->path());
      }
   }

   std::vector<std::string> names;
   std::ranges::transform(paths, std::back_inserter(names), [this](const std::filesystem::path& path)
   {
      return relative_path(path, session().folder());
   });

   return nodes::row({
      nodes::choice_at("Plan", std::move(names), chosen, [this, paths](int place)
      {
         show_plan(paths.at(static_cast<size_t>(place)));
      }).with({.fills = true}),
      nodes::button("New plan...", [this] { ask_new(); }).with({.tip = "A plan in the manifest's screens/ folder"}),
      nodes::button("Open...", [this]
      {
         open_file({"Open screen plan", {"json"}}, [this](const std::filesystem::path& path) { show_plan(path); });
      }).with({.tip = "A plan file anywhere"}),
      nodes::button("Export C++...", [this] { ask_export(); })
         .with({.tip = "A header with the plan's tables (layers::Plan, Step, Transition, places and tags)",
                .enabled = file_ != nullptr}),
   });
}

Node ScreenPlanPanel::items_view()
{
   if (file_ == nullptr)
   {
      return nodes::label("No plan is open: New plan... makes one.");
   }

   std::vector<ListEntry> entries;
   std::ranges::transform(plan_fields::kSections, std::back_inserter(entries),
                          [this](const char* section) { return section_entry(section); });
   constexpr float kItemRows = 12;
   constexpr int64_t kTileBytes = 32;

   return nodes::column({
      nodes::text("Name", plan_.name(), [this](const std::string& name)
      {
         if (trimmed(name) != plan_.name())
         {
            change("Plan name", [&](PlanEdits& edits) { edits.set_name(trimmed(name)); });
         }
      }).with({.tip = "snake_case: the export's namespace (NAME_screen)"}),
      nodes::number("Mode", plan_.mode(), 0, ScreenPlan::kModes - 1, [this](int64_t mode)
      {
         change("Display mode", [&](PlanEdits& edits) { edits.set_mode(static_cast<int>(mode)); });
      }).with({.tip = "0: four text layers; 1: BG0-BG1 text, BG2 affine; 2: BG2-BG3 affine"}),
      nodes::list(std::move(entries), id_of(section_, index_), [this](const std::string& id) { choose(id); })
         .with({.key = kItems, .height = kItemRows}),
      item_buttons(),
      nodes::label(message("Window buffers: ", plan_.windows().size(), " window(s), ", plan_.window_tiles(), " tiles, ",
                           plan_.window_tiles() * kTileBytes, " bytes"))
         .with({.key = "storage", .tip = "Tiles the screen gives its windows (window::attach(): a TileBuffer<W, H> "
                                         "each, in its arena block)"}),
      nodes::text("Frame steps", join(plan_.steps().value_or(std::vector<std::string>()), ", "),
                  [this](const std::string& text) { set_steps(text); })
         .with({.tip = "The screen's frame order: screen::Step words (tasks, animate, build_oam ...)"}),
      transitions(),
      exit_view(),
   });
}

ListEntry ScreenPlanPanel::section_entry(const std::string& section) const
{
   ListEntry entry = {.id = section, .text = plan_item_form::title_of(section)};
   int at = 0;

   for (const json::Object* one : plan_.data().objects(section))
   {
      entry.entries.push_back({.id = id_of(section, at++), .text = plan_item_form::label_of(plan_, section, *one)});
   }

   return entry;
}

Node ScreenPlanPanel::item_buttons()
{
   bool has_item = item() != nullptr;
   return nodes::row({
      nodes::button("Add", [this] { add_item(); }).with({.tip = "An item in the chosen section"}),
      nodes::button("Remove", [this] { remove_item(); }).with({.enabled = has_item}),
      nodes::button("Up", [this] { move_item(-1); }).with({.enabled = has_item}),
      nodes::button("Down", [this] { move_item(1); }).with({.enabled = has_item}),
   });
}

Node ScreenPlanPanel::transitions() const
{
   TableNode table = {};
   table.columns = {{"Transition"}, {.title = "Value", .is_text = true}};

   for (const char* which : ScreenPlan::kTransitions)
   {
      json::Value value = plan_.transition(which);
      table.rows.push_back({{which}, {value.text() != nullptr ? *value.text() : json::format_flat(value)}});
   }

   table.commit = [this](int row, int, const std::string& text)
   {
      set_transition(ScreenPlan::kTransitions.at(static_cast<size_t>(row)), trimmed(text));
   };
   return Node{std::move(table)}.with({
      .key = kTransitions,
      .tip = message("A preset (", join(PlanFade::presets(), ", "), ") or a fade object, such as ",
                     R"({"mask": "bg", "delay": 1, "from": 0, "to": 16, "color": "#f8f8f8"})"),
      .height = kTransitionRows});
}

Node ScreenPlanPanel::exit_view() const
{
   PlanExit exit = plan_.exit();
   std::vector<std::string> others = plan_files::names(manifest().path());
   std::erase(others, plan_.name());
   std::vector<std::string> calls;
   std::ranges::transform(PlanExit::kCalls, std::back_inserter(calls),
                          [](const char* call) { return message(call, "()"); });
   auto chosen = std::ranges::find(PlanExit::kCalls, exit.call);

   return nodes::column({
      nodes::choice_at("Exit", std::move(calls), static_cast<int>(chosen - PlanExit::kCalls.begin()),
                       [this, next = exit.next](int place)
      {
         set_exit(PlanExit::kCalls.at(static_cast<size_t>(place)), next);
      }).with({.tip = "close(): the out fade, then it leaves; close_now(): it faded itself and leaves at the end of "
                      "the frame; replace() / replace_now(): the same, then the next screen"}),
      nodes::text_or_pick("Next", exit.next, others, [this, call = exit.call](const std::string& next)
      {
         set_exit(call, trimmed(next));
      }).with({.tip = "The next screen's plan name (replace / replace_now)", .enabled = exit.is_replacing()}),
   });
}

Node ScreenPlanPanel::form() const
{
   std::string title = plan_item_form::title_of(section_);
   const json::Object* chosen = item();

   if (chosen == nullptr)
   {
      return nodes::label(message(title, ": choose an item, or Add one")).with({.key = "form title"});
   }

   return nodes::column({
      nodes::label(message(title, " ", index_), TextStyle::Heading).with({.key = "form title"}),
      plan_item_form::view(words_, section_, *chosen, assets(),
                           [this](const std::string& name, const json::Value& value)
      {
         change(message("Set ", section_, " ", name),
                [&](PlanEdits& edits) { edits.set_item(section_, index_, name, value); });
      }).with({.key = message("fields ", id_of(section_, index_))}),
   });
}

// -- the preview ------------------------------------------------------------------------------------------------------

void ScreenPlanPanel::set_range()
{
   size_t calls = 0;

   try
   {
      if (!fade_.empty())
      {
         if (std::optional<PlanFade> fade = PlanFade::of(plan_.transition(fade_)))
         {
            calls = fade->frames(plan_.fade_style()).size();
         }
      }
   }
   catch (const StudioError&)
   {
      // The problems say what is wrong with it.
   }

   bar_.set_range(0, std::max(0, static_cast<int>(calls) - 1));
}

Node ScreenPlanPanel::preview()
{
   std::vector<std::string> fades = {kNoFade};
   fades.insert(fades.end(), ScreenPlan::kTransitions.begin(), ScreenPlan::kTransitions.end());
   auto flag = [this](const std::string& label, bool& held)
   {
      return nodes::check(label, held, [this, &held](bool is_on)
      {
         held = is_on;
         refresh();
      });
   };

   return nodes::column({
      nodes::row({
         nodes::choice("Fade", fades, fade_.empty() ? kNoFade : fade_, [this](const std::string& name)
         {
            bar_.stop();
            fade_ = name == kNoFade ? "" : name;
            set_range();
            refresh();
         }).with({.key = kFade}),
         flag("later templates", is_later_).with({.key = "later", .tip = "Those of layers::init()"}),
         flag("guides", has_guides_).with({.tip = "Window outlines and sprite boxes"}),
      }),
      nodes::split(false, {nodes::embedded(bar_).with({.fills = true}), info_view().with({.fills = true})})
         .with({.fills = true}),
   });
}

Node ScreenPlanPanel::picture()
{
   if (file_ == nullptr || !sources_)
   {
      return nodes::label("").with({.key = kFadeState});
   }

   std::string line;
   plan_picture::View shown = {.is_later = is_later_, .has_guides = has_guides_};

   try
   {
      if (!fade_.empty())
      {
         shown.fade = plan_.fade_at(fade_, bar_.frame());
         line = !shown.fade ? message(fade_, ": no fade")
                            : message(fade_, ": call ", bar_.frame() + 1, " of ", bar_.last() + 1, ", BG ",
                                      shown.fade->background, " / OBJ ", shown.fade->sprites, " of ", PlanFade::kFull);
      }

      return nodes::column({
         nodes::label(line).with({.key = kFadeState}),
         nodes::scroll(nodes::picture(plan_picture::draw(plan_, *sources_, shown), kZoom).with({.key = kPicture}))
            .with({.fills = true}),
      }).with({.fills = true});
   }
   catch (const StudioError& e)
   {
      return nodes::label(e.what(), TextStyle::Error).with({.key = kFadeState});
   }
}

Node ScreenPlanPanel::info_view()
{
   Node content = nodes::label("");

   try
   {
      if (file_ == nullptr)
      {
         content = nodes::label("");
      }
      else if (info_ == kProblems)
      {
         content = problems_view();
      }
      else if (info_ == kTiming)
      {
         content = nodes::label(exit_timing()).with({.key = kTiming});
      }
      else if (sources_)
      {
         content = nodes::label(join(PlanMemory(plan_, *sources_, is_later_).lines(), "\n"), TextStyle::Mono)
                      .with({.key = kMemory});
      }
   }
   catch (const StudioError& e)
   {
      content = nodes::label(e.what(), TextStyle::Error);
   }

   return nodes::tabs({{kProblems, "Problems"}, {kMemory, "Video memory"}, {kTiming, "Exit timing"}}, info_,
                      nodes::scroll(std::move(content)).with({.key = info_, .fills = true}),
                      [this](const std::string& tab)
   {
      info_ = tab;
      refresh();
   });
}

Node ScreenPlanPanel::problems_view() const
{
   const Document* sources = assets();
   PlanProblems found = sources != nullptr ? plan_checks::check(plan_, *sources, session().rules(), is_later_)
                                           : plan_checks::check(plan_);
   std::vector<Node> lines;

   if (sources == nullptr)
   {
      lines.push_back(nodes::label("The asset manifest of this plan cannot be read.", TextStyle::Error));
   }
   else if (found.empty())
   {
      lines.push_back(nodes::label("ok: plan: no problems"));
   }

   std::ranges::transform(found, std::back_inserter(lines), [](const PlanProblem& problem)
   {
      return nodes::label(problem.text(), problem.is_error ? TextStyle::Error : TextStyle::Warning);
   });
   return nodes::column(std::move(lines));
}

std::string ScreenPlanPanel::exit_timing() const
{
   std::vector<std::string> lines;

   for (const auto& [frame, text] : plan_.exit().frames(plan_.out_calls()))
   {
      lines.push_back(message("frame ", frame, ": ", text));
   }

   return join(lines, "\n");
}

// -- files ------------------------------------------------------------------------------------------------------------

void ScreenPlanPanel::ask_new()
{
   ask_name("New screen plan", "Name (snake_case)", kNewName, [this](const std::string& name)
   {
      attempt("New screen plan", [&] { show_plan(plan_files::create(manifest().path(), words_, name)); });
   });
}

void ScreenPlanPanel::ask_export()
{
   FileQuestion question = {.title = "Export screen plan", .extensions = {"h"}, .folder = file_->path().parent_path(),
                            .name = message(plan_.name(), "_screen.h")};
   save_file(question, [this](const std::filesystem::path& path)
   {
      attempt("Export screen plan", [&]
      {
         write_text_file(path, plan_export::header(plan_, file_->path().filename().string()));
         const Document* sources = assets();
         size_t left = sources != nullptr ? plan_checks::check(plan_, *sources, session().rules()).size() : 0;
         say(message("Wrote ", path.string(),
                     left > 0 ? message(" (", left, " problem(s) remain: see Problems)") : ""));
      });
   });
}

// -- edits ------------------------------------------------------------------------------------------------------------

void ScreenPlanPanel::choose(const std::string& id)
{
   auto [section, place] = split_once(id, kPlaceMark);
   section_ = section;
   index_ = place.empty() ? -1 : static_cast<int>(place_of(place));
   refresh();
}

void ScreenPlanPanel::add_item()
{
   change(message("Add ", section_), [this](PlanEdits& edits) { index_ = edits.add_item(section_); });
}

void ScreenPlanPanel::remove_item()
{
   int removed = index_;

   if (change(message("Remove ", section_), [&](PlanEdits& edits) { edits.remove_item(section_, removed); }))
   {
      index_ = -1;
      refresh();
   }
}

void ScreenPlanPanel::move_item(int by)
{
   change(message("Move ", section_), [&](PlanEdits& edits) { index_ = edits.move_item(section_, index_, by); });
}

void ScreenPlanPanel::set_steps(const std::string& text) const
{
   std::string spaced = text;
   std::ranges::replace_if(spaced, [](char c) { return c == ',' || c == '\t' || c == '\n'; }, ' ');
   std::vector<std::string> steps = split(spaced, ' ');
   std::erase(steps, "");

   if (steps != plan_.steps())
   {
      change("Frame steps", [&](PlanEdits& edits) { edits.set_steps(steps); });
   }
}

void ScreenPlanPanel::set_transition(const std::string& which, const std::string& text) const
{
   json::Value value = text;

   try
   {
      if (text.starts_with('{'))
      {
         value = json::parse(text);
      }
   }
   catch (const StudioError& e)
   {
      refresh();
      say(message(which, ": ", e.what()));
      return;
   }

   change(message("Transition ", which), [&](PlanEdits& edits) { edits.set_transition(which, value); });
}

void ScreenPlanPanel::set_exit(const std::string& call, const std::string& next) const
{
   PlanExit given = {call, next};
   PlanExit held = plan_.exit();
   given.next = given.is_replacing() ? next : "";

   if (given.call != held.call || given.next != held.next)
   {
      change("Exit", [&](PlanEdits& edits) { edits.set_exit(given.call, given.next); });
   }
}

} // namespace jasper
