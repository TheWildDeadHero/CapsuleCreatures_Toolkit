/// @file
/// JSON values that keep an object's keys in file order, so a saved manifest diffs cleanly.
///
/// Copying a value is cheap: containers are shared until one of the copies changes (copy on write). A document can
/// therefore keep hundreds of undo steps of a large map. The one rule this brings: a pointer or reference that a
/// function for changing (edit_...(), add(), set()) gave is only good until the value it came from is copied.
#pragma once

#include <cstddef>
#include <cstdint>
#include <initializer_list>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>

namespace jasper::json
{

class Array;
class Object;

/// A whole number too large for 64 bits, kept as its digits.
struct BigNumber
{
   std::string digits;   ///< The number as text: a sign if it is negative, and no leading zeros.

   bool operator==(const BigNumber&) const = default;
};

/// One JSON value: null, true or false, a whole number, a decimal, text, an array or an object.
class Value
{
public:
   /// Null.
   Value() = default;
   Value(std::nullptr_t);
   Value(bool flag);
   Value(int number);
   Value(int64_t number);
   Value(double number);
   Value(BigNumber number);
   Value(const char* text);
   Value(std::string_view text);
   Value(std::string text);
   Value(Array array);
   Value(Object object);

   bool is_null() const;

   /// @name What the value holds, or null when it holds something else
   ///@{
   const bool* flag() const;
   const int64_t* integer() const;
   const double* decimal() const;
   const BigNumber* big() const;
   const std::string* text() const;
   const Array* array() const;
   const Object* object() const;
   ///@}

   /// The whole number the value is, also when it is written as a decimal such as 2.0.
   std::optional<int64_t> whole() const;

   /// Whether the engine's tools, written in Python, take it as true: everything but null, false, 0 and what is empty.
   bool is_truthy() const;

   /// Whether the value is a certain text.
   bool is(std::string_view text) const;

   /// @name Containers, for changing them (null when the value holds something else)
   ///@{
   Array* edit_array();
   Object* edit_object();
   ///@}

   /// Whether two values are the same; the order of an object's keys does not count.
   bool operator==(const Value& other) const;

private:
   using ArrayPointer = std::shared_ptr<Array>;
   using ObjectPointer = std::shared_ptr<Object>;

   std::variant<std::nullptr_t, bool, int64_t, double, BigNumber, std::string, ArrayPointer, ObjectPointer> held_;
};

/// A JSON array.
class Array
{
public:
   Array() = default;
   Array(std::initializer_list<Value> values);
   explicit Array(std::vector<Value> values);

   /// An array of texts.
   static Array of(const std::vector<std::string>& texts);

   /// An array holding one value a number of times.
   static Array repeat(const Value& value, size_t count);

   size_t size() const;
   bool empty() const;
   const Value& operator[](size_t index) const;
   std::vector<Value>::const_iterator begin() const;
   std::vector<Value>::const_iterator end() const;

   /// An entry, for changing it.
   Value& edit(size_t index);

   /// Every entry, for adding, removing and sorting.
   std::vector<Value>& edit_all();

   void add(Value value);
   void remove_at(size_t index);

   /// Where a text is, or -1.
   int index_of(std::string_view text) const;
   bool contains(std::string_view text) const;

   /// The texts among the entries.
   std::vector<std::string> texts() const;

   /// The objects among the entries.
   std::vector<const Object*> objects() const;

   bool operator==(const Array& other) const;

private:
   std::vector<Value> values_;
};

/// A JSON object. Looking a key up walks the entries: manifests' objects are small, and their order counts.
class Object
{
public:
   using Entry = std::pair<std::string, Value>;

   Object() = default;
   Object(std::initializer_list<Entry> entries);

   size_t size() const;
   bool empty() const;
   std::vector<Entry>::const_iterator begin() const;
   std::vector<Entry>::const_iterator end() const;

   bool contains(std::string_view key) const;

   /// The value of a key, or null (the pointer) when the key is missing.
   const Value* find(std::string_view key) const;

   /// The value of a key, or a null value when it is missing.
   const Value& get(std::string_view key) const;

   /// The value of a key, or another one when the key is missing.
   Value get(std::string_view key, const Value& missing) const;

   /// @name What a key holds, or null when it is missing or holds something else
   ///@{
   const Array* array(std::string_view key) const;
   const Object* child(std::string_view key) const;
   const std::string* text(std::string_view key) const;
   ///@}

   /// @name The objects or texts in the list a key holds; none when it is missing or holds something else
   ///@{
   std::vector<const Object*> objects(std::string_view key) const;
   std::vector<std::string> texts(std::string_view key) const;
   ///@}

   /// The whole number a key holds, or a default when it holds something else.
   int64_t integer(std::string_view key, int64_t missing) const;

   /// The text a key holds, or a default when it holds something else.
   std::string text_or(std::string_view key, std::string_view missing) const;

   /// The keys, in order.
   std::vector<std::string> keys() const;

   /// Sets a key; a new one goes last.
   void set(std::string_view key, Value value);

   /// Removes a key.
   /// @return whether it was there
   bool remove(std::string_view key);

   /// Gives a key another name at its place in the order.
   void rename(std::string_view key, std::string_view name);

   /// @name What a key holds, for changing it (null when it is missing or holds something else)
   ///@{
   Value* edit(std::string_view key);
   Array* edit_array(std::string_view key);
   Object* edit_child(std::string_view key);
   ///@}

   /// @name What a key holds, for changing it; anything else there is replaced by an empty one
   ///@{
   Array& array_or_new(std::string_view key);
   Object& child_or_new(std::string_view key);
   ///@}

   bool operator==(const Object& other) const;

private:
   std::vector<Entry> entries_;
};

} // namespace jasper::json
