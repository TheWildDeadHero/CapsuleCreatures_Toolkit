/// @file
/// See logic_owners.h.
#include "battles/logic/logic_owners.h"

#include <algorithm>
#include <filesystem>

#include "battles/entry_tools.h"
#include "battles/logic/logic_parts.h"
#include "collections.h"
#include "compilers/battles/logic_sources.h"
#include "compilers/effects/effect_error.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_parser.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits
{

std::string OwnerRow::id() const
{
   return kind + ":" + name;
}

namespace logic_owners
{

namespace
{

constexpr const char* kOwner = "owner";
constexpr const char* kHandlers = "handlers";
constexpr const char* kKind = "kind";
constexpr const char* kText = "text";
constexpr const char* kSchemaKey = "schema";
constexpr const char* kFolder = "effects/";

bool is_global(const std::string& kind)
{
   return kind == effects::hooks::kGlobal;
}

/// What a member of an owner is: one of members(), or null for a comment.
const std::string* member_of(const json::Object& handler)
{
   for (const std::string& member : members())
   {
      if (handler.contains(member))
      {
         return &member;
      }
   }

   return nullptr;
}

/// An id's kind, which may be left out, and name.
std::pair<std::optional<std::string>, std::string> parts_of(const std::string& id)
{
   size_t colon = id.find(':');

   if (colon != std::string::npos && colon > 0 && contains(kinds(), id.substr(0, colon)))
   {
      return {id.substr(0, colon), id.substr(colon + 1)};
   }

   return {std::nullopt, id};
}

void check_kind(const std::string& kind)
{
   if (!contains(kinds(), kind))
   {
      deny("unknown owner kind ", json::repr(kind), " (a battle's logic has ", join(kinds(), ", "), ")");
   }
}

void check_entry(const BattleProject& project, const std::string& kind, const std::string& name)
{
   if (!contains(entry_names(project, kind), name))
   {
      deny("no ", kind, " ", json::repr(name), " in the battle manifest's ", list_of(kind));
   }
}

/// The only owner of a text.
json::Object single_owner(const std::string& text, const std::string& what)
{
   json::Value tree;

   try
   {
      tree = effects::parse_tree(text, what);
   }
   catch (const effects::EffectError& error)
   {
      throw DocumentError(error.what());
   }

   const json::Array* owners = tree.object()->array("owners");
   const json::Object* only = owners != nullptr && owners->size() == 1 ? (*owners)[0].object() : nullptr;

   if (only == nullptr || !only->contains(kOwner))
   {
      deny(what, ": give exactly one owner block (no comments outside it)");
   }

   return *only;
}

/// A tree that reads back as it is written; anything else is refused.
json::Object checked_tree(const json::Object& tree)
{
   json::Object node = tree;
   node.remove(kSchemaKey);
   std::string text;

   try
   {
      text = logic_parts::owner_text(node);
   }
   catch (const ManifestError& error)
   {
      deny("the AST is malformed (", error.what(), ")");
   }

   if (single_owner(text + "\n", "the formatted owner") != node)
   {
      deny("the AST does not round-trip through the formatter (a node is malformed)");
   }

   return node;
}

/// The source new logic of a kind goes into, or nothing when there is none.
std::optional<std::string> usual_source(const BattleProject& project, const std::string& kind)
{
   for (const SharedSource& source : logic_sources::all(project))
   {
      if (std::ranges::any_of(source->owners, [&](const LogicSource::Owner& one) { return one.span.kind == kind; }))
      {
         return source->file;
      }
   }

   std::vector<std::string> files = project.effects().names();

   for (const std::string& file : files)
   {
      if (std::filesystem::path(file).stem() == list_of(kind))
      {
         return file;
      }
   }

   return files.empty() ? std::nullopt : std::optional(files[0]);
}

} // namespace

const LogicSource::Owner& Found::owner() const
{
   return source->owners[index];
}

const std::vector<std::string>& members()
{
   static const std::vector<std::string> kMembers = {"on", "phase", "point", "sub"};
   return kMembers;
}

const std::vector<std::string>& kinds()
{
   static const std::vector<std::string> kKinds = []
   {
      std::vector<std::string> found;

      for (const auto& [kind, list] : battles::LogicSources::kinds())
      {
         found.push_back(kind);
      }

      found.emplace_back(effects::hooks::kGlobal);
      return found;
   }();
   return kKinds;
}

std::vector<OwnerRow> all(const BattleProject& project, const std::optional<std::string>& kind)
{
   if (kind)
   {
      check_kind(*kind);
   }

   std::vector<OwnerRow> rows;

   for (const SharedSource& source : logic_sources::all(project))
   {
      for (const auto& [node, span] : source->owners)
      {
         if (!kind || span.kind == *kind)
         {
            auto count = std::ranges::count_if(node->objects(kHandlers), [](const json::Object* handler)
            {
               return member_of(*handler) != nullptr;
            });
            rows.push_back({.kind = span.kind, .name = span.name, .file = source->file, .line = span.line,
                            .handlers = static_cast<int>(count)});
         }
      }
   }

   return rows;
}

bool has(const BattleProject& project, const std::string& kind, const std::string& name)
{
   return std::ranges::any_of(all(project), [&](const OwnerRow& row) { return row.kind == kind && row.name == name; });
}

Found find(const BattleProject& project, const std::string& id)
{
   auto [kind, name] = parts_of(id);
   std::vector<Found> found;

   for (const SharedSource& source : logic_sources::all(project))
   {
      for (size_t i = 0; i < source->owners.size(); i++)
      {
         const OwnerSpan& span = source->owners[i].span;

         if (span.name == name && (!kind || span.kind == *kind))
         {
            found.push_back({.source = source, .index = i});
         }
      }
   }

   if (found.empty())
   {
      deny("no logic for ", json::repr(id), " (add it with: effect add KIND NAME)");
   }

   if (found.size() > 1)
   {
      std::vector<std::string> places;

      for (const Found& one : found)
      {
         places.push_back(message(one.owner().span.kind, ":", name, " in ", one.source->file));
      }

      deny(json::repr(id), " is not unique (", join(places, ", "), "); name it as kind:name");
   }

   return found[0];
}

json::Object tree_of(const BattleProject& project, const std::string& id)
{
   json::Object tree = *find(project, id).owner().node;
   put_first(tree, kSchemaKey, effects::kTreeSchema);
   return tree;
}

std::string text_of(const BattleProject& project, const std::string& id)
{
   Found found = find(project, id);
   const OwnerSpan& span = found.owner().span;
   return found.source->text.substr(span.start, span.end - span.start);
}

void set_tree(BattleProject& project, const std::string& id, const json::Object& tree, const std::string& label)
{
   Found found = find(project, id);
   json::Object node = checked_tree(tree);
   const std::string& kind = found.owner().span.kind;
   const json::Object* owner = node.child(kOwner);

   if (owner == nullptr || !owner->get(kKind).is(kind))
   {
      deny("an owner keeps its kind (", kind, ")");
   }

   write(*found.source->document, found.source->splice(found.index, logic_parts::owner_text(node)), label);
}

void change(BattleProject& project, const std::string& id, const std::string& label,
            const std::function<void(json::Object&)>& change)
{
   json::Object tree = tree_of(project, id);
   change(tree);
   set_tree(project, id, tree, label);
}

void set_text(BattleProject& project, const std::string& id, const std::string& text, const std::string& label)
{
   Found found = find(project, id);
   const OwnerSpan& span = found.owner().span;
   json::Object made = single_owner(text, found.source->file);
   const json::Object& owner = *made.child(kOwner);

   if (!owner.get(kKind).is(span.kind) || !owner.get(kName).is(span.name))
   {
      deny("the text is the logic of ", json::words(owner.get(kKind)), " ", json::repr(owner.get(kName)), ", not of ",
           span.kind, " ", json::repr(span.name));
   }

   size_t start = text.find_first_not_of('\n');
   size_t end = text.find_last_not_of('\n') + 1;
   write(*found.source->document, found.source->splice(found.index, text.substr(start, end - start)), label);
}

std::string add(BattleProject& project, const std::string& kind, const std::string& name,
                const std::optional<std::string>& file, const std::string& label, const json::Array& handlers)
{
   check_kind(kind);

   if (!is_global(kind))
   {
      check_entry(project, kind, name);
   }
   else if (!is_filled(name))
   {
      deny("a global rule needs a name");
   }

   if (has(project, kind, name))
   {
      deny(kind, " ", json::repr(name), " already has logic (in ", find(project, kind + ":" + name).source->file, ")");
   }

   std::optional<std::string> chosen = file ? file : usual_source(project, kind);

   EditGroup::run([&]
   {
      if (!chosen)
      {
         chosen = kFolder + list_of(kind) + kEffectSuffix;
         project.battle().edit(label, [&] { project.battle().edit_data().array_or_new(kEffects).add(*chosen); });
         project.list_new_source(*chosen);
      }

      Document& source = project.effect_source(*chosen);
      std::string text = source.data().text_or(kText, "");
      json::Object head = {{kKind, kind}, {kName, name}};
      std::string block = logic_parts::owner_text({{kOwner, head}, {kHandlers, handlers}});
      std::string before = is_filled(text) ? text.substr(0, text.find_last_not_of('\n') + 1) + "\n\n" : std::string();
      write(source, before + block + "\n", label);
   });

   return *chosen;
}

void remove(BattleProject& project, const std::string& id, const std::string& label)
{
   Found found = find(project, id);
   write(*found.source->document, found.source->splice(found.index, std::nullopt), label);
}

void rename(BattleProject& project, const std::string& id, const std::string& name, const std::string& label)
{
   Found found = find(project, id);
   const OwnerSpan& span = found.owner().span;

   if (name == span.name)
   {
      return;
   }

   if (!is_global(span.kind))
   {
      check_entry(project, span.kind, name);
   }

   if (has(project, span.kind, name))
   {
      deny(span.kind, " ", json::repr(name), " already has logic");
   }

   json::Object node = *found.owner().node;
   node.edit_child(kOwner)->set(kName, name);
   write(*found.source->document, found.source->splice(found.index, logic_parts::owner_text(node)), label);
}

std::vector<std::string> format_all(BattleProject& project, bool writes, const std::string& label)
{
   std::vector<std::string> changed;

   for (const SharedSource& source : logic_sources::all(project))
   {
      std::string canonical = effects::format_logic(source->tree);

      if (canonical != source->text)
      {
         changed.push_back(source->file);

         if (writes)
         {
            write(*source->document, canonical, label);
         }
      }
   }

   return changed;
}

void write(Document& source, const std::string& text, const std::string& label)
{
   if (!source.data().get(kText).is(text))
   {
      source.edit(label, [&] { source.edit_data().set(kText, text); });
   }
}

std::vector<HandlerRow> handlers(const BattleProject& project, const std::string& id)
{
   Found found = find(project, id);
   const json::Array* list = found.owner().node->array(kHandlers);
   std::vector<HandlerRow> rows;

   for (size_t i = 0; list != nullptr && i < list->size(); i++)
   {
      const json::Object* handler = (*list)[i].object();
      const std::string* member = handler != nullptr ? member_of(*handler) : nullptr;

      if (member != nullptr)
      {
         const json::Array* body = handler->array("body");
         const json::Value* when = handler->find("when");
         const bool* per_foe = handler->get(effects::hooks::kPerFoe).flag();
         rows.push_back({.index = static_cast<int>(i), .member = *member, .name = handler->text_or(*member, ""),
                         .per_foe = per_foe != nullptr && *per_foe,
                         .when = when != nullptr ? effects::format_expression(*when) : std::string(),
                         .statements = body != nullptr ? static_cast<int>(body->size()) : 0});
      }
   }

   return rows;
}

std::map<std::pair<std::string, std::string>, std::vector<std::string>> member_names(const BattleProject& project)
{
   std::map<std::pair<std::string, std::string>, std::vector<std::string>> found;

   for (const SharedSource& source : logic_sources::all(project))
   {
      for (const auto& [node, span] : source->owners)
      {
         std::vector<std::string>& names = found[{span.kind, span.name}];

         for (const json::Object* handler : node->objects(kHandlers))
         {
            if (const std::string* member = member_of(*handler))
            {
               names.push_back(handler->text_or(*member, ""));
            }
         }
      }
   }

   return found;
}

std::vector<std::string> entry_names(const BattleProject& project, const std::string& kind)
{
   if (!is_global(kind))
   {
      return names(project.data_of(list_of(kind)), list_of(kind));
   }

   return mapped(all(project, kind), [](const OwnerRow& row) { return row.name; });
}

std::string list_of(const std::string& kind)
{
   return is_global(kind) ? "field" : battles::LogicSources::list_of_kind(kind);
}

} // namespace logic_owners

} // namespace jasper::battle_edits
