/// @file
/// See effects_panel.h.
#include "battle_panels/logic/effects_panel.h"

#include <algorithm>

#include "battle_panels/fields.h"
#include "battle_panels/logic/logic_blocks_part.h"
#include "battle_panels/logic/logic_handlers_part.h"
#include "battle_panels/logic/logic_owners_part.h"
#include "battle_panels/logic/logic_panels.h"
#include "battle_panels/logic/logic_text_part.h"
#include "battles/logic/logic_check.h"
#include "battles/logic/logic_tree.h"
#include "compilers/effects/effect_tree.h"
#include "text.h"

namespace jasper::battle_edits::views
{

bool is_comment(const json::Object& node)
{
   return node.get(effects::kStatement).is(effects::kComment);
}

EffectsPanel::EffectsPanel(BattlePage& page)
   : BattlePanel(page, kEffectsPanel, "Effects"), owners_(std::make_unique<LogicOwnersPart>(*this)),
     handlers_(std::make_unique<LogicHandlersPart>(*this)), blocks_(std::make_unique<LogicBlocksPart>(*this)),
     source_(std::make_unique<LogicTextPart>(*this))
{
}

EffectsPanel::~EffectsPanel() = default;

const std::optional<EffectsPanel::Owner>& EffectsPanel::owner() const
{
   return owner_;
}

std::string EffectsPanel::owner_id() const
{
   return owner_ ? owner_->first + ":" + owner_->second : std::string();
}

const json::Object* EffectsPanel::tree() const
{
   return tree_ ? &*tree_ : nullptr;
}

bool EffectsPanel::is_editable() const
{
   return is_editable_;
}

bool EffectsPanel::is_read() const
{
   return is_read_;
}

const std::optional<NodePath>& EffectsPanel::picked() const
{
   return picked_;
}

std::optional<int> EffectsPanel::handler() const
{
   const int* place = picked_ && picked_->count() > 1 ? std::get_if<int>(&picked_->steps()[1]) : nullptr;
   return place != nullptr ? std::optional(*place) : std::nullopt;
}

const json::Object* EffectsPanel::handler_node() const
{
   const json::Array* all = tree_ ? tree_->array(kHandlers) : nullptr;
   std::optional<int> at = handler();
   bool is_there = all != nullptr && at && *at >= 0 && static_cast<size_t>(*at) < all->size();
   return is_there ? (*all)[static_cast<size_t>(*at)].object() : nullptr;
}

std::optional<std::string> EffectsPanel::file() const
{
   const auto& sources = project().effects();

   if (file_ && sources.contains(*file_))
   {
      return file_;
   }

   return sources.empty() ? std::nullopt : std::optional(sources.begin()->first);
}

Document& EffectsPanel::document(const BattleProject& battle) const
{
   std::optional<std::string> name = file();
   return name ? battle.effect_source(*name) : battle.battle();
}

bool EffectsPanel::pick(const std::string& wanted)
{
   take_typed();
   std::optional<Owner> found = owners_->find(project(), wanted);

   if (found)
   {
      show(found->first, found->second);
   }

   return found.has_value();
}

void EffectsPanel::show(const std::string& kind, const std::string& name)
{
   take_typed();
   owner_ = {kind, name};
   picked_.reset();
   tree_.reset();
   const OwnerRow* row = owners_->row_of(kind, name);
   source_->go_to(row != nullptr ? row->line : 0);
   refresh();
}

void EffectsPanel::select(const std::optional<NodePath>& path)
{
   picked_ = path;
   handlers_->follow();
   blocks_->forget();
   refresh();
}

void EffectsPanel::open_text(const std::string& file, int line)
{
   take_typed();

   if (!file.empty() && file != this->file())
   {
      const OwnerRow* row = owners_->row_at(file, std::max(line, 1));
      owner_ = row != nullptr ? std::optional(Owner(row->kind, row->name)) : owner_;
      picked_.reset();
      tree_.reset();
      file_ = file;
   }

   view_ = kText;
   source_->go_to(line);
   refresh();
}

bool EffectsPanel::change(const std::string& label,
                          const std::function<std::optional<NodePath>(json::Object& tree)>& change)
{
   take_typed();

   if (!is_editable_)
   {
      return false;
   }

   std::optional<NodePath> then;
   bool is_done = edit(label, [&]
   {
      logic_owners::change(project(), owner_id(), label, [&](json::Object& tree) { then = change(tree); });
   });

   if (is_done && then)
   {
      select(then);
   }

   return is_done;
}

void EffectsPanel::renamed(const std::string& name)
{
   if (owner_)
   {
      owner_->second = name;
   }
}

bool EffectsPanel::has_typed() const
{
   return source_->has_typed();
}

void EffectsPanel::take_typed()
{
   source_->take_typed();
}

void EffectsPanel::stop()
{
   take_typed();
}

void EffectsPanel::reset()
{
   BattlePanel::reset();
   owners_->forget();
   source_->forget();
   owner_.reset();
   tree_.reset();
   picked_.reset();
   file_.reset();
}

Node EffectsPanel::build(BattleProject& battle)
{
   read(battle);
   const std::vector<LogicProblem>& problems = logic_check::problems(battle);
   std::optional<LogicProblem> unread;

   for (const auto& [name, document] : battle.effects())
   {
      unread = unread ? unread : logic_sources::problem_of(battle, name);
   }

   Node shown = view_ == kText ? source_->node(battle, problems) : blocks_->node(battle);
   return nodes::split(true, {
      owners_->node(battle),
      handlers_->node(battle),
      nodes::column({
         unread ? std::optional(banner(*unread)) : std::nullopt,
         nodes::tabs({{kBlocks, "Block view"}, {kText, "Text view"}}, view_, shown, [this](const std::string& view)
         {
            take_typed();
            view_ = view;
            refresh();
         }).with({.fills = true}),
         state_of(problems),
      }),
   });
}

void EffectsPanel::read(const BattleProject& battle)
{
   is_read_ = owners_->read(battle);
   const OwnerRow* row = owner_ ? owners_->row_of(owner_->first, owner_->second) : nullptr;
   file_ = row != nullptr ? std::optional(row->file) : file();
   is_editable_ = row != nullptr && is_read_;

   if (is_editable_)
   {
      tree_ = logic_owners::tree_of(battle, owner_id());
   }
   else if (row == nullptr)
   {
      tree_.reset();
   }

   if (!tree_)
   {
      picked_.reset();
   }
   else if (!picked_ || !exists(*picked_))
   {
      picked_ = first_handler();
      handlers_->follow();
      blocks_->forget();
   }
}

bool EffectsPanel::exists(const NodePath& path) const
{
   try
   {
      logic_tree::node_at(*tree_, path);
      return true;
   }
   catch (const DocumentError&)
   {
      return false;
   }
}

std::optional<NodePath> EffectsPanel::first_handler() const
{
   int place = 0;

   for (const json::Object* one : tree_->objects(kHandlers))
   {
      if (!is_comment(*one))
      {
         return NodePath{kHandlers, place};
      }

      place++;
   }

   return std::nullopt;
}

Node EffectsPanel::banner(const LogicProblem& problem)
{
   return nodes::row({
      nodes::label(message("Does not parse: ", problem.text(), ". The blocks show the last version that parsed (read "
                           "only until the text parses again)."), TextStyle::Error).with({.fills = true}),
      nodes::button("Go to", [this, problem] { open_text(problem.file, problem.line); })
         .with({.tip = "Show the error in the text"}),
   });
}

Node EffectsPanel::state_of(const std::vector<LogicProblem>& problems)
{
   auto errors = std::ranges::count_if(problems, &LogicProblem::is_error);
   auto others = std::ssize(problems) - errors;
   std::string text = problems.empty()
      ? "The logic checks." : message(errors, " error(s), ", others, " warning(s) in the logic");
   return nodes::label(text, errors > 0 ? TextStyle::Error : TextStyle::Muted).with({.key = "logic state"});
}

std::unique_ptr<BattlePanel> effects_panel(BattlePage& page)
{
   return std::make_unique<EffectsPanel>(page);
}

} // namespace jasper::battle_edits::views
