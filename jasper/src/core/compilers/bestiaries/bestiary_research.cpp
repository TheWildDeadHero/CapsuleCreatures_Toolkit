/// @file
/// See bestiary_research.h.
#include "compilers/bestiaries/bestiary_research.h"

#include <algorithm>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "compilers/manifests.h"
#include "json/json_text.h"

namespace jasper::bestiaries
{

namespace
{

constexpr size_t kMaxTasks = 254;
constexpr size_t kMaxSteps = 255;
constexpr int kMaxPoints = UINT16_MAX;
constexpr size_t kMaxLevels = 255;
constexpr int64_t kMaxLevelPoints = UINT32_MAX;

int move_of(const json::Value& given, const std::string& event, const std::vector<std::string>* moves,
            const std::string& where)
{
   if (event != kMoveUsed)
   {
      refuse(where, ": move filters a ", kMoveUsed, " task only");
   }

   if (moves == nullptr)
   {
      refuse(where, ": move names a move of the battle manifest, but the project names none (\"battle\")");
   }

   int move = manifests::place_in(*moves, given);

   if (move < 0)
   {
      refuse(where, ": unknown move ", json::repr(given), " (not in the battle manifest)");
   }

   return move;
}

std::vector<ResearchStep> read_steps(const json::Object& task, const Parameter& counter, const std::string& where)
{
   json::Array listed = list_of(task.get(kSteps), 1, kMaxSteps,
                                message(where, ": steps lists 1 to ", kMaxSteps, " counter values, rising"));
   std::vector<int64_t> least;

   for (size_t i = 0; i < listed.size(); i++)
   {
      least.push_back(integer(listed[i], 1, counter.highest,
                              message(where, " steps[", i, "] (counter ", json::repr(counter.name), " reaches ",
                                      counter.highest, ")")));
   }

   if (!is_rising(least))
   {
      refuse(where, ": steps must rise (each above the one before)");
   }

   const json::Array* given = task.array(kPoints);

   if (given == nullptr)
   {
      int64_t points = integer(task.get(kPoints), 0, kMaxPoints, where + " points");
      return mapped(least, [&](int64_t value) { return ResearchStep{value, points}; });
   }

   if (given->size() != least.size())
   {
      refuse(where, ": points is a number or one number per step (", least.size(), ")");
   }

   std::vector<ResearchStep> steps;

   for (size_t i = 0; i < least.size(); i++)
   {
      steps.push_back({least[i], integer((*given)[i], 0, kMaxPoints, message(where, " points[", i, "]"))});
   }

   return steps;
}

std::optional<std::vector<int>> read_entries_of(const json::Value& given, const std::vector<Entry>& entries,
                                                const std::string& where)
{
   if (given.is_null())
   {
      return std::nullopt;
   }

   const json::Array* keys = given.array();
   std::set<std::string> different;

   for (size_t i = 0; keys != nullptr && i < keys->size(); i++)
   {
      different.insert(json::words((*keys)[i]));
   }

   if (keys == nullptr || keys->empty() || different.size() != keys->size())
   {
      refuse(where, ": entries lists entry keys, each once (leave it out for every entry)");
   }

   std::vector<int> found;

   for (const json::Value& key : *keys)
   {
      int entry = place_of_entry(entries, key);

      if (entry < 0)
      {
         refuse(where, ": unknown entry ", json::repr(key));
      }

      found.push_back(entry);
   }

   std::ranges::sort(found);
   return found;
}

ResearchTask read_task(const json::Object& task, const std::string& name, const std::vector<Parameter>& parameters,
                       const std::vector<Entry>& entries, const std::vector<std::string>* moves,
                       const std::string& where)
{
   const std::string* event = task.text(kEvent);

   if (event == nullptr || !contains(task_events(), *event))
   {
      refuse(where, ": event is one of ", join(task_events(), ", "), ", got ", json::repr(task.get(kEvent)));
   }

   int number = counter_number(parameters, task.get(kCounter));

   if (number < 0)
   {
      refuse(where, ": counter names a save number parameter of the entry (", listed(counter_names(parameters)),
             "), got ", json::repr(task.get(kCounter)));
   }

   const Parameter& counter = at(parameters, number);
   const json::Value& move = task.get(kMove);
   std::optional<int> move_number =
      move.is_null() ? std::nullopt : std::optional(move_of(move, *event, moves, where));
   std::vector<ResearchStep> steps = read_steps(task, counter, where);
   return {.name = name, .event = *event, .move = move_number, .counter = number, .counter_name = counter.name,
           .steps = std::move(steps), .entries = read_entries_of(task.get(kEntries), entries, where)};
}

void check_counters(const std::vector<ResearchTask>& tasks, const std::vector<Entry>& entries,
                    const std::string& where)
{
   for (size_t i = 0; i < tasks.size(); i++)
   {
      for (size_t j = i + 1; j < tasks.size(); j++)
      {
         const ResearchTask& task = tasks[i];
         const ResearchTask& other = tasks[j];

         for (int entry = 0; other.counter == task.counter && entry < count_of(entries); entry++)
         {
            if (task.is_for(entry) && other.is_for(entry))
            {
               refuse(where, ": tasks ", json::repr(task.name), " and ", json::repr(other.name),
                      " share the counter ", json::repr(task.counter_name), " on entry ",
                      json::repr(at(entries, entry).key), "; give each task its own counter");
            }
         }
      }
   }
}

std::vector<int64_t> read_levels(const json::Value& given, const std::string& where)
{
   json::Array listed = list_of(
      given, 0, kMaxLevels,
      message(where, ": levels lists the points of each research level (up to ", kMaxLevels, "), rising"));
   std::vector<int64_t> levels;

   for (size_t i = 0; i < listed.size(); i++)
   {
      levels.push_back(integer(listed[i], 1, kMaxLevelPoints, message(where, " levels[", i, "]")));
   }

   if (!is_rising(levels))
   {
      refuse(where, ": levels must rise (each needs more points than the one before)");
   }

   return levels;
}

} // namespace

int64_t count_in(const Counters& counters, int parameter)
{
   auto found = counters.find(parameter);
   return found != counters.end() ? found->second : 0;
}

int ResearchTask::reached(int entry, const Counters& counters) const
{
   if (!is_for(entry))
   {
      return 0;
   }

   int64_t count = count_in(counters, counter);
   int place = place_of_first(steps, [&](const ResearchStep& step) { return count < step.least; });
   return place >= 0 ? place : count_of(steps);
}

bool ResearchTask::is_for(int entry) const
{
   return !entries || std::ranges::binary_search(*entries, entry);
}

Research Research::read(const Function& function, const std::vector<Parameter>& parameters,
                        const std::vector<Entry>& entries, const std::vector<std::string>* moves,
                        const std::string& where)
{
   std::string here = message(where, ": function ", json::repr(function.name));
   json::Array listed = list_of(function.source.get(kTasks), 0, kMaxTasks,
                                message(here, ": tasks lists up to ", kMaxTasks,
                                        " tasks, each {\"name\", \"event\", \"counter\", \"steps\", \"points\"}"));
   Research made = {.name = function.name, .tasks = {}, .levels = {}};
   std::set<std::string> taken;
   size_t steps = 0;
   size_t named = 0;

   for (size_t i = 0; i < listed.size(); i++)
   {
      std::string place = message(here, " tasks[", i, "]");
      const json::Object& task = check_keys(listed[i], "task", place);
      std::string name = name_in(task, kName, place, taken);
      made.tasks.push_back(
         read_task(task, name, parameters, entries, moves, message(here, " task ", json::repr(name))));
      steps += made.tasks.back().steps.size();
      named += made.tasks.back().entries ? made.tasks.back().entries->size() : 0;
   }

   check_counters(made.tasks, entries, here);

   if (steps > kMaxRecords || named > kMaxRecords)
   {
      refuse(here, ": too many steps or task entries (at most ", kMaxRecords, " of each)");
   }

   made.levels = read_levels(function.source.get(kLevels), here);
   return made;
}

int64_t Research::points(int entry, const Counters& counters) const
{
   int64_t total = 0;

   for (const ResearchTask& task : tasks)
   {
      int reached = task.reached(entry, counters);

      for (int step = 0; step < reached; step++)
      {
         total += at(task.steps, step).points;
      }
   }

   return total;
}

int Research::level(int64_t points) const
{
   return static_cast<int>(std::ranges::count_if(levels, [&](int64_t need) { return points >= need; }));
}

} // namespace jasper::bestiaries
