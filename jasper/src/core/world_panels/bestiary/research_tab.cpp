/// @file
/// The Research tab: tasks whose counters the engine raises, the points of their steps, and the levels they reach.
#include <algorithm>

#include "bestiaries/bestiary_edits.h"
#include "bestiaries/bestiary_texts.h"
#include "bestiaries/bestiary_views.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/bestiary/bestiary_tabs.h"

namespace jasper
{

namespace
{

namespace edits = bestiary_edits;
namespace texts = bestiary_texts;
namespace views = bestiary_views;
namespace words = bestiaries;

constexpr const char* kAnyMove = "(any move)";
constexpr const char* kNewTask = "task";
constexpr int64_t kNewTaskPoints = 10;
constexpr int kFirstSuffix = 2;

/// What is typed about a task.
struct Typed
{
   std::string name;
   std::string event;
   std::string counter;
   std::string steps;
   std::string points;
   std::string move = kAnyMove;
   std::string entries;
};

Typed typed_from(const json::Object& task)
{
   return {
      .name = task.text_or(words::kName, ""), .event = task.text_or(words::kEvent, ""),
      .counter = task.text_or(words::kCounter, ""), .steps = texts::format_numbers(task.get(words::kSteps)),
      .points = texts::format_numbers(task.get(words::kPoints)), .move = task.text_or(words::kMove, kAnyMove),
      .entries = join(task.texts(words::kEntries), ", "),
   };
}

edits::OptionalText given(const std::string& text)
{
   std::string name = trimmed(text);
   return name.empty() ? edits::OptionalText() : name;
}

edits::TaskSettings settings_of(const Typed& typed)
{
   return {
      .event = given(typed.event), .counter = given(typed.counter),
      .steps = texts::parse_numbers(typed.steps, words::kSteps), .points = texts::parse_points(typed.points),
      .move = typed.move == kAnyMove ? "" : trimmed(typed.move), .entries = texts::parts_of(typed.entries),
   };
}

class ResearchTab : public BestiaryTab
{
public:
   explicit ResearchTab(BestiaryPanel& panel) : BestiaryTab(panel, "research", "Research")
   {
   }

   Node view(const Bestiary& bestiary) override
   {
      return nodes::split(true, {
         tasks(bestiary).with({.fills = true}),
         nodes::scroll(nodes::column({task_form(bestiary), preview(bestiary)})).with({.fills = true}),
      }).with({.fills = true});
   }

private:
   Node tasks(const Bestiary& bestiary)
   {
      std::vector<std::string> names = names_in(bestiary.research_tasks());
      chosen_ = kept_choice(chosen_, names);
      std::string stored = texts::format_numbers(bestiary.research_levels());
      std::string& levels = levels_.of(stored, [&] { return stored; });

      TableNode table = {};
      table.columns = {{"#"}, {"Task"}, {"Event"}, {"Counter"}, {"Steps"}, {"Points"}, {"Move"}, {"Entries"}};
      table.selected = index_of(names, chosen_);
      table.select = choose_row(names, chosen_);

      for (const json::Object* task : bestiary.research_tasks())
      {
         Typed row = typed_from(*task);
         table.rows.push_back({{to_text(table.rows.size() + 1)}, {row.name}, {row.event}, {row.counter}, {row.steps},
                               {row.points}, {task->text_or(words::kMove, "")}, {row.entries}});
      }

      std::vector<Node> buttons = {
         nodes::button("Add task", [this] { add(); }).with({.tip = "A task counting foes seen, on the first counter"}),
         nodes::button("Remove", [this] { change_chosen("Remove task", "task", chosen_, edits::remove_task); })
            .with({.key = "remove task", .tip = "Its counter stays"}),
      };
      append(buttons, movers("task", [this](int by)
      {
         change_chosen("Move task", "task", chosen_, [&](Bestiary& changed, const std::string& name)
         {
            edits::move_task(changed, name, by);
         });
      }));

      return nodes::column({
         nodes::label("Tasks (an event raises the entry's counter; each step reached gives its points)"),
         Node{std::move(table)}.with({.key = "tasks", .fills = true}),
         nodes::row(std::move(buttons)),
         nodes::row({
            nodes::text("Levels", levels, [&levels](const std::string& text) { levels = text; })
               .with({.tip = "points of level 1, 2, ... rising (a, b, c)", .fills = true}),
            nodes::button("Apply levels", [this, &levels]
            {
               panel().change("Research levels", [&](Bestiary& changed)
               {
                  edits::set_levels(changed, texts::parse_numbers(levels, words::kLevels));
               });
            }).with({.tip = "Store the points each level needs"}),
         }),
         bestiary.function(words::kResearch) != nullptr
            ? std::nullopt
            : std::optional(nodes::button("Add research function", [this]
              {
                 panel().change("Add research function", [](Bestiary& changed)
                 {
                    edits::add_function(changed, words::kResearch, words::kResearch);
                 });
              }).with({.tip = "Tasks whose counters the engine raises on events, and research levels"})),
      });
   }

   Typed& typed(const Bestiary& bestiary)
   {
      const json::Object* task = chosen_.empty() ? nullptr : &bestiary.task(chosen_);
      return draft_.of(task != nullptr ? json::format_flat(*task) : "",
                       [&] { return task != nullptr ? typed_from(*task) : Typed(); });
   }

   Node task_form(const Bestiary& bestiary)
   {
      Typed& now = typed(bestiary);
      auto setter = [](std::string& text) { return [&text](const std::string& typed_text) { text = typed_text; }; };
      std::vector<std::string> moves = {kAnyMove};
      append(moves, bestiary.move_names());
      return nodes::column({
         nodes::label("The chosen task"),
         nodes::text("Name", now.name, setter(now.name)).with({.key = "task name"}),
         nodes::choice("Event", words::task_events(), now.event, setter(now.event)),
         nodes::choice("Counter", bestiary.counters(), now.counter, setter(now.counter)),
         nodes::text("Steps", now.steps, setter(now.steps))
            .with({.key = "steps", .tip = "the counter's values, rising (a, b)"}),
         nodes::text("Points", now.points, setter(now.points))
            .with({.key = "points", .tip = "a number for every step, or one per step"}),
         nodes::text_or_pick("Move", now.move, moves, [this, &now](const std::string& text)
         {
            now.move = text;
            panel().refresh();
         }),
         nodes::text("Entries", now.entries, setter(now.entries)).with({.tip = "every entry (or a, b)"}),
         nodes::row({nodes::button("Apply", [this] { apply(); }).with({.tip = "Store the task's settings"})}),
      });
   }

   Node preview(const Bestiary& bestiary)
   {
      entry_ = kept_choice(entry_, bestiary.entry_keys());
      return nodes::column({
         nodes::choice("Preview: entry", bestiary.entry_keys(), entry_, [this](const std::string& key)
         {
            entry_ = key;
            panel().refresh();
         }),
         nodes::text("Counters", counters_, [this](const std::string& text)
         {
            counters_ = text;
            panel().refresh();
         }).with({.key = "counters", .tip = "COUNTER=N, ..."}),
         nodes::label(preview_text(bestiary)).with({.key = "research preview"}),
         bestiary.function(words::kResearch) != nullptr
            ? std::nullopt
            : std::optional(nodes::label("The bestiary declares no research function (Add research function).",
                                         TextStyle::Muted).with({.key = "research note"})),
      });
   }

   std::string preview_text(const Bestiary& bestiary) const
   {
      if (entry_.empty())
      {
         return "";
      }

      try
      {
         std::optional<views::ResearchView> research =
            views::research_preview(bestiary, entry_, texts::parse_counters(counters_));

         if (!research)
         {
            return "Not computed: " + bestiary.compiled().error.value_or("no research function");
         }

         std::vector<std::string> lines = mapped(research->tasks, [](const views::TaskProgress& task)
         {
            return message(task.task, ": ", task.counter, " ", task.value, ", steps ", task.reached, " of ",
                           task.steps, ", ", task.points, " points");
         });

         if (lines.empty())
         {
            lines.emplace_back("No task is the entry's.");
         }

         lines.push_back(message(research->points, " points: level ", research->level, " of ", research->levels));
         return join(lines, "\n");
      }
      catch (const StudioError& error)
      {
         return error.what();
      }
   }

   void apply()
   {
      if (panel().current() == nullptr)
      {
         return;
      }

      Typed now = typed(*panel().current());
      bool is_done = change_chosen("Research task", "task", chosen_, [&](Bestiary& bestiary, const std::string& name)
      {
         edits::set_task(bestiary, name, given(now.name), settings_of(now));
      });

      if (is_done && given(now.name))
      {
         chosen_ = *given(now.name);
         panel().refresh();
      }
   }

   void add()
   {
      const Bestiary* bestiary = panel().current();

      if (bestiary == nullptr || bestiary->function(words::kResearch) == nullptr)
      {
         panel().say("Add task: the bestiary declares no research function");
         return;
      }

      std::vector<std::string> counters =
         without(bestiary->counters(), names_in(bestiary->research_tasks(), words::kCounter));

      if (counters.empty())
      {
         panel().say("Add task: every counter has a task (declare a save number parameter for it: Parameters tab)");
         return;
      }

      std::vector<std::string> taken = names_in(bestiary->research_tasks());
      std::string name = kNewTask;

      for (int suffix = kFirstSuffix; contains(taken, name); suffix++)
      {
         name = message(kNewTask, suffix);
      }

      bool is_done = panel().change("Add research task", [&](Bestiary& changed)
      {
         edits::add_task(changed, name, {.event = words::task_events().back(), .counter = counters.front(),
                                         .steps = json::Array{1}, .points = kNewTaskPoints});
      });

      if (is_done)
      {
         chosen_ = name;
         panel().refresh();
      }
   }

   Draft<Typed> draft_;
   Draft<std::string> levels_;
   std::string chosen_;
   std::string entry_;
   std::string counters_;
};

} // namespace

std::unique_ptr<BestiaryTab> bestiary_tabs::research(BestiaryPanel& panel)
{
   return std::make_unique<ResearchTab>(panel);
}

} // namespace jasper
