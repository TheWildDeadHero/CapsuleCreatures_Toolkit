/// @file
/// Compiles background assets.
#pragma once

#include <string>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "compilers/manifests.h"
#include "json/value.h"

namespace jasper::backgrounds
{

/// The keys of a background.
extern const manifests::Keys kKeys;

/// Compiles a background into its one or two forms.
/// @param named  the manifest's palettes
std::vector<CompiledBackground> compile(const json::Object& asset, const json::Object& named, const std::string& where);

} // namespace jasper::backgrounds
