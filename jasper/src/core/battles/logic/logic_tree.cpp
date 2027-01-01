/// @file
/// See logic_tree.h.
#include "battles/logic/logic_tree.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "battles/logic/logic_parts.h"
#include "compilers/effects/effect_tree.h"

namespace jasper::battle_edits::logic_tree
{

namespace
{

[[noreturn]] void refuse_step(const NodePath& path, const PathStep& step)
{
   deny("no node at ", path.shown(), " (stopped at ", shown_step(step), ")");
}

/// A place in a list, where negative ones count from the end; the size of the list for none.
size_t index_in(const json::Array& list, int place)
{
   int size = static_cast<int>(list.size());
   return place >= -size && place < size ? static_cast<size_t>(place < 0 ? place + size : place) : list.size();
}

json::Array& edit_block(json::Object& tree, const NodePath& path)
{
   json::Array* block = path.empty() ? nullptr : edit_node_at(tree, path).edit_array();

   if (block == nullptr)
   {
      deny(path.shown(), " is not a block");
   }

   return *block;
}

/// A statement's place in its block.
size_t place_in_block(const json::Object& tree, const NodePath& path)
{
   const int* place = path.place();

   if (place == nullptr)
   {
      deny(path.shown(), " is not a statement's path (it ends with its index in a block)");
   }

   const json::Array* block = path.count() > 1 ? node_at(tree, path.parent()).array() : nullptr;

   if (block == nullptr || *place < 0 || static_cast<size_t>(*place) >= block->size())
   {
      deny("no statement at ", path.shown());
   }

   return static_cast<size_t>(*place);
}

/// The path of a place after a statement was taken out of a block.
NodePath after_removal(const NodePath& path, const NodePath& removed)
{
   NodePath block = removed.parent();

   if (path.count() <= block.count() || !path.is_in(block))
   {
      return path;
   }

   std::vector<PathStep> steps = path.steps();
   int* place = std::get_if<int>(&steps[block.count()]);

   if (place != nullptr && *place > *removed.place())
   {
      --*place;
   }

   return NodePath(std::move(steps));
}

} // namespace

const json::Value& node_at(const json::Object& tree, const NodePath& path)
{
   const json::Value* node = nullptr;

   for (const PathStep& step : path.steps())
   {
      const json::Object* holder = node != nullptr ? node->object() : &tree;
      const json::Array* list = node != nullptr ? node->array() : nullptr;
      const json::Value* next = nullptr;

      if (const std::string* key = std::get_if<std::string>(&step); key != nullptr && holder != nullptr)
      {
         next = holder->find(*key);
      }
      else if (const int* place = std::get_if<int>(&step); place != nullptr && list != nullptr)
      {
         size_t index = index_in(*list, *place);
         next = index < list->size() ? &(*list)[index] : nullptr;
      }

      if (next == nullptr)
      {
         refuse_step(path, step);
      }

      node = next;
   }

   if (node == nullptr)
   {
      deny("no node at ", path.shown());
   }

   return *node;
}

json::Value& edit_node_at(json::Object& tree, const NodePath& path)
{
   node_at(tree, path);   // Refuses a path that leads nowhere before anything is changed.
   json::Value* node = nullptr;

   for (const PathStep& step : path.steps())
   {
      if (const std::string* key = std::get_if<std::string>(&step))
      {
         node = (node != nullptr ? node->edit_object() : &tree)->edit(*key);
      }
      else
      {
         json::Array* list = node->edit_array();
         node = &list->edit(index_in(*list, std::get<int>(step)));
      }
   }

   return *node;
}

int insert(json::Object& tree, const NodePath& block, std::optional<int> index, const json::Object& statement)
{
   json::Array& list = edit_block(tree, block);

   if (!statement.contains(effects::kStatement))
   {
      deny("a statement node has \"stmt\"");
   }

   int size = static_cast<int>(list.size());
   return insert_entry(list, statement, std::clamp(index.value_or(size), 0, size));
}

json::Value remove(json::Object& tree, const NodePath& path)
{
   size_t at = place_in_block(tree, path);
   json::Array& block = edit_block(tree, path.parent());
   json::Value taken = block[at];
   block.remove_at(at);
   return taken;
}

bool move(json::Object& tree, const NodePath& path, int by)
{
   size_t at = place_in_block(tree, path);
   return move_entry(edit_block(tree, path.parent()), static_cast<int>(at), by);
}

NodePath move_to(json::Object& tree, const NodePath& path, const NodePath& block, std::optional<int> index)
{
   if (block.is_in(path))
   {
      deny("a statement cannot go into its own blocks");
   }

   int from = static_cast<int>(place_in_block(tree, path));
   int size = static_cast<int>(edit_block(tree, block).size());
   int at = std::clamp(index.value_or(size), 0, size);

   if (path.parent() == block && from < at)
   {
      at--;
   }

   json::Value node = remove(tree, path);
   NodePath target = after_removal(block, path);
   insert_entry(edit_block(tree, target), std::move(node), at);
   return target.then(at);
}

void set_expression(json::Object& tree, const NodePath& path, const std::optional<std::string>& text)
{
   if (path.empty())
   {
      deny("an expression's path ends with its key");
   }

   NodePath parent = path.parent();
   json::Value* holder = parent.empty() ? nullptr : &edit_node_at(tree, parent);
   json::Value value = text ? logic_parts::expression(*text) : json::Value();
   json::Object* node = holder != nullptr ? holder->edit_object() : &tree;
   json::Array* list = holder != nullptr ? holder->edit_array() : nullptr;
   const std::string* key = std::get_if<std::string>(&path.last());

   if (node != nullptr && key != nullptr)
   {
      if (text)
      {
         node->set(*key, std::move(value));
      }
      else
      {
         node->remove(*key);
      }
   }
   else if (list == nullptr)
   {
      deny("no node at ", parent.shown());
   }
   else if (!text)
   {
      deny("only an optional key can be removed");
   }
   else if (const int* at = path.place(); at != nullptr && *at >= 0 && static_cast<size_t>(*at) < list->size())
   {
      list->edit(static_cast<size_t>(*at)) = std::move(value);
   }
   else
   {
      deny("no element ", shown_step(path.last()), " at ", parent.shown());
   }
}

} // namespace jasper::battle_edits::logic_tree
