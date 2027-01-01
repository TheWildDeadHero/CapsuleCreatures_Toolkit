/// @file
/// See anim_script_panel.h.
#include "asset_panels/anim_script_panel.h"

#include <algorithm>
#include <array>
#include <limits>

#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kBankWidth = 34;
constexpr float kStateWidth = 30;
constexpr float kLifeWidth = 46;
constexpr int kMostFrames = 10000;
constexpr const char* kNextMark = "\u25b6 ";
constexpr const char* kNothing = "-";

/// The kinds of symbols that live for some frames, by their number.
constexpr std::array<const char*, 3> kVisualKinds = {"sprite", "visual task", "sound task"};

/// The columns of the lifetimes' table.
enum LifeColumn : size_t
{
   kSymbol,
   kKind,
   kFrames,
   kArgument,
   kOffset,
};

std::string list_of(const std::vector<std::string>& texts, const std::string& none)
{
   return texts.empty() ? none : join(texts, ", ");
}

} // namespace

AnimScriptPanel::AnimScriptPanel(AssetSession& session) : AssetPanel(session), bar_([this] { return run_view(); })
{
   adopt(bar_);
}

void AnimScriptPanel::stop()
{
   bar_.stop();
}

void AnimScriptPanel::documents_changed()
{
   if (!is_started_)
   {
      is_started_ = true;
      open_sample(false);
   }
}

bool AnimScriptPanel::open_bank(const std::filesystem::path& path)
{
   try
   {
      AnimBank read = anim_scripts::load(path);
      commands_ = read.commands();
      problems_ = read.problems();
      bank_ = std::move(read);
      path_ = path;
      script_ = 0;
   }
   catch (const StudioError& e)
   {
      say(message("Open bank: ", e.what()));
      return false;
   }

   options_.lifetimes.clear();
   start();
   return true;
}

void AnimScriptPanel::open_sample(bool is_asked)
{
   std::filesystem::path sample;

   try
   {
      sample = anim_scripts::sample(session().engine());
   }
   catch (const StudioError& e)
   {
      // Without the engine the panel waits for a bank.
      if (is_asked)
      {
         say(message("Open bank: ", e.what()));
      }

      return;
   }

   if (open_bank(sample))
   {
      options_.lifetimes = anim_scripts::sample_lifetimes();
      start();
   }
}

void AnimScriptPanel::start()
{
   if (!bank_)
   {
      return;
   }

   timeline_.reset();
   run_.emplace(*bank_, script_, options_);
   timeline_.emplace(*run_, session().page_font());
   bar_.set_range(0, static_cast<int>(run_->states().size()) - 1, 0);
   refresh();

   const AnimState& last = run_->states().back();
   std::string name = bank_->scripts.empty() ? "script" : bank_->scripts.at(static_cast<size_t>(script_)).name;
   say(last.error.empty() ? message(name, " ends on frame ", last.frame)
                          : message(name, " stops on frame ", last.frame, ": ", last.error));
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node AnimScriptPanel::view()
{
   return nodes::split(true, {bank_view().with({.width = kBankWidth}), nodes::embedded(bar_).with({.fills = true}),
                              lifetimes_view().with({.width = kLifeWidth})}).with({.fills = true});
}

Node AnimScriptPanel::bank_view()
{
   std::vector<ListEntry> entries;
   std::string verdict;

   if (bank_)
   {
      for (const AnimScript& script : bank_->scripts)
      {
         entries.push_back({.id = std::to_string(entries.size()),
                            .text = script.name.empty() ? "(unnamed)" : script.name,
                            .detail = "@" + anim_scripts::address_text(script.address)});
      }

      verdict = problems_.empty() ? "The engine's check finds no problem." : join(problems_, "\n");
   }

   return nodes::column({
      nodes::label(path_.empty() ? "No bank" : path_.filename().string())
         .with({.key = "bank", .tip = path_.string()}),
      nodes::row({
         nodes::button("Open bank...", [this]
         {
            open_file({"Open animation bank", {"canim", "canm", "bin"}},
                      [this](const std::filesystem::path& path) { open_bank(path); });
         }).with({.tip = "A .canim text or a bank file"}),
         nodes::button("Sample", [this] { open_sample(true); })
            .with({.tip = "The engine sandbox's script (apps/sandbox_anim/data/shapes.canim: simple shapes)"}),
      }),
      nodes::list(std::move(entries), bank_ ? std::to_string(script_) : "", [this](const std::string& chosen)
      {
         script_ = static_cast<int>(place_of(chosen));
         start();
      }).with({.key = kScripts, .fills = true}),
      nodes::label(verdict, style_of(!problems_.empty())).with({.key = kProblems}),
   });
}

Node AnimScriptPanel::run_view()
{
   if (!run_ || !timeline_)
   {
      return nodes::label("Open a bank to run its scripts.");
   }

   return nodes::split(true, {
      nodes::split(false, {
         listing().with({.fills = true}),
         nodes::scroll(timeline_->view(bar_.frame(), [this](int frame) { bar_.go_to(frame); })).with({.fills = true}),
      }).with({.fills = true}),
      state_view().with({.width = kStateWidth}),
   }).with({.fills = true});
}

Node AnimScriptPanel::listing() const
{
   const AnimState& state = run_->states().at(static_cast<size_t>(bar_.frame()));
   TableNode table = {};
   table.columns = {{"Label"}, {"Address"}, {"Command"}, {"Operands"}, {"Lane"}};

   for (const AnimCommand& command : commands_)
   {
      bool is_next = state.is_active && command.address == state.pc;
      bool has_run = std::ranges::find(state.ran, command.address) != state.ran.end();
      std::vector<std::string> names;

      for (const AnimScript& script : bank_->scripts)
      {
         if (static_cast<int64_t>(script.address) == command.address)
         {
            names.push_back(script.name);
         }
      }

      if (is_next)
      {
         table.selected = static_cast<int>(table.rows.size());
      }

      std::vector<TableNode::Cell>& row = table.rows.emplace_back();

      for (const std::string& text : {message(is_next ? kNextMark : "", join(names, ", ")),
                                      anim_scripts::address_text(command.address), command.signature.name,
                                      anim_scripts::text_of(*bank_, command), anim_scripts::lane_of(command)})
      {
         TableNode::Cell& cell = row.emplace_back();
         cell.text = text;
         cell.is_marked = has_run;
      }
   }

   return Node{std::move(table)}.with({.key = kListing});
}

Node AnimScriptPanel::state_view() const
{
   const AnimState& state = run_->states().at(static_cast<size_t>(bar_.frame()));
   std::vector<std::string> args;
   std::vector<std::string> stack;
   std::vector<std::string> alive;
   std::ranges::transform(state.args, std::back_inserter(args), [](int arg) { return std::to_string(arg); });
   std::ranges::transform(state.stack, std::back_inserter(stack), anim_scripts::address_text);
   std::ranges::transform(run_->alive_at(bar_.frame()), std::back_inserter(alive), &AnimVisual::name);
   auto line = [](const std::string& title, const std::string& text)
   {
      return nodes::label(message(title, ": ", text)).with({.key = title});
   };

   return nodes::column({
      line("Mode", !state.is_active ? "stopped" : state.is_waiting ? "wait mode" : "run mode"),
      line("Next command", anim_scripts::address_text(state.pc)),
      line("Frames to wait", std::to_string(state.frames_to_wait)),
      line("Visuals / sound tasks", message(state.visuals, " / ", state.sounds)),
      line("Arguments", list_of(args, kNothing)),
      line("Call stack", list_of(stack, "empty")),
      line("Alive", list_of(alive, "none")),
      line("Error", state.error.empty() ? "none" : state.error),
   });
}

// -- how long visuals live --------------------------------------------------------------------------------------------

Node AnimScriptPanel::lifetimes_view()
{
   TableNode table = {};
   table.columns = {{"Symbol"}, {"Kind"}, {.title = "Frames", .is_text = true},
                    {.title = "From argument", .is_text = true}, {.title = "Offset", .is_text = true}};
   std::ranges::transform(visual_symbols(), std::back_inserter(table.rows),
                          [this](const AnimSymbol& symbol) { return life_row(symbol); });
   table.commit = [this](int row, int column, const std::string& text)
   {
      set_life(static_cast<size_t>(row), static_cast<size_t>(column), text);
   };

   return nodes::column({
      nodes::label("How long visuals live (the game's code decides):"),
      Node{std::move(table)}.with({.key = kLifetimes, .fills = true}),
      setting("Default lifetime", options_.default_lifetime.frames, 1,
              "Frames a visual lives when its row says nothing"),
      setting("Sound plays (frames)", options_.sound_frames, 0, "The game's sound_busy hook: frames a sound plays"),
      setting("Frame limit", options_.most_frames, 1, "Frames run at most"),
   });
}

Node AnimScriptPanel::setting(const std::string& label, int& held, int lowest, const std::string& tip)
{
   return nodes::number(label, held, lowest, kMostFrames, [this, &held](int64_t number)
   {
      held = static_cast<int>(number);
      start();
   }).with({.tip = tip});
}

std::vector<AnimSymbol> AnimScriptPanel::visual_symbols() const
{
   std::vector<AnimSymbol> symbols;

   if (bank_)
   {
      std::ranges::copy_if(bank_->symbols, std::back_inserter(symbols), [](const AnimSymbol& symbol)
      {
         return symbol.kind < static_cast<int>(kVisualKinds.size());
      });
   }

   return symbols;
}

std::vector<TableNode::Cell> AnimScriptPanel::life_row(const AnimSymbol& symbol) const
{
   static const AnimLifetime kUsual;
   auto found = options_.lifetimes.find(symbol.name);
   bool is_given = found != options_.lifetimes.end();
   const AnimLifetime& life = is_given ? found->second : kUsual;
   return {{symbol.name},
           {kVisualKinds.at(static_cast<size_t>(symbol.kind))},
           {is_given && !life.from_arg ? std::to_string(life.frames) : ""},
           {life.from_arg ? std::to_string(*life.from_arg) : ""},
           {life.offset != 0 ? std::to_string(life.offset) : ""}};
}

void AnimScriptPanel::set_life(size_t row, size_t column, const std::string& text)
{
   AnimSymbol symbol = visual_symbols().at(row);
   std::vector<TableNode::Cell> cells = life_row(symbol);
   cells.at(column).text = text;
   std::array<std::optional<int>, kOffset + 1> values;

   for (size_t i = kFrames; i <= kOffset; i++)
   {
      std::string cell = trimmed(cells[i].text);
      std::optional<int64_t> number = written_number(cell);

      if (!cell.empty() && !number)
      {
         refresh();
         say(message("Lifetime of ", symbol.name, ": ", cell, " is not a number"));
         return;
      }

      if (number)
      {
         values[i] = static_cast<int>(std::clamp<int64_t>(*number, std::numeric_limits<int16_t>::min(), kMostFrames));
      }
   }

   if (values[kArgument] && (*values[kArgument] < 0 || *values[kArgument] >= AnimBank::kMaxArguments))
   {
      refresh();
      say(message("Lifetime of ", symbol.name, ": argument ", *values[kArgument], " is outside 0 to ",
                  AnimBank::kMaxArguments - 1));
      return;
   }

   if (!values[kFrames] && !values[kArgument])
   {
      options_.lifetimes.erase(symbol.name);
   }
   else
   {
      int frames = values[kFrames].value_or(0);
      options_.lifetimes[symbol.name] = {frames == 0 ? AnimLifetime::kDefault : frames, values[kArgument],
                                         values[kOffset].value_or(0)};
   }

   start();
}

} // namespace jasper
