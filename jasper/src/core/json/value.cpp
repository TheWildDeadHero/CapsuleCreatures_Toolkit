/// @file
/// See value.h.
#include "json/value.h"

#include <algorithm>
#include <cmath>

namespace jasper::json
{

namespace
{

/// What a missing key reads as.
const Value kNull;

/// The container for changing it: a copy of its own when others still share it.
template <typename Container>
Container* own(std::shared_ptr<Container>& shared)
{
   if (shared.use_count() > 1)
   {
      shared = std::make_shared<Container>(*shared);
   }

   return shared.get();
}

} // namespace

// -- Value ------------------------------------------------------------------------------------------------------------

Value::Value(std::nullptr_t)
{
}

Value::Value(bool flag) : held_(flag)
{
}

Value::Value(int number) : held_(static_cast<int64_t>(number))
{
}

Value::Value(int64_t number) : held_(number)
{
}

Value::Value(double number) : held_(number)
{
}

Value::Value(BigNumber number) : held_(std::move(number))
{
}

Value::Value(const char* text) : held_(std::string(text))
{
}

Value::Value(std::string_view text) : held_(std::string(text))
{
}

Value::Value(std::string text) : held_(std::move(text))
{
}

Value::Value(Array array) : held_(std::make_shared<Array>(std::move(array)))
{
}

Value::Value(Object object) : held_(std::make_shared<Object>(std::move(object)))
{
}

bool Value::is_null() const
{
   return std::holds_alternative<std::nullptr_t>(held_);
}

const bool* Value::flag() const
{
   return std::get_if<bool>(&held_);
}

const int64_t* Value::integer() const
{
   return std::get_if<int64_t>(&held_);
}

const double* Value::decimal() const
{
   return std::get_if<double>(&held_);
}

const BigNumber* Value::big() const
{
   return std::get_if<BigNumber>(&held_);
}

const std::string* Value::text() const
{
   return std::get_if<std::string>(&held_);
}

const Array* Value::array() const
{
   const ArrayPointer* shared = std::get_if<ArrayPointer>(&held_);
   return shared != nullptr ? shared->get() : nullptr;
}

const Object* Value::object() const
{
   const ObjectPointer* shared = std::get_if<ObjectPointer>(&held_);
   return shared != nullptr ? shared->get() : nullptr;
}

std::optional<int64_t> Value::whole() const
{
   // Below this, every whole number of a double fits 64 bits.
   constexpr double kLimit = 9.2e18;

   if (const double* number = decimal())
   {
      bool is_whole = std::abs(*number) < kLimit && *number == std::trunc(*number);
      return is_whole ? std::optional(static_cast<int64_t>(*number)) : std::nullopt;
   }

   return integer() != nullptr ? std::optional(*integer()) : std::nullopt;
}

bool Value::is_truthy() const
{
   if (const bool* on = flag())
   {
      return *on;
   }

   if (std::optional<int64_t> number = whole())
   {
      return *number != 0;
   }

   if (text() != nullptr)
   {
      return !text()->empty();
   }

   if (array() != nullptr)
   {
      return !array()->empty();
   }

   return object() != nullptr ? !object()->empty() : !is_null();
}

bool Value::is(std::string_view wanted) const
{
   const std::string* found = text();
   return found != nullptr && *found == wanted;
}

Array* Value::edit_array()
{
   ArrayPointer* shared = std::get_if<ArrayPointer>(&held_);
   return shared != nullptr ? own(*shared) : nullptr;
}

Object* Value::edit_object()
{
   ObjectPointer* shared = std::get_if<ObjectPointer>(&held_);
   return shared != nullptr ? own(*shared) : nullptr;
}

bool Value::operator==(const Value& other) const
{
   // Containers still shared by both are the same without a look inside.
   if (const Array* list = array())
   {
      const Array* second = other.array();
      return second != nullptr && (list == second || *list == *second);
   }

   if (const Object* entries = object())
   {
      const Object* second = other.object();
      return second != nullptr && (entries == second || *entries == *second);
   }

   return held_ == other.held_;
}

// -- Array ------------------------------------------------------------------------------------------------------------

Array::Array(std::initializer_list<Value> values) : values_(values)
{
}

Array::Array(std::vector<Value> values) : values_(std::move(values))
{
}

Array Array::of(const std::vector<std::string>& texts)
{
   return Array(std::vector<Value>(texts.begin(), texts.end()));
}

Array Array::repeat(const Value& value, size_t count)
{
   return Array(std::vector<Value>(count, value));
}

size_t Array::size() const
{
   return values_.size();
}

bool Array::empty() const
{
   return values_.empty();
}

const Value& Array::operator[](size_t index) const
{
   return values_[index];
}

std::vector<Value>::const_iterator Array::begin() const
{
   return values_.begin();
}

std::vector<Value>::const_iterator Array::end() const
{
   return values_.end();
}

Value& Array::edit(size_t index)
{
   return values_[index];
}

std::vector<Value>& Array::edit_all()
{
   return values_;
}

void Array::add(Value value)
{
   values_.push_back(std::move(value));
}

void Array::remove_at(size_t index)
{
   values_.erase(values_.begin() + static_cast<std::ptrdiff_t>(index));
}

int Array::index_of(std::string_view text) const
{
   auto found = std::find_if(values_.begin(), values_.end(), [&](const Value& value) { return value.is(text); });
   return found != values_.end() ? static_cast<int>(found - values_.begin()) : -1;
}

bool Array::contains(std::string_view text) const
{
   return index_of(text) >= 0;
}

std::vector<std::string> Array::texts() const
{
   std::vector<std::string> found;

   for (const Value& value : values_)
   {
      if (const std::string* text = value.text())
      {
         found.push_back(*text);
      }
   }

   return found;
}

std::vector<const Object*> Array::objects() const
{
   std::vector<const Object*> found;

   for (const Value& value : values_)
   {
      if (const Object* object = value.object())
      {
         found.push_back(object);
      }
   }

   return found;
}

bool Array::operator==(const Array& other) const
{
   return values_ == other.values_;
}

// -- Object -----------------------------------------------------------------------------------------------------------

Object::Object(std::initializer_list<Entry> entries) : entries_(entries)
{
}

size_t Object::size() const
{
   return entries_.size();
}

bool Object::empty() const
{
   return entries_.empty();
}

std::vector<Object::Entry>::const_iterator Object::begin() const
{
   return entries_.begin();
}

std::vector<Object::Entry>::const_iterator Object::end() const
{
   return entries_.end();
}

bool Object::contains(std::string_view key) const
{
   return find(key) != nullptr;
}

const Value* Object::find(std::string_view key) const
{
   auto found = std::find_if(entries_.begin(), entries_.end(), [&](const Entry& entry) { return entry.first == key; });
   return found != entries_.end() ? &found->second : nullptr;
}

const Value& Object::get(std::string_view key) const
{
   const Value* found = find(key);
   return found != nullptr ? *found : kNull;
}

Value Object::get(std::string_view key, const Value& missing) const
{
   const Value* found = find(key);
   return found != nullptr ? *found : missing;
}

const Array* Object::array(std::string_view key) const
{
   return get(key).array();
}

const Object* Object::child(std::string_view key) const
{
   return get(key).object();
}

const std::string* Object::text(std::string_view key) const
{
   return get(key).text();
}

std::vector<const Object*> Object::objects(std::string_view key) const
{
   const Array* listed = array(key);
   return listed != nullptr ? listed->objects() : std::vector<const Object*>();
}

std::vector<std::string> Object::texts(std::string_view key) const
{
   const Array* listed = array(key);
   return listed != nullptr ? listed->texts() : std::vector<std::string>();
}

int64_t Object::integer(std::string_view key, int64_t missing) const
{
   const int64_t* found = get(key).integer();
   return found != nullptr ? *found : missing;
}

std::string Object::text_or(std::string_view key, std::string_view missing) const
{
   const std::string* found = text(key);
   return found != nullptr ? *found : std::string(missing);
}

std::vector<std::string> Object::keys() const
{
   std::vector<std::string> names;
   names.reserve(entries_.size());

   for (const Entry& entry : entries_)
   {
      names.push_back(entry.first);
   }

   return names;
}

void Object::set(std::string_view key, Value value)
{
   if (Value* found = edit(key))
   {
      *found = std::move(value);
   }
   else
   {
      entries_.emplace_back(std::string(key), std::move(value));
   }
}

bool Object::remove(std::string_view key)
{
   return std::erase_if(entries_, [&](const Entry& entry) { return entry.first == key; }) > 0;
}

void Object::rename(std::string_view key, std::string_view name)
{
   auto found = std::ranges::find(entries_, key, &Entry::first);

   if (found != entries_.end())
   {
      found->first = name;
   }
}

Value* Object::edit(std::string_view key)
{
   return const_cast<Value*>(find(key));
}

Array* Object::edit_array(std::string_view key)
{
   Value* found = edit(key);
   return found != nullptr ? found->edit_array() : nullptr;
}

Object* Object::edit_child(std::string_view key)
{
   Value* found = edit(key);
   return found != nullptr ? found->edit_object() : nullptr;
}

Array& Object::array_or_new(std::string_view key)
{
   if (array(key) == nullptr)
   {
      set(key, Array());
   }

   return *edit_array(key);
}

Object& Object::child_or_new(std::string_view key)
{
   if (child(key) == nullptr)
   {
      set(key, Object());
   }

   return *edit_child(key);
}

bool Object::operator==(const Object& other) const
{
   return size() == other.size() && std::all_of(entries_.begin(), entries_.end(), [&](const Entry& entry)
   {
      const Value* second = other.find(entry.first);
      return second != nullptr && entry.second == *second;
   });
}

} // namespace jasper::json
