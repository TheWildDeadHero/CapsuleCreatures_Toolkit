/// @file
/// See field_frame_panel.h.
#include "project_panels/field_frame_panel.h"

#include <algorithm>

#include "compilers/field_profile_check.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

namespace words = field_profile_check;
namespace sections = field_sections;

constexpr const char* kSchema = "capsule.field/1";

/// The project's key that names the profile, the file a new one gets, and the engine's own.
constexpr const char* kKey = "field";
constexpr const char* kStandardFile = "reference/field.json";
constexpr const char* kEngineFile = "src/overworld/field_default.json";

/// The entry of a choice that stands for the engine's way.
constexpr const char* kOwnFade = "the runner's own (linear)";
constexpr const char* kWholeFrame = "the frame";

/// Widths in characters.
constexpr float kFieldWidth = 72;
constexpr float kChoiceWidth = 30;
constexpr float kNumberWidth = 48;
constexpr float kFrameWidth = 8;

/// Lines the table with the covered frames has.
constexpr float kFrameLines = 7;

/// A text for each of a number of names.
using Texts = std::vector<std::pair<std::string, std::string>>;

const Texts kStepTexts = {
   {"spotter", "a spotter's approach takes the frame"},
   {"on_frame", "an on-frame trigger takes it (its script starts at the event's turn)"},
   {"on_step", "a finished step: the game's hook may name a script (hook)"},
   {"check", "a game check when nothing took the frame: an encounter check (hook)"},
   {"event", "the field's event: a warp, a script (with a hook: the game's)"},
   {"expiry", "a timed field effect's expiry message"},
   {"trigger", "an on-frame trigger when nothing took the frame and the field is free"},
   {"frame_trigger", "an on-frame trigger whenever no script runs and no event waits"},
};

const Texts kFlagTexts = {
   {"alternate", "Alternate: the background and sprite palettes take turns, two calls a step"},
   {"from_shown", "From the shown: a fade-out starts from the coefficient on screen (under a tint)"},
   {"first_at_once", "First at once: the first call steps without waiting the delay"},
};

const Texts kChoiceTexts = {
   {"toward", "toward the door's cell"}, {"walk_up", "walks up into it"},
   {"door_data", "the door's exit direction"}, {"walk_down", "walks down out of it"},
};

std::string text_of(const Texts& texts, const std::string& name)
{
   auto found = std::ranges::find(texts, name, &Texts::value_type::first);
   return found != texts.end() ? found->second : name;
}

/// Every step event, the plain ones first.
std::vector<std::string> all_steps()
{
   std::vector<std::string> steps = words::plain_steps();
   std::ranges::transform(words::hooked_steps(), std::back_inserter(steps), &words::HookedStep::item);
   return distinct(steps);
}

/// @name A path as the id of a list's entry, and back
///@{
std::string id_of(const frame_tree::Path& path)
{
   std::vector<std::string> places;
   std::ranges::transform(path, std::back_inserter(places), [](size_t place) { return to_text(place); });
   return join(places, ",");
}

frame_tree::Path path_of(const std::string& id)
{
   frame_tree::Path path;

   for (const std::string& place : id.empty() ? std::vector<std::string>() : split(id, ','))
   {
      path.push_back(static_cast<size_t>(written_number(place).value_or(0)));
   }

   return path;
}
///@}

std::vector<ListEntry> entries_of(const std::vector<frame_tree::Node>& nodes)
{
   std::vector<ListEntry> entries;

   for (const frame_tree::Node& node : nodes)
   {
      ListEntry entry;
      entry.id = id_of(node.path);
      entry.text = node.label;
      entry.entries = entries_of(node.nodes);
      entries.push_back(std::move(entry));
   }

   return entries;
}

bool has_entry(const std::vector<ListEntry>& entries, const std::string& id)
{
   return std::ranges::any_of(entries, [&](const ListEntry& entry)
   {
      return entry.id == id || has_entry(entry.entries, id);
   });
}

/// The names in a text, separated by commas.
std::vector<std::string> names_in(const std::string& text)
{
   std::vector<std::string> names;

   for (const std::string& part : split(text, ','))
   {
      if (std::string name = trimmed(part); !name.empty())
      {
         names.push_back(name);
      }
   }

   return names;
}

} // namespace

FieldFramePanel::FieldFramePanel(Document& project, Workspace& workspace, const EngineFinder& engine) :
   OwnFilePanel(project, workspace, kSchema), engine_(engine), stage_(words::stages().front()),
   condition_(words::conditions().front()), step_(all_steps().front())
{
}

std::optional<std::filesystem::path> FieldFramePanel::named_file() const
{
   const json::Value* given = project().data().find(kKey);

   if (given == nullptr || given->is_null())
   {
      return std::nullopt;
   }

   if (given->text() == nullptr || given->text()->empty())
   {
      throw DocumentError(message("'", kKey, "' must be a path relative to the game folder"));
   }

   return full_path(game_folder() / *given->text());
}

void FieldFramePanel::appear()
{
   OwnFilePanel::appear();
   standard_problem_.clear();

   try
   {
      standard_ = json::load(engine_() / kEngineFile);
   }
   catch (const StudioError& e)
   {
      standard_problem_ = message("cannot read the engine's default profile: ", e.what());
   }
}

const json::Object& FieldFramePanel::shown() const
{
   return file() != nullptr ? file()->data() : standard_;
}

// -- showing ----------------------------------------------------------------------------------------------------------

Node FieldFramePanel::view()
{
   bool is_own = file() != nullptr;
   std::vector<Node> items;

   if (is_own)
   {
      items.push_back(nodes::label(file()->path().filename().string(), TextStyle::Heading));
   }
   else
   {
      std::string why = problem().empty() ? "The game names no field profile: the engine's default runs." : problem();
      items.push_back(nodes::label(why, problem().empty() ? TextStyle::Normal : TextStyle::Error));
      items.push_back(nodes::row({
         nodes::label("Shown: the engine's default (read only)."),
         nodes::button("Give the game its own profile", [this] { create(); })
            .with({.tip = "Write the engine's default to reference/field.json and name it in the project",
                   .enabled = problem().empty() && standard_problem_.empty()}),
      }));
   }

   Node content = tab_ == kFade ? fade_tab() : tab_ == kWarp ? warp_tab() : tab_ == kSteps ? step_tab() : frame_tab();

   items.push_back(nodes::tabs({{kFrame, "Frame"}, {kFade, "Fade"}, {kWarp, "Warp"}, {kSteps, "Steps"}}, tab_,
                               content.with({.key = tab_, .enabled = is_own, .fills = true}),
                               [this](const std::string& id)
   {
      tab_ = id;
      refresh();
   }).with({.fills = true}));

   if (!is_own && !standard_problem_.empty())
   {
      items.push_back(nodes::label(standard_problem_, TextStyle::Error));
   }
   else if (std::optional<std::string> refusal = words::problem(shown()))
   {
      items.push_back(nodes::label("The build refuses it: " + *refusal, TextStyle::Error));
   }
   else
   {
      items.push_back(nodes::label("The build accepts it."));
   }

   return nodes::column(std::move(items)).with({.fills = true});
}

Node FieldFramePanel::frame_tab()
{
   std::vector<std::string> parts = frame_tree::parts(shown());

   // The part shown may have gone with an undone step.
   if (part_ && !contains(parts, *part_))
   {
      part_.reset();
      selected_.clear();
   }

   if (!contains(parts, run_part_))
   {
      run_part_ = parts.empty() ? "" : parts.front();
   }

   std::vector<std::string> lists = {kWholeFrame};
   std::vector<std::string> conditions = words::conditions();

   for (const std::string& part : parts)
   {
      lists.push_back("part " + part);
   }

   for (const std::string& condition : words::conditions())
   {
      conditions.push_back(std::string(words::kNot) + condition);
   }

   ChoiceNode list_choice = {"Edit", lists, part_ ? index_of(parts, *part_) + 1 : 0, [this, parts](int index)
   {
      part_ = index > 0 ? frame_tree::Part(parts.at(static_cast<size_t>(index) - 1)) : std::nullopt;
      selected_.clear();
      refresh();
   }};

   ListNode tree;
   tree.entries = entries_of(frame_tree::read(shown(), part_));

   // So may the item chosen.
   if (!selected_.empty() && !has_entry(tree.entries, id_of(selected_)))
   {
      selected_.clear();
   }

   tree.selected = id_of(selected_);
   tree.select = [this](const std::string& id)
   {
      selected_ = path_of(id);
      refresh();
   };

   auto change = [this](const std::string& label, std::function<frame_tree::Path(json::Object&)> work)
   {
      return [this, label, work = std::move(work)] { change_tree(label, work); };
   };

   return nodes::column({
      nodes::row({
         Node{std::move(list_choice)}.with({.fills = true}),
         nodes::button("New part...", [this] { add_part(); })
            .with({.tip = "A list of items the frame runs with a part item, and the game's host may run on its own"}),
         nodes::button("Remove part", [this] { remove_part(); })
            .with({.tip = "The part edited (the frame must not run it)", .enabled = part_.has_value()}),
      }),
      Node{std::move(tree)}.with({.key = kTree, .fills = true}),
      nodes::row({
         nodes::choice("Stage", words::stages(), stage_, [this](const std::string& stage) { stage_ = stage; })
            .with({.fills = true}),
         nodes::button("Add stage", [this] { add_item(stage_); })
            .with({.tip = "After the selected item, or at the end of the selected branch"}),
         nodes::choice("Part", parts, run_part_, [this](const std::string& part) { run_part_ = part; })
            .with({.enabled = !parts.empty(), .fills = true}),
         nodes::button("Run part", [this] { add_item(std::string(words::kPart) + run_part_); })
            .with({.tip = "An item running the chosen part", .enabled = !parts.empty()}),
      }),
      nodes::row({
         nodes::text("Hook name", hook_name_, [this](const std::string& name) { hook_name_ = trimmed(name); })
            .with({.key = kHookName, .fills = true}),
         nodes::button("Add hook", [this]
         {
            hook_name_.empty() ? say("Add hook: name it first") : add_item(std::string(words::kHook) + hook_name_);
         }).with({.tip = "A function of the game's (a link error if it does not define it)"}),
         nodes::button("Add end", [this] { add_item(std::string(words::kEnd)); })
            .with({.tip = "The frame ends here"}),
      }),
      nodes::row({
         nodes::text_or_pick("Condition", condition_, conditions, [this](const std::string& condition)
         {
            condition_ = trimmed(condition);
            refresh();
         }).with({.tip = "An engine condition, \"!\" before one to negate it, or hook_if:NAME (a game function "
                         "answering true or false)", .fills = true}),
         nodes::button("Add choice", change("Add choice", [this](json::Object& profile)
         {
            return frame_tree::insert(profile, part_, selected_, frame_tree::new_choice(condition_));
         })).with({.tip = "A choice with one branch"}),
         nodes::button("Add branch", change("Add branch", [this](json::Object& profile)
         {
            return frame_tree::add_branch(profile, part_, selected_, condition_);
         })).with({.tip = "A when branch, before an else"}),
         nodes::button("Add else", change("Add branch", [this](json::Object& profile)
         {
            return frame_tree::add_branch(profile, part_, selected_, {});
         })).with({.tip = "The last branch"}),
         nodes::button("Set condition", change("Set condition", [this](json::Object& profile)
         {
            frame_tree::set_condition(profile, part_, selected_, condition_);
            return selected_;
         })).with({.tip = "The selected branch's"}),
      }),
      nodes::row({
         nodes::button("Up", change("Move", [this](json::Object& profile)
         {
            return frame_tree::move(profile, part_, selected_, -1);
         })).with({.enabled = !selected_.empty()}),
         nodes::button("Down", change("Move", [this](json::Object& profile)
         {
            return frame_tree::move(profile, part_, selected_, 1);
         })).with({.enabled = !selected_.empty()}),
         nodes::button("Remove", change("Remove", [this](json::Object& profile)
         {
            frame_tree::remove(profile, part_, selected_);
            frame_tree::Path around = selected_;
            around.pop_back();
            return around;
         })).with({.enabled = !selected_.empty()}),
      }),
      hook_field("Walker's input (intent hook)", sections::intent(shown()), "update()'s input",
                 [this](const Hook& name)
      {
         OwnFilePanel::change("Intent hook", [&](json::Object& profile) { sections::set_intent(profile, name); });
      }),
   });
}

Node FieldFramePanel::fade_tab()
{
   std::string style = sections::fade_style(shown());
   bool is_stepped = style == words::kStepped;

   auto number = [&](const char* label, const char* key, int64_t least, int64_t most, bool is_used)
   {
      return nodes::number(label, sections::fade_number(shown(), key), least, most, [this, key](int64_t value)
      {
         change(message("Fade ", key), [&](json::Object& profile) { sections::set_fade_number(profile, key, value); });
      }).with({.key = key, .enabled = is_used, .width = kNumberWidth});
   };

   std::vector<Node> items = {
      nodes::choice("Style", {kOwnFade, words::kLinear, words::kStepped}, style.empty() ? kOwnFade : style,
                    [this](const std::string& chosen)
      {
         change("Fade style", [&](json::Object& profile)
         {
            sections::set_fade_style(profile, chosen == kOwnFade ? "" : chosen);
         });
      }).with({.width = kFieldWidth}),
      number("Frames (linear; 0: the engine's)", sections::kFrames, 0, words::kMostFrames, style == words::kLinear),
      number("Step (stepped, of 16 levels)", sections::kDelta, 1, words::kFullFade, is_stepped),
      number("Hold the last step (calls)", sections::kHold, 0, words::kMostFrames, is_stepped),
   };

   for (const char* key : sections::kFadeFlags)
   {
      items.push_back(nodes::check(text_of(kFlagTexts, key), sections::fade_flag(shown(), key), [this, key](bool is_on)
      {
         change(message("Fade ", key), [&](json::Object& profile) { sections::set_fade_flag(profile, key, is_on); });
      }).with({.key = key, .enabled = is_stepped}));
   }

   items.push_back(nodes::label("The style the warps' fade and white transitions use, and the script fade op. A `fade` "
                                "stage in the frame steps it; without one the warp steps it. Which warps fade white is "
                                "the world's: its fade rules (the World page's Field tab).", TextStyle::Muted));
   return nodes::scroll(nodes::column(std::move(items)));
}

Node FieldFramePanel::warp_tab()
{
   std::vector<Node> items;

   auto choice = [&](const words::WarpChoice& known, const char* label)
   {
      std::vector<std::string> values = {known.standard, known.other};
      std::vector<std::string> options;

      for (const std::string& value : values)
      {
         options.push_back(message(value, ": ", text_of(kChoiceTexts, value)));
      }

      ChoiceNode node = {label, options, index_of(values, sections::warp_choice(shown(), known.key)), {}};
      node.select = [this, values, key = known.key](int index)
      {
         change(message("Warp ", key), [&](json::Object& profile)
         {
            sections::set_warp_choice(profile, key, values.at(static_cast<size_t>(index)));
         });
      };
      items.push_back(Node{std::move(node)}.with({.key = known.key, .width = kFieldWidth}));
   };

   auto list = [&](const sections::HookList& known)
   {
      items.push_back(nodes::text(known.label, join(sections::warp_hooks(shown(), known.key), ", "),
                                  [this, key = known.key](const std::string& text)
      {
         change(message("Warp ", key), [&](json::Object& profile)
         {
            sections::set_warp_hooks(profile, key, names_in(text));
         });
      }).with({.key = known.key, .tip = "Names, separated by commas (empty: none)"}));
   };

   auto hook = [&](const char* key, const char* label, const char* empty)
   {
      items.push_back(hook_field(label, sections::warp_hook(shown(), key), empty, [this, key](const Hook& name)
      {
         change(message("Warp ", key), [&](json::Object& profile) { sections::set_warp_hook(profile, key, name); });
      }));
   };

   auto [leave, covered_until, arrive] = sections::kHookLists;
   auto [enter_door, leave_door] = words::kWarpChoices;
   choice(enter_door, "Enters a door");
   choice(leave_door, "Leaves a door");
   list(leave);
   list(covered_until);

   int64_t frames = sections::load_frames(shown());
   items.push_back(nodes::number("Covered frames (0: it loads the frame it is covered)", frames, 0, words::kMostFrames,
                                 [this](int64_t value)
   {
      change("Covered frames", [&](json::Object& profile) { sections::set_load_frames(profile, value); });
   }).with({.width = kFieldWidth}));

   if (frames > 0)
   {
      TableNode table;
      table.columns = {{"Frame", false, {}, kFrameWidth}, {"Hook on it (empty: none)", true, {}, kNumberWidth}};

      for (int64_t frame = 1; frame <= frames; frame++)
      {
         table.rows.push_back({{to_text(frame)}, {sections::load_frame_hook(shown(), frame).value_or("")}});
      }

      table.commit = [this](int row, int, const std::string& text)
      {
         change("Covered frame hook", [&](json::Object& profile)
         {
            sections::set_load_frame_hook(profile, row + 1, trimmed(text));
         });
      };
      items.push_back(Node{std::move(table)}.with({.key = kFrameHooks, .height = kFrameLines}));
   }

   hook(sections::kLoader, "Loads with (hook)", "the runner loads the destination");
   list(arrive);

   sections::FadeIn fade_in = sections::fade_in(shown());
   auto set_fade_in = [this](const sections::FadeIn& wanted)
   {
      change("Slow fade-in", [&](json::Object& profile) { sections::set_fade_in(profile, wanted); });
   };
   items.push_back(nodes::row({
      hook_field("Slow fade-in while (condition)", fade_in.condition, "the fade-in's own speed",
                 [set_fade_in, fade_in](const Hook& name) { set_fade_in({name, fade_in.step}); })
         .with({.fills = true}),
      nodes::number("Step", fade_in.step, 1, words::kFullFade,
                    [set_fade_in, fade_in](int64_t step) { set_fade_in({fade_in.condition, step}); })
         .with({.key = "fade-in step", .enabled = fade_in.condition.has_value()}),
   }));

   hook(sections::kExit, "Game's exit (condition)", "the runner's fade-in");
   items.push_back(nodes::check("The field runs (idle) in every phase, not only at the doors",
                                sections::field_runs(shown()), [this](bool is_on)
   {
      change("Warp field_runs", [&](json::Object& profile) { sections::set_field_runs(profile, is_on); });
   }));
   items.push_back(hook_field("A script's or a slot's warp starts (hook)", sections::warp_starting(shown()),
                              "the runner's own warp", [this](const Hook& name)
   {
      change("Warp starting hook", [&](json::Object& profile) { sections::set_warp_starting(profile, name); });
   }));
   items.push_back(nodes::label("Hooks are functions of the game's (a link error if it does not define them); a "
                                "condition answers true or false. Empty fields keep the runner's own warp.",
                                TextStyle::Muted));
   return nodes::scroll(nodes::column(std::move(items)));
}

Node FieldFramePanel::step_tab()
{
   std::vector<sections::Step> steps = sections::steps(shown());
   std::vector<std::string> choices;
   ListNode list;
   selected_step_ = std::min(selected_step_, steps.empty() ? 0 : steps.size() - 1);

   for (size_t i = 0; i < steps.size(); i++)
   {
      ListEntry entry;
      entry.id = to_text(i);
      entry.text = steps[i].hook ? message(steps[i].item, ": ", *steps[i].hook) : steps[i].item;
      entry.detail = text_of(kStepTexts, steps[i].item);
      list.entries.push_back(std::move(entry));
   }

   list.selected = to_text(selected_step_);
   list.select = [this](const std::string& id)
   {
      selected_step_ = static_cast<size_t>(written_number(id).value_or(0));
      refresh();
   };

   for (const std::string& step : all_steps())
   {
      choices.push_back(message(step, ": ", text_of(kStepTexts, step)));
   }

   auto move = [this](int step)
   {
      return [this, step]
      {
         change("Move step item", [&](json::Object& profile)
         {
            selected_step_ = sections::move_step(profile, selected_step_, step);
         });
      };
   };

   std::vector<Node> kinds = {nodes::label("No step on:")};
   std::vector<std::string> ticked = sections::no_step_on(shown());

   for (const std::string& kind : words::behavior_kinds())
   {
      kinds.push_back(nodes::check(kind, contains(ticked, kind), [this, kind, ticked](bool is_on)
      {
         std::vector<std::string> wanted = ticked;
         is_on ? wanted.push_back(kind) : static_cast<void>(std::erase(wanted, kind));
         change("No step on", [&](json::Object& profile) { sections::set_no_step_on(profile, wanted); });
      }));
   }

   auto script_hook = [&](const char* key, const char* label)
   {
      return hook_field(label, sections::script_hook(shown(), key), "none", [this, key](const Hook& name)
      {
         change(message("Script ", key, " hook"),
                [&](json::Object& profile) { sections::set_script_hook(profile, key, name); });
      });
   };
   auto cell_hook = [&](const char* key, const char* label)
   {
      return hook_field(label, sections::cell_hook(shown(), key), "none: the engine's own ids",
                        [this, key](const Hook& name)
      {
         change(message("Map edit ", key, " hook"),
                [&](json::Object& profile) { sections::set_cell_hook(profile, key, name); });
      });
   };

   return nodes::column({
      nodes::label("After the field moved the runner makes these checks in order; the first that takes the frame wins, "
                   "and the field's event is handled where \"event\" stands. While the controls are locked only the "
                   "event and frame_trigger run.", TextStyle::Muted),
      Node{std::move(list)}.with({.key = kStepList, .fills = true}),
      nodes::row({
         Node{ChoiceNode{"", choices, index_of(all_steps(), step_), [this](int index)
         {
            step_ = all_steps().at(static_cast<size_t>(index));
         }}}.with({.key = "step", .fills = true}),
         nodes::text("Hook", step_hook_, [this](const std::string& name) { step_hook_ = trimmed(name); })
            .with({.key = kStepHook, .tip = "on_step and check need one; an event may have one",
                   .width = kChoiceWidth}),
      }),
      nodes::row({
         nodes::button("Add", [this] { add_step(); })
            .with({.tip = "Add it at the end (an event replaces the event)"}),
         nodes::button("Remove", [this]
         {
            change("Remove step item",
                   [&](json::Object& profile) { sections::remove_step(profile, selected_step_); });
         }),
         nodes::button("Up", move(-1)).with({.tip = "Earlier: checked first"}),
         nodes::button("Down", move(1)),
      }),
      nodes::row(std::move(kinds)),
      script_hook(sections::kStart, "Before a script starts (hook)"),
      script_hook(sections::kEnd, "Once a script ended (hook)"),
      script_hook(sections::kStop, "Stops a running script (condition)"),
      script_hook(sections::kRelease, "As a script releases the field (hook)"),
      cell_hook("metatile", "A script's metatile (hook)"),
      cell_hook("movement", "A script's movement type (hook)"),
      nodes::check("A spotter's script ended: its group stops spotting until it spawns again",
                   sections::spotters_stop(shown()), [this](bool is_on)
      {
         change("Spotters stop", [&](json::Object& profile) { sections::set_spotters_stop(profile, is_on); });
      }),
   });
}

Node FieldFramePanel::hook_field(const std::string& label, const Hook& hook, const std::string& empty,
                                 const std::function<void(const Hook&)>& set)
{
   return nodes::text(label, hook.value_or(""), [set](const std::string& text)
   {
      std::string name = trimmed(text);
      set(name.empty() ? Hook() : Hook(name));
   }).with({.tip = message("A function's name (empty: ", empty, ")")});
}

// -- changing ---------------------------------------------------------------------------------------------------------

void FieldFramePanel::change_tree(const std::string& label,
                                  const std::function<frame_tree::Path(json::Object&)>& work)
{
   frame_tree::Path made;

   if (change(label, [&](json::Object& profile) { made = work(profile); }))
   {
      selected_ = made;
      refresh();
   }
}

void FieldFramePanel::add_item(const std::string& item)
{
   change_tree("Add " + item, [&](json::Object& profile)
   {
      return frame_tree::insert(profile, part_, selected_, item);
   });
}

void FieldFramePanel::add_part()
{
   ask_text("New part", "Name", "", [this](const std::string& name)
   {
      if (change("New part", [&](json::Object& profile) { frame_tree::add_part(profile, name); }))
      {
         part_ = name;
         selected_.clear();
         refresh();
      }
   });
}

void FieldFramePanel::remove_part()
{
   if (part_)
   {
      change("Remove part " + *part_, [&](json::Object& profile) { frame_tree::remove_part(profile, *part_); });
   }
}

void FieldFramePanel::add_step()
{
   bool takes_hook = std::ranges::find(words::hooked_steps(), step_, &words::HookedStep::item) !=
                     words::hooked_steps().end();
   Hook hook = takes_hook && !step_hook_.empty() ? Hook(step_hook_) : std::nullopt;

   change("Add step item", [&](json::Object& profile)
   {
      selected_step_ = sections::add_step(profile, {step_, hook});
   });
}

void FieldFramePanel::create()
{
   attempt("Own field profile", [&]
   {
      std::filesystem::path path = full_path(game_folder() / kStandardFile);

      if (is_there(path))
      {
         throw DocumentError(message(path.string(), " exists: name it in the project, or move it"));
      }

      write_text_file(path, json::format_as_tools(standard_) + "\n");
      project().edit("Name the field profile", [&] { project().edit_data().set(kKey, kStandardFile); });
      open_named();
   });
}

} // namespace jasper
