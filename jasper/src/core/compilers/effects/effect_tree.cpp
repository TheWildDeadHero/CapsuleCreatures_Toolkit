/// @file
/// See effect_tree.h.
#include "compilers/effects/effect_tree.h"

#include "collections.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

template <typename T>
const T& present(const T* found, std::string_view key)
{
   if (found == nullptr)
   {
      throw ManifestError(message("damaged data (", key, ")"));
   }

   return *found;
}

} // namespace

const std::string& text_of(const json::Object& node, std::string_view key)
{
   return present(node.text(key), key);
}

const json::Object& child_of(const json::Object& node, std::string_view key)
{
   return present(node.child(key), key);
}

const json::Array& list_of(const json::Object& node, std::string_view key)
{
   return present(node.array(key), key);
}

const json::Value& value_of(const json::Object& node, std::string_view key)
{
   return present(node.find(key), key);
}

const json::Value& operand_of(const json::Array& list, size_t index)
{
   return present(index < list.size() ? &list[index] : nullptr, "args");
}

bool is_set(const json::Object& node, std::string_view key)
{
   const json::Value* value = node.find(key);
   return value != nullptr && value->flag() != nullptr && *value->flag();
}

bool is_truthy(const json::Object& node, std::string_view key)
{
   const json::Value* value = node.find(key);
   return value != nullptr && value->is_truthy();
}

bool is_statement(const json::Object& node, std::string_view kind)
{
   const std::string* own = node.text(kStatement);
   return own != nullptr && *own == kind;
}

std::vector<const json::Object*> statements_in(const json::Array* body)
{
   return body != nullptr ? body->objects() : std::vector<const json::Object*>();
}

std::vector<const json::Object*> all_statements(const json::Array* body)
{
   std::vector<const json::Object*> found;

   for (const json::Object* one : statements_in(body))
   {
      found.push_back(one);

      for (const std::string& key : body_keys())
      {
         append(found, all_statements(one->array(key)));
      }
   }

   return found;
}

const std::vector<std::string>& body_keys()
{
   static const std::vector<std::string> keys = {"then", "else", "body"};
   return keys;
}

} // namespace jasper::effects
