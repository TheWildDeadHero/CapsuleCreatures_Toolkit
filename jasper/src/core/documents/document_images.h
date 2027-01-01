/// @file
/// The image files a manifest names: an asset manifest's frames, grids and doors, a tileset's sheets.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/images.h"
#include "documents/document.h"

namespace jasper::document_images
{

/// The image paths the manifest names, each once, in order.
std::vector<std::string> paths(const Document& document);

/// An image the manifest names: the unsaved import, or the file. Nothing when it cannot be read.
std::optional<PixelImage> read(const Document& document, const std::string& relative);

/// A path for a new image that nothing uses yet: "folder/stem.png", numbered when needed.
std::string unique_path(const Document& document, const std::string& folder, const std::string& stem);

} // namespace jasper::document_images
