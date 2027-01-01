/// @file
/// Asks a game's plugins. They are Python code, so a Python program runs for each request.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "json/value.h"
#include "plugins/python_editor.h"

namespace jasper
{

/// The program that answers, made from plugin_host.py when this program is built.
extern const char* const kPluginHostScript;

/// A question to the plugins' code.
struct PluginCall
{
   std::string name;                ///< What is asked; see plugin_host.py.
   json::Object arguments = {};
};

/// What the plugins' code answered: a result, or why there is none.
struct PluginAnswer
{
   json::Value result = {};
   std::optional<std::string> error = {};

   /// The result; throws DocumentError when there is none.
   const json::Value& required() const;
};

/// What a request needs to run.
struct PluginTools
{
   std::filesystem::path engine;
   PythonEditor editor;
};

/// A request holds copies of everything it needs, so run() can work beside the window.
class PluginRequest
{
public:
   /// @param project  the game's project manifest
   /// @param unsaved  the documents with unsaved changes
   PluginRequest(PluginTools tools, const std::filesystem::path& project,
                 const std::vector<std::shared_ptr<Document>>& unsaved, const std::vector<PluginCall>& calls);

   /// Asks. When Python itself fails, every answer says why.
   /// @return an answer for each call
   std::vector<PluginAnswer> run() const;

private:
   std::vector<PluginAnswer> ask() const;

   PluginTools tools_;
   std::string text_;
   size_t count_;
};

} // namespace jasper
