/// @file
/// See effect_formatter.h.
#include "compilers/effects/effect_formatter.h"

#include <deque>

#include "collections.h"
#include "compilers/effects/effect_actions.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_numbers.h"
#include "compilers/effects/effect_refs.h"
#include "compilers/effects/effect_tree.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::effects
{

namespace
{

/// How strongly operators bind.
enum Precedence : int
{
   kOr = 1,
   kAnd,
   kEqual,
   kCompare,
   kShift,
   kSum,
   kProduct,
   kUnary,
};

int precedence_of(const std::string& op)
{
   static const std::vector<std::pair<std::string, int>> levels =
   {
      {"or", kOr}, {"and", kAnd}, {"==", kEqual}, {"!=", kEqual}, {"<", kCompare}, {"<=", kCompare}, {">", kCompare},
      {">=", kCompare}, {"<<", kShift}, {">>", kShift}, {"+", kSum}, {"-", kSum}, {"*", kProduct}, {"/", kProduct},
      {"%", kProduct},
   };
   int place = place_of_first(levels, [&](const auto& level) { return level.first == op; });

   if (place < 0)
   {
      throw EffectError("unknown operator " + json::repr(op));
   }

   return at(levels, place).second;
}

std::string format_ref(const json::Object& node)
{
   const std::string& name = text_of(node, "ref");
   const std::string* of = node.text("of");
   std::string text = of != nullptr ? message("side(", *of, ").", name.substr(name.find('.') + 1)) : name;
   const json::Value* argument = node.find("arg");

   if (argument == nullptr)
   {
      return text;
   }

   std::string shown = argument->text() != nullptr ? format_id(*argument->text()) : json::words(*argument);
   const json::Value* index = node.find("index");
   return message(text, "(", shown, index != nullptr ? ", " + json::words(*index) : std::string(), ")");
}

std::string format_operator(const json::Object& node, int level)
{
   const std::string& op = text_of(node, "op");
   const json::Array& values = list_of(node, "args");

   if (op == "not" || op == "neg")
   {
      std::string text = (op == "not" ? "not " : "-") + format_expression(operand_of(values, 0), kUnary);
      return level > kUnary ? message("(", text, ")") : text;
   }

   int own = precedence_of(op);
   std::string both = message(format_expression(operand_of(values, 0), own), " ", op, " ",
                              format_expression(operand_of(values, 1), own + 1));
   return level > own ? message("(", both, ")") : both;
}

/// A value of an action as its statement writes it.
std::string shown_part(const ActionPart& part, const json::Value& value)
{
   auto text = [&]() -> const std::string&
   {
      if (value.text() == nullptr)
      {
         throw EffectError("not a name: " + json::repr(value));
      }

      return *value.text();
   };

   switch (part.kind)
   {
   case ActionPart::Kind::Subject:
   case ActionPart::Kind::Mode:
   case ActionPart::Kind::SubjectAfterWord:
      return text();

   case ActionPart::Kind::Side:
      return message("side(", json::words(value), ")");

   case ActionPart::Kind::Id:
   case ActionPart::Kind::OptionalId:
   case ActionPart::Kind::IdAfterWord:
      return format_id(text());

   case ActionPart::Kind::Expressions:
      if (value.array() == nullptr)
      {
         throw EffectError("not a list: " + json::repr(value));
      }

      return names_joined(*value.array(), [](const json::Value& one) { return format_expression(one); });

   default:
      return format_expression(value);
   }
}

std::string format_action(const json::Object& node, const ActionSpec& spec)
{
   std::vector<std::string> words = {spec.name};

   for (const ActionPart& part : spec.parts)
   {
      if (part.kind == ActionPart::Kind::Flags)
      {
         append(words, kept(part.choices, [&](const std::string& flag) { return is_set(node, flag); }));
         continue;
      }

      if (const json::Value* value = node.find(part.field))
      {
         if (!part.word.empty())
         {
            words.push_back(part.word);
         }

         words.push_back(shown_part(part, *value));
      }
   }

   return join(words, " ");
}

/// A statement of one line, without its end.
std::string format_simple(const json::Object& node)
{
   const std::string* kind = node.text(kStatement);
   auto word = [&](std::string_view key) { return json::words(value_of(node, key)); };
   auto value = [&](std::string_view key) { return format_expression(value_of(node, key)); };

   if (kind == nullptr)
   {
      throw EffectError("unknown statement None");
   }

   if (*kind == "let")
   {
      return message("let ", word("name"), " = ", value("value"));
   }

   if (*kind == "assign")
   {
      return message(value("target"), " ", word("op"), " ", value("value"));
   }

   if (*kind == "call")
   {
      return "call " + word("sub");
   }

   if (*kind == "yield" || *kind == "stop" || *kind == "fail" || *kind == "return")
   {
      return *kind;
   }

   if (*kind == "ask")
   {
      return message("ask ", word("kind"), " ", word("who"), " into ", word("into"));
   }

   if (const ActionSpec* spec = actions().find(*kind))
   {
      return format_action(node, *spec);
   }

   throw EffectError("unknown statement " + json::repr(*kind));
}

class Writer
{
public:
   void owner(const json::Object& node);
   void handler(const json::Object& node);
   void statement(const json::Object& node, int depth);
   void comment(const json::Object& node, int depth);

   void add(std::string line)
   {
      lines_.push_back(std::move(line));
   }

   const std::vector<std::string>& lines() const
   {
      return lines_;
   }

private:
   static std::string lead(int depth);
   void block(const std::string& head, const json::Array& body, int depth);

   /// Opens a bracket behind the last line.
   void open_block(const json::Array& body, int depth);
   void if_chain(const json::Object& node, int depth, const std::string& head);

   std::vector<std::string> lines_;
};

std::string Writer::lead(int depth)
{
   std::string text;

   for (int i = 0; i < depth; i++)
   {
      text += kSourceIndent;
   }

   return text;
}

void Writer::comment(const json::Object& node, int depth)
{
   const std::string& words = text_of(node, "text");
   std::string text = words.empty() ? "#" : "# " + words;

   if (is_set(node, "trailing") && !lines_.empty())
   {
      lines_.back() += kSourceIndent + text;
   }
   else
   {
      add(lead(depth) + text);
   }
}

void Writer::block(const std::string& head, const json::Array& body, int depth)
{
   add(lead(depth) + head);
   open_block(body, depth);
}

void Writer::open_block(const json::Array& body, int depth)
{
   if (body.empty())
   {
      lines_.back() += " {}";
      return;
   }

   lines_.back() += " {";

   for (const json::Object* one : body.objects())
   {
      statement(*one, depth + 1);
   }

   add(lead(depth) + "}");
}

void Writer::if_chain(const json::Object& node, int depth, const std::string& head)
{
   std::string opener = message(head, " ", format_expression(value_of(node, "cond")));

   if (head == "if")
   {
      add(lead(depth) + opener);
   }
   else
   {
      lines_.back() += " " + opener;
   }

   open_block(list_of(node, "then"), depth);
   const json::Array* other = node.array("else");

   if (other == nullptr)
   {
      return;
   }

   // An else that holds nothing but another if goes on the same line.
   std::vector<const json::Object*> inner = other->objects();

   if (other->size() == 1 && inner.size() == 1 && is_statement(*inner.front(), "if"))
   {
      if_chain(*inner.front(), depth, "else if");
      return;
   }

   lines_.back() += " else";
   open_block(*other, depth);
}

void Writer::statement(const json::Object& node, int depth)
{
   if (is_statement(node, kComment))
   {
      comment(node, depth);
   }
   else if (is_statement(node, "if"))
   {
      if_chain(node, depth, "if");
   }
   else if (is_statement(node, "chance"))
   {
      std::string odds = message(format_expression(value_of(node, "n"), kProduct), "/",
                                 format_expression(value_of(node, "m"), kProduct + 1));
      block("chance " + odds, list_of(node, "body"), depth);

      if (const json::Array* other = node.array("else"))
      {
         lines_.back() += " else";
         open_block(*other, depth);
      }
   }
   else if (is_statement(node, "repeat"))
   {
      block(message("repeat ", format_expression(value_of(node, "count")), " max ", json::words(value_of(node, "max"))),
            list_of(node, "body"), depth);
   }
   else if (is_statement(node, "for"))
   {
      block(message("for ", json::words(value_of(node, "var")), " in ", json::words(value_of(node, "set")), "(",
                    json::words(value_of(node, "of")), ")"),
            list_of(node, "body"), depth);
   }
   else
   {
      add(message(lead(depth), format_simple(node), ";"));
   }
}

void Writer::handler(const json::Object& node)
{
   if (is_statement(node, kComment))
   {
      comment(node, 1);
      return;
   }

   std::string head;

   if (const std::string* sub = node.text("sub"))
   {
      head = "sub " + *sub;
   }
   else if (const std::string* hook = node.text("on"))
   {
      head = message("on ", *hook, is_set(node, hooks::kPerFoe) ? message(" ", hooks::kPerFoe) : std::string());
   }
   else if (const std::string* point = node.text("point"))
   {
      head = "point " + *point;
   }
   else
   {
      head = text_of(node, "phase");
   }

   if (const json::Value* when = node.find("when"))
   {
      head += " when " + format_expression(*when);
   }

   block(head, list_of(node, "body"), 1);
}

void Writer::owner(const json::Object& node)
{
   const json::Object& name = child_of(node, "owner");
   std::string head = message(json::words(value_of(name, "kind")), " ", json::format_flat(value_of(name, "name")));
   std::vector<const json::Object*> found = node.objects("handlers");
   std::deque<const json::Object*> members(found.begin(), found.end());

   if (members.empty() && !node.contains("tags") && !is_set(node, "announce"))
   {
      add(head + " {}");
      return;
   }

   add(head + " {");

   while (!members.empty() && is_statement(*members.front(), kComment) && is_set(*members.front(), "trailing"))
   {
      comment(*members.front(), 1);
      members.pop_front();
   }

   if (const json::Array* tags = node.array("tags"))
   {
      add(message(kSourceIndent, "tags [", names_joined(tags->texts(), format_id), "];"));
   }

   if (is_set(node, "announce"))
   {
      add(message(kSourceIndent, "announce;"));
   }

   for (const json::Object* member : members)
   {
      handler(*member);
   }

   add("}");
}

template <typename Write>
std::string head_line(const json::Object& node, const std::string& missing, Write write)
{
   Writer writer;

   try
   {
      write(writer);
   }
   catch (const StudioError&)
   {
      return "? " + node.text_or(kStatement, missing);
   }

   std::string line = writer.lines().empty() ? "" : trimmed(writer.lines().front());

   for (std::string_view tail : {" {}", " {", ";"})
   {
      if (line.ends_with(tail))
      {
         return line.substr(0, line.size() - tail.size());
      }
   }

   return line;
}

} // namespace

std::string format_logic(const json::Object& tree)
{
   Writer writer;
   const json::Object* previous = nullptr;
   const json::Array* owners = tree.array("owners");

   for (const json::Object* item : owners != nullptr ? owners->objects() : std::vector{&tree})
   {
      bool is_comment = is_statement(*item, kComment);
      bool sticks = previous != nullptr && is_statement(*previous, kComment) && !is_set(*previous, "trailing") &&
         !is_set(*previous, "gap");

      if (previous != nullptr && !(is_comment && is_set(*item, "trailing")) && !sticks)
      {
         writer.add("");
      }

      if (is_comment)
      {
         writer.comment(*item, 0);
      }
      else
      {
         writer.owner(*item);
      }

      previous = item;
   }

   return writer.lines().empty() ? "" : join(writer.lines(), "\n") + "\n";
}

std::string format_body(const json::Array& body)
{
   Writer writer;

   for (const json::Object* statement : body.objects())
   {
      writer.statement(*statement, 0);
   }

   return join(writer.lines(), "\n");
}

std::string format_name(const std::string& name)
{
   static const std::vector<std::string> taken = {"field", "side", "and", "or", "not"};
   bool is_plain = is_plain_identifier(name) && !contains(battlers(), name) && !is_global_ref(name) &&
      !contains(taken, name) && !functions().contains(name);
   return is_plain ? name : json::format_flat(name);
}

std::string format_id(const std::string& name)
{
   return is_plain_identifier(name) ? name : json::format_flat(name);
}

std::string format_expression(const json::Value& node, int level)
{
   if (std::optional<Wide> number = number_in(node))
   {
      std::string text = json::words(node);
      return *number < 0 && level > kUnary ? message("(", text, ")") : text;
   }

   if (node.object() == nullptr)
   {
      throw EffectError("not an expression: " + json::repr(node));
   }

   const json::Object& entry = *node.object();

   if (const std::string* decimals = entry.text("dec"))
   {
      return *decimals;
   }

   if (const std::string* name = entry.text("name"))
   {
      return format_name(*name);
   }

   if (const std::string* subject = entry.text("subject"))
   {
      return *subject;
   }

   if (entry.contains("ref"))
   {
      return format_ref(entry);
   }

   if (const std::string* function = entry.text("call"))
   {
      auto operand = [](const json::Value& one) { return format_expression(one); };
      return message(*function, "(", names_joined(list_of(entry, "args"), operand), ")");
   }

   return format_operator(entry, level);
}

std::string handler_head(const json::Object& handler)
{
   return head_line(handler, "member", [&](Writer& writer) { writer.handler(handler); });
}

std::string statement_head(const json::Object& statement)
{
   return head_line(statement, "member", [&](Writer& writer) { writer.statement(statement, 0); });
}

std::string point_code(const json::Object& handler)
{
   Writer writer;
   writer.handler(handler);

   // The handler stands one level deep in its owner; alone it doesn't.
   const std::string_view indent = kSourceIndent;
   auto moved = [&](const std::string& line) { return line.starts_with(indent) ? line.substr(indent.size()) : line; };
   std::string code = join(mapped(writer.lines(), moved), "\n");
   std::string head = message("point ", handler.text_or("point", ""), " ");
   return code.starts_with(head) ? code.substr(head.size()) : code;
}

} // namespace jasper::effects
