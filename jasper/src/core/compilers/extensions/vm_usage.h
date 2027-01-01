/// @file
/// What else is known about commands of virtual machines: how often the banks use them, and what they take on the
/// device.
#pragma once

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/extensions/vm_manifest.h"
#include "ordered_map.h"

namespace jasper::vm_usage
{

/// Uses by the name of a command, by table. What a file counts is added to what the ones before it did.
using Uses = OrderedMap<std::map<std::string, int64_t>>;

/// Reads records of uses; throws ManifestError when a file is none.
Uses read(const std::vector<std::string>& paths);

/// A function of a build.
struct Function
{
   std::string name;   ///< With its namespaces and parameters.
   int64_t bytes;
};

/// Bytes by name.
using Sizes = std::map<std::string, int64_t>;

/// The functions a listing of a build names (nm -S -C).
std::vector<Function> functions(const std::string& listing);

/// The bytes by the functions' own names.
Sizes by_name(const std::vector<Function>& functions);

/// The bytes by the namespaces the functions are in.
Sizes by_namespace(const std::vector<Function>& functions);

/// The bytes of an owner's namespaces, or nothing when the manifest names none.
std::optional<int64_t> of_owner(const VmManifest& manifest, const std::string& owner, const Sizes& namespaces);

} // namespace jasper::vm_usage
