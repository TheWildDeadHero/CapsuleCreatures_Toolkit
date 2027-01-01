/// @file
/// The Effects panel: the logic of moves, passives, items and conditions, as blocks and as text.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battles/logic/logic_source.h"
#include "battles/logic/node_path.h"
#include "json/value.h"

namespace jasper::battle_edits::views
{

class LogicBlocksPart;
class LogicHandlersPart;
class LogicOwnersPart;
class LogicTextPart;

/// What its parts share: whose logic is shown and what is chosen in it.
class EffectsPanel : public BattlePanel
{
public:
   /// Its kind and its name.
   using Owner = std::pair<std::string, std::string>;

   /// @name Its two views
   ///@{
   static constexpr const char* kBlocks = "blocks";
   static constexpr const char* kText = "text";
   ///@}

   explicit EffectsPanel(BattlePage& page);
   ~EffectsPanel() override;

   /// Whose logic is shown, or nothing.
   const std::optional<Owner>& owner() const;

   /// The same as "kind:name"; empty for nothing.
   std::string owner_id() const;

   /// The owner's logic as it was when it last parsed, or null without any.
   const json::Object* tree() const;

   /// Whether the owner's logic can be changed: it has some, and the sources parse.
   bool is_editable() const;

   /// Whether the sources parse.
   bool is_read() const;

   /// What is chosen in the logic, or nothing.
   const std::optional<NodePath>& picked() const;

   /// The chosen handler's place, or nothing.
   std::optional<int> handler() const;

   /// The chosen handler, or null.
   const json::Object* handler_node() const;

   /// The source shown as text, or nothing when the battle has none.
   std::optional<std::string> file() const;

   /// Shows an owner, given as "kind:name" or by its name alone.
   bool pick(const std::string& wanted) override;
   void show(const std::string& kind, const std::string& name);
   void select(const std::optional<NodePath>& path);

   /// Shows a place in a source.
   void open_text(const std::string& file, int line);

   /// Changes the owner's logic and selects what the change gives, if anything.
   /// @return whether it went through
   bool change(const std::string& label, const std::function<std::optional<NodePath>(json::Object& tree)>& change);

   /// The shown owner got another name.
   void renamed(const std::string& name);

   bool has_typed() const override;
   void take_typed() override;
   void stop() override;
   void reset() override;

protected:
   Document& document(const BattleProject& battle) const override;
   Node build(BattleProject& battle) override;

private:
   void read(const BattleProject& battle);
   bool exists(const NodePath& path) const;
   std::optional<NodePath> first_handler() const;
   Node banner(const LogicProblem& problem);
   static Node state_of(const std::vector<LogicProblem>& problems);

   std::unique_ptr<LogicOwnersPart> owners_;
   std::unique_ptr<LogicHandlersPart> handlers_;
   std::unique_ptr<LogicBlocksPart> blocks_;
   std::unique_ptr<LogicTextPart> source_;
   std::optional<Owner> owner_;
   std::optional<json::Object> tree_;
   std::optional<NodePath> picked_;
   std::optional<std::string> file_;
   std::string view_ = kBlocks;
   bool is_editable_ = false;
   bool is_read_ = false;
};

/// @name Parts of the tree of an owner's logic
///@{
inline constexpr const char* kHandlers = "handlers";
inline constexpr const char* kBody = "body";
///@}

/// Whether a node of the tree is a comment.
bool is_comment(const json::Object& node);

} // namespace jasper::battle_edits::views
