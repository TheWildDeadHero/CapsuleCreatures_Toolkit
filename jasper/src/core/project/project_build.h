/// @file
/// The build settings in an open project manifest: what they are, and changes of them. Each change is one undo step.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "project/build_settings.h"

namespace jasper::project_build
{

/// A setting as a list shows it.
struct Row
{
   const BuildSetting* setting;
   int64_t value;                      ///< The one in use: the engine's own where the manifest's is wrong.
   bool is_given;                      ///< Whether the manifest sets it.
   std::optional<std::string> error;   ///< Why the manifest's value is wrong.
};

/// Something to know about the settings.
struct Problem
{
   bool is_error;   ///< Whether the build refuses it.
   std::string text;
};

/// Every setting. Throws DocumentError when "build" is no object.
std::vector<Row> rows(const Document& project);

/// A setting's row.
Row row(const Document& project, const std::string& key);

/// What the build would refuse, and what to be careful with.
std::vector<Problem> problems(const Document& project);

/// Sets a setting from a number or a text with one; throws a StudioError when it is wrong.
void set(Document& project, const std::string& key, const json::Value& raw);

/// Goes back to the engine's own value.
void clear(Document& project, const std::string& key);

} // namespace jasper::project_build
