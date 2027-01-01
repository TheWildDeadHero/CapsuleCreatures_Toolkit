/// @file
/// See edit_run.h.
#include "edit_run.h"

#include <zlib.h>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::probe
{

Arguments::Arguments(const json::Array& step, std::filesystem::path engine) :
   step_(step), engine_(std::move(engine))
{
}

const json::Value& Arguments::operator[](size_t index) const
{
   static const json::Value kNull;
   return index + 1 < step_.size() ? step_[index + 1] : kNull;
}

std::string Arguments::text(size_t index) const
{
   return *(*this)[index].text();
}

int Arguments::number(size_t index) const
{
   return static_cast<int>(*(*this)[index].integer());
}

bool Arguments::flag(size_t index) const
{
   return (*this)[index].is_truthy();
}

std::optional<std::string> Arguments::name(size_t index) const
{
   const std::string* text = (*this)[index].text();
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

std::optional<int64_t> Arguments::amount(size_t index) const
{
   const int64_t* number = (*this)[index].integer();
   return number != nullptr ? std::optional(*number) : std::nullopt;
}

std::optional<size_t> Arguments::place(size_t index) const
{
   std::optional<int64_t> number = amount(index);
   return number ? std::optional(static_cast<size_t>(*number)) : std::nullopt;
}

std::vector<size_t> Arguments::places(size_t index) const
{
   std::vector<int> found = numbers(index);
   return {found.begin(), found.end()};
}

std::vector<int> Arguments::numbers(size_t index) const
{
   std::vector<int> found;

   if (const json::Array* list = (*this)[index].array())
   {
      for (const json::Value& value : *list)
      {
         found.push_back(static_cast<int>(*value.integer()));
      }
   }

   return found;
}

std::vector<std::string> Arguments::texts(size_t index) const
{
   const json::Array* list = (*this)[index].array();
   return list != nullptr ? list->texts() : std::vector<std::string>();
}

const std::filesystem::path& Arguments::engine() const
{
   return engine_;
}

json::Value run_edits(const json::Object& request, const Operations& operations)
{
   std::unique_ptr<Document> document = Document::open_keeping_layout(*request.text("path"), *request.text("schema"));
   json::Array outcomes;

   for (const json::Value& step : *request.array("steps"))
   {
      json::Object outcome;

      try
      {
         const Operation& operation = operations.at(*(*step.array())[0].text());
         document->edit("Edit", [&]
         {
            outcome.set("result", operation(*document, Arguments(*step.array(), request.text_or("engine", ""))));
         });
      }
      catch (const StudioError& e)
      {
         outcome = {{"error", e.what()}};
      }

      outcome.set("data", document->data());
      outcomes.add(outcome);
   }

   json::Object pending;

   for (const auto& [path, image] : document->pending_images())
   {
      pending.set(path, digest(image));
   }

   return json::Object{{"steps", outcomes}, {"pending", pending}, {"dirty", document->dirty()},
                       {"undo", text_or_null(document->undo_label())}};
}

std::string digest(const PixelImage& image)
{
   uLong sum = crc32(0, image.rgba.data(), static_cast<uInt>(image.rgba.size()));
   return message(image.w, "x", image.h, " ", static_cast<int64_t>(sum));
}

json::Value text_or_null(const std::optional<std::string>& text)
{
   return text ? json::Value(*text) : json::Value();
}

} // namespace jasper::probe
