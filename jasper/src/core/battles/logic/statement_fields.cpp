/// @file
/// See statement_fields.h.
#include "battles/logic/statement_fields.h"

#include <optional>

#include "battles/entry_tools.h"
#include "battles/logic/logic_parts.h"
#include "battles/logic/logic_tree.h"
#include "compilers/effects/effect_actions.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_refs.h"
#include "compilers/effects/effect_tree.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::statement_fields
{

namespace
{

using Kind = StatementField::Kind;

/// A statement of the language itself: its fields, and the keys of its blocks.
struct Control
{
   std::vector<StatementField> fields;
   std::vector<std::string> blocks = {};
};

const OrderedMap<Control>& controls()
{
   static const OrderedMap<Control> kControls = []
   {
      OrderedMap<Control> all;
      StatementField value = {.name = "value", .kind = Kind::Expression};
      all.add("let", {.fields = {{.name = "name", .kind = Kind::Name}, value}});
      all.add("assign", {.fields = {{.name = "target", .kind = Kind::Expression},
                                    {.name = "op", .kind = Kind::Choice, .choices = {"=", "+=", "-="}}, value}});
      all.add("if", {.fields = {{.name = "cond", .kind = Kind::Expression}}, .blocks = {"then", "else"}});
      all.add("chance", {.fields = {{.name = "n", .kind = Kind::Expression}, {.name = "m", .kind = Kind::Expression}},
                         .blocks = {"body", "else"}});
      all.add("repeat", {.fields = {{.name = "count", .kind = Kind::Expression}, {.name = "max", .kind = Kind::Number}},
                         .blocks = {"body"}});
      all.add("for", {.fields = {{.name = "var", .kind = Kind::Name},
                                 {.name = "set", .kind = Kind::Choice, .choices = effects::battler_sets()},
                                 {.name = "of", .kind = Kind::Subject}},
                      .blocks = {"body"}});
      all.add("call", {.fields = {{.name = "sub", .kind = Kind::Name}}});
      all.add("ask", {.fields = {{.name = "kind", .kind = Kind::Choice, .choices = effects::ask_kinds()},
                                 {.name = "who", .kind = Kind::Subject}, {.name = "into", .kind = Kind::Name}}});
      return all;
   }();
   return kControls;
}

/// The fields of a part of an action: one for each word of its flags, otherwise one.
std::vector<StatementField> fields_of(const effects::ActionPart& part)
{
   using Part = effects::ActionPart::Kind;

   switch (part.kind)
   {
   case Part::Flags:
   {
      std::vector<StatementField> flags;

      for (const std::string& flag : part.choices)
      {
         flags.push_back({.name = flag, .kind = Kind::Flag, .is_optional = true});
      }

      return flags;
   }

   case Part::Mode:
      return {{.name = part.field, .kind = Kind::Choice, .choices = part.choices}};

   case Part::Subject:
   case Part::SubjectAfterWord:
      return {{.name = part.field, .kind = Kind::Subject, .is_optional = part.kind == Part::SubjectAfterWord}};

   case Part::Side:
      return {{.name = part.field, .kind = Kind::Side}};

   case Part::Id:
   case Part::OptionalId:
   case Part::IdAfterWord:
      return {{.name = part.field, .kind = Kind::Id, .is_optional = part.kind != Part::Id, .list = part.list}};

   case Part::Expressions:
      return {{.name = part.field, .kind = Kind::Expressions}};

   default:
      return {{.name = part.field, .kind = Kind::Expression, .is_optional = part.kind != Part::Expression}};
   }
}

json::Value value_of(const StatementField& field, const std::string& text)
{
   switch (field.kind)
   {
   case Kind::Flag:
      return true;

   case Kind::Expression:
      return logic_parts::expression(text);

   case Kind::Expressions:
   {
      json::Array list;

      for (const std::string& one : split(text, ','))
      {
         list.add(logic_parts::expression(one));
      }

      return list;
   }

   case Kind::Number:
      if (std::optional<int64_t> number = written_number(text))
      {
         return *number;
      }

      deny(field.name, ": a whole number (got ", json::repr(text), ")");

   default:
      if (!field.choices.empty() && !contains(field.choices, text))
      {
         deny(field.name, ": one of ", join(field.choices, ", "), " (got ", json::repr(text), ")");
      }

      return text;
   }
}

} // namespace

std::vector<std::string> blocks_of(const json::Object& statement)
{
   const Control* control = controls().find(statement.text_or(effects::kStatement, ""));
   return control != nullptr ? control->blocks : std::vector<std::string>();
}

std::vector<StatementField> of(const json::Object& statement)
{
   std::string kind = statement.text_or(effects::kStatement, "");

   if (const Control* control = controls().find(kind))
   {
      return control->fields;
   }

   const effects::ActionSpec* action = effects::actions().find(kind);
   std::vector<StatementField> fields;

   for (const effects::ActionPart& part : action != nullptr ? action->parts : std::vector<effects::ActionPart>())
   {
      for (StatementField& field : fields_of(part))
      {
         fields.push_back(std::move(field));
      }
   }

   return fields;
}

std::string text_of(const json::Object& statement, const StatementField& field)
{
   const json::Value* value = statement.find(field.name);

   if (value == nullptr || value->is_null())
   {
      return "";
   }

   switch (field.kind)
   {
   case Kind::Flag:
      return value->flag() != nullptr && *value->flag() ? "1" : "";

   case Kind::Expression:
      return effects::format_expression(*value);

   case Kind::Expressions:
   {
      const json::Array* list = value->array();
      std::vector<std::string> texts;

      for (size_t i = 0; list != nullptr && i < list->size(); i++)
      {
         texts.push_back(effects::format_expression((*list)[i]));
      }

      return join(texts, ", ");
   }

   default:
      return json::words(*value);
   }
}

void set(json::Object& tree, const NodePath& path, const StatementField& field, const std::string& text)
{
   json::Object* node = path.empty() ? &tree : logic_tree::edit_node_at(tree, path).edit_object();

   if (node == nullptr)
   {
      deny("no statement at ", path.shown());
   }

   std::string given = trimmed(text);

   if (!given.empty())
   {
      node->set(field.name, value_of(field, given));
   }
   else if (field.is_optional)
   {
      node->remove(field.name);
   }
   else
   {
      deny(field.name, " needs a value");
   }
}

} // namespace jasper::battle_edits::statement_fields
