/// @file
/// Runs lists of edits on a file, so a comparison sees what each step gives (tests/parity/edit_run.py).
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/images.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::probe
{

/// The arguments of a step.
class Arguments
{
public:
   /// @param step    the operation's name, then its arguments
   /// @param engine  the engine's folder
   Arguments(const json::Array& step, std::filesystem::path engine);

   const json::Value& operator[](size_t index) const;
   std::string text(size_t index) const;
   int number(size_t index) const;
   bool flag(size_t index) const;

   /// @name Nothing when the argument is null
   ///@{
   std::optional<std::string> name(size_t index) const;
   std::optional<int64_t> amount(size_t index) const;
   std::optional<size_t> place(size_t index) const;
   ///@}

   /// The numbers or texts of a list.
   std::vector<size_t> places(size_t index) const;
   std::vector<int> numbers(size_t index) const;
   std::vector<std::string> texts(size_t index) const;

   const std::filesystem::path& engine() const;

private:
   const json::Array& step_;
   std::filesystem::path engine_;
};

/// An operation of a document's edits.
using Operation = std::function<json::Value(Document& document, const Arguments& arguments)>;
using Operations = std::map<std::string, Operation>;

/// Runs a request's "steps" on its "path", a file of a "schema": each one's result and the data after it.
json::Value run_edits(const json::Object& request, const Operations& operations);

/// A picture as its size and a checksum of its pixels.
std::string digest(const PixelImage& image);

/// A list of whole numbers.
template <typename Numbers>
json::Array number_list(const Numbers& numbers)
{
   json::Array list;

   for (auto number : numbers)
   {
      list.add(static_cast<int64_t>(number));
   }

   return list;
}

/// A text, or null.
json::Value text_or_null(const std::optional<std::string>& text);

} // namespace jasper::probe
