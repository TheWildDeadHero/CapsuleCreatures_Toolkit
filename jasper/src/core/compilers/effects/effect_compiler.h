/// @file
/// Compiles effect logic: checks it, and makes the engine's programs and the functions of the point handlers.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

#include "compilers/effects/effect_actions.h"
#include "compilers/effects/effect_catalog.h"
#include "compilers/effects/effect_error.h"
#include "compilers/effects/effect_events.h"
#include "compilers/effects/effect_messages.h"
#include "compilers/effects/effect_program.h"
#include "compilers/effects/effect_refs.h"
#include "compilers/effects/effect_tree.h"

namespace jasper::effects
{

/// Something a reference was found to be.
struct ResolvedRef
{
   enum class Form
   {
      Get,
      Has,
      Role,
      ItemQuery,
   };

   Form form;
   const RefSpec* spec;
   int subject;
   int first;
   int second = 0;
};

/// Where logic comes from.
struct LogicOrigin
{
   std::string file = {};              ///< The file the messages name.
   const Positions* positions = nullptr;
   const NodeFiles* files = nullptr;   ///< The files of handlers that are from others.
};

class Compiler
{
public:
   /// Compiles owners. What is wrong is in diagnostics() afterwards; with an error the programs are not finished.
   /// @param owners  nodes of owners; comments among them are left out
   static Compiler compile(const std::vector<json::Value>& owners, const Catalog& catalog,
                           const LogicOrigin& origin = {});

   /// The function of one point handler; throws EffectError.
   static PureHandler point_function(const json::Object& handler, const Catalog& catalog);

   /// The range of an expression in a handler, or nothing when it has none.
   /// @param holder  the statement the expression stands in
   static std::optional<Bounds> range_in(const Catalog& catalog, const json::Object& handler,
                                         const json::Value& expression, const json::Object& holder);

   const std::vector<Diagnostic>& diagnostics() const;
   std::vector<Diagnostic> errors() const;
   const std::vector<Owner>& owners() const;
   const std::vector<Program>& programs() const;
   const std::vector<PointFunction>& points() const;
   std::vector<std::string> point_names() const;

private:
   friend class PureBuilder;

   struct PointNode
   {
      int owner;
      const json::Object* node;
      std::string label;
   };

   /// A value's kind, and its number when it is known.
   struct NamedValue
   {
      std::string kind;
      std::optional<int> id;
   };

   using Key = std::pair<int, std::string>;

   Compiler(const Catalog& catalog, const LogicOrigin& origin);

   void run(const std::vector<json::Value>& owners);

   /// @name Messages
   ///@{
   void error(std::string_view code, const json::Object* node, const MessageValues& values = {});
   void warn(std::string_view code, const json::Object* node, const MessageValues& values = {});
   void report(bool is_error, std::string_view code, const json::Object* node, const MessageValues& values);
   bool has_errors() const;
   ///@}

   /// @name Owners and their handlers
   ///@{
   void declare_owner(const json::Object& node, std::set<std::pair<std::string, std::string>>& seen);
   int owner_id(const json::Object& node, const std::string& kind, const std::string& name);
   int tags_of(const json::Object& node);
   void declare_sub(const json::Object& node, int owner, const std::string& label);
   void declare_point(const json::Object& node, Owner& owner, int index, const std::string& label);
   void declare_handler(const json::Object& node, Owner& owner, int index, const std::string& label);
   bool check_handler(const json::Object& node, const std::string& kind, const std::string& hook, bool is_hook);
   ///@}

   /// @name Calls of subs
   ///@{
   void check_calls();
   std::vector<int> calls_of(const Program& one);
   int depth_of(int index, const std::vector<int>& path, std::map<int, std::optional<int>>& depths);
   bool pauses(int index, std::map<int, bool>& known);
   ///@}

   /// @name Statements; those that return a bool say whether the run ends there
   ///@{
   void generate(Program& one);
   bool body(const json::Array& statements);
   int declare(const std::string& name, const json::Object& node, const std::string& kind, std::optional<Bounds> range,
               int slots = 1);
   bool statement(const json::Object& node);
   void must_yield(const json::Object& node, const std::string& what);
   bool if_statement(const json::Object& node);
   bool chance(const json::Object& node);
   bool other_branch(const json::Object& node, int other, int end);
   void repeat(const json::Object& node);
   void loop(const json::Object& node);
   void call_sub(const json::Object& node);
   void ask(const json::Object& node);
   void assign(const json::Object& node);
   void assign_local(const json::Object& node, const std::string& name, const std::string& op);
   bool check_writable(const json::Object& node, const json::Object& target, const ResolvedRef& found);
   ///@}

   /// @name Actions
   ///@{
   bool action(const json::Object& node, const ActionSpec& spec);
   bool check_place(const json::Object& node, const std::string& name);
   void damage(const json::Object& node);
   void modify(const json::Object& node);
   void verdict(const json::Object& node, const std::string& name);
   int text_id(const std::string& name, const json::Object& node);
   void switch_creature(const json::Object& node);
   void plain_action(const json::Object& node, const ActionSpec& spec);
   int part_value(const json::Object& node, const ActionSpec& spec, const ActionPart& part);
   void types(const json::Object& node, const json::Array& given);
   std::optional<int64_t> fixed_value(const json::Value& node);
   int subject_of(const json::Object& node, const ActionSpec& spec);
   int id_of(const json::Object& node, const ActionSpec& spec, int flags);
   void say_at(const json::Object& node);
   void inherit_action(const json::Object& node, const ActionSpec& spec);
   void pad(int count);
   void check_operand(const json::Object& node, const std::string& action, const std::string& field, Bounds allowed);
   void encounter_action(const json::Object& node, const ActionSpec& spec);
   ///@}

   /// @name Values; they put a value on the stack and return its kind
   ///@{
   std::string static_kind(const json::Value& node);
   NamedValue name_value(const json::Object& node, const std::string& expected);
   std::string value(const json::Value& node, const std::string& expected = "");
   std::string reference(const json::Object& node);
   std::string operation(const json::Object& node);
   bool check_call(const json::Object& node, const std::string& name, int count);
   std::string function(const json::Object& node, const std::string& expected);
   void refuse_draw(const json::Object* node, const std::string& what);
   void odds(const json::Object& node, const json::Array& operands);
   int creature(const json::Value& given, const json::Object& node);
   void jump_unless(const json::Value& node, int label);
   void jump_if(const json::Value& node, int label);
   void factor(const json::Value& node);
   ///@}

   /// @name Names and references
   ///@{
   int lookup(const std::string& list, const std::string& name, const json::Object& node, const std::string& what,
              int limit);
   int subject(const std::string& name, const json::Object& node);
   int input_subject(const std::string& name, const json::Object& node);
   int item_slot(const std::string& name, const json::Object& node);
   void check_combines(const std::string& what, const json::Object& node);
   std::pair<std::string, std::string> split_ref(const std::string& name) const;
   const RefSpec* spec_of(const std::string& name) const;
   std::optional<ResolvedRef> resolve(const json::Object& node);
   std::optional<ResolvedRef> resolve_global(const json::Object& node, const std::string& name);
   int field_subject(const std::string& field, const json::Object& node);
   std::optional<ResolvedRef> resolve_role(const RefSpec& spec, int subject, const json::Object& node);
   std::optional<ResolvedRef> resolve_item(const RefSpec& spec, int subject, const json::Object& node);
   std::optional<ResolvedRef> resolve_has(const RefSpec& spec, int subject, const json::Object& node);
   void refuse_argument(const json::Object& node, const std::string& need);
   int argument_of(const RefSpec& spec, const json::Object& node);
   int volatile_slot(const OrderedMap<int>& slots, const std::string& what, const std::string& name,
                     const json::Object& node);
   void read(const ResolvedRef& found);
   ///@}

   /// @name Ranges
   ///@{
   std::optional<Bounds> range_of(const json::Value& node);
   std::optional<Bounds> range_of_ref(const std::string& name);
   std::optional<Bounds> range_of_operation(const json::Object& node);
   std::optional<Bounds> range_of_call(const json::Object& node);
   Bounds division(const json::Object& node, const std::string& op, Bounds a, Bounds b, const char* what);
   Bounds corners(const json::Object& node, Bounds a, Bounds b, Wide (*compute)(Wide, Wide), const char* what);
   Bounds saturating(const json::Object& node, Wide low, Wide high, const char* what);
   bool declare_before(const json::Array* body, const json::Object& holder);
   void declare_from(const json::Object& node);
   ///@}

   /// @name Joining the programs
   ///@{
   void generate_point(const PointNode& point);
   void link();
   void measure(Program& one);
   void check_events(Program& one);
   EventCount cost(int index, int depth);
   EventCount cost(const json::Array* body, int depth, const Program& one, bool is_repeated);
   EventCount statement_cost(const json::Object& node, int depth, const Program& one, bool is_repeated);
   EventCount action_cost(const json::Object& node, const ActionSpec& spec, int depth, const Program& one);
   int own_cost(const std::string& list, const std::string* name, const std::vector<std::string>& hooks, int depth);
   int handlers_cost(const Owner& owner, const std::string& hook, int depth);
   int hook_cost(const std::string& hook, int depth);
   ///@}

   Assembler& code();

   const Catalog& catalog_;
   LogicOrigin origin_;

   std::vector<json::Value> trees_;   ///< The owners' nodes: the programs point into them.
   std::vector<Owner> owners_;
   std::vector<Program> programs_;
   std::vector<PointFunction> points_;
   std::vector<Diagnostic> diagnostics_;

   std::vector<PointNode> point_nodes_;
   std::map<Key, int> subs_;
   std::map<int, std::vector<int>> calls_;
   std::set<int> cyclic_;
   std::set<std::pair<std::string, const json::Object*>> warned_;
   std::map<std::pair<int, int>, EventCount> costs_;
   std::map<std::pair<std::string, int>, int> hook_costs_;

   /// @name What is being compiled
   ///@{
   Context context_;
   Scope scope_;
   Program* program_ = nullptr;
   const json::Object* current_ = nullptr;   ///< The statement, for messages about something without a place.
   int repeats_ = 0;
   ///@}
};

/// Whether an operator compares.
bool compares(std::string_view op);

/// Whether a function gives the kind of value it is given.
bool keeps_kind(std::string_view function);

} // namespace jasper::effects
