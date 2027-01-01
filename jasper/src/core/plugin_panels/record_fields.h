/// @file
/// The form of a plugin's block: a control for each field its connector declares.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "panels/node.h"
#include "plugins/connector_schema.h"

namespace jasper::record_fields
{

/// Gives the names of a kind of thing.
using Names = std::function<std::vector<std::string>(const std::string& kind)>;

/// Changes a field.
/// @param value  works the new value out; it throws DocumentError for a wrong text
using Setter = std::function<void(const std::string& key, std::function<json::Value()> value)>;

/// The form.
/// @param block     the block's values; a field that must be given may be missing
/// @param can_edit  whether the record has the block
Node view(const ConnectorField& schema, const json::Object& block, bool can_edit, const Names& names,
          const Setter& set);

} // namespace jasper::record_fields
