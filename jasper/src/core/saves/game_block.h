/// @file
/// The game's own block of bytes in a test save.
#pragma once

#include <filesystem>
#include <optional>
#include <span>
#include <string>
#include <vector>

#include "bytes.h"
#include "documents/document.h"

namespace jasper::game_block
{

inline constexpr int64_t kMaxVersion = UINT16_MAX;

/// What a save says about the block, or null.
const json::Object* settings(const Document& save);

/// The block's bytes at their full size, or nothing without one; throws DocumentError.
std::optional<Bytes> bytes(const Document& save);

/// Reads hex digits, two per byte; throws DocumentError.
Bytes parse(const std::string& text);

/// @name Changes; they throw DocumentError
///@{
/// @param size  the block's bytes; those after the given ones are zeros
void set(Document& save, int64_t version, int64_t size, std::span<const uint8_t> data);

/// Writes some bytes into the block there is.
void set_bytes(Document& save, size_t offset, std::span<const uint8_t> data);

void clear(Document& save);

/// Takes the block of a save file a game wrote.
void take(Document& save, const std::filesystem::path& path);
///@}

/// What is wrong with the block.
std::vector<std::string> check(const Document& save);

/// An image with the block in it; throws DocumentError.
Bytes with_block(const Bytes& image, const Document& save);

/// The bytes as lines of hex digits, a large block's without the zeros at its end.
std::vector<std::string> hex_rows(const Document& save);

/// The block in words, or nothing without one.
std::optional<std::string> describe(const Document& save);

} // namespace jasper::game_block
