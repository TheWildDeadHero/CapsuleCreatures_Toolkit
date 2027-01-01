/// @file
/// What the core reports as exceptions. Every message is written for the person editing.
#pragma once

#include <stdexcept>
#include <string>

namespace jasper
{

/// The base of every problem the core reports: catching this one catches them all.
class StudioError : public std::runtime_error
{
public:
   using std::runtime_error::runtime_error;
};

/// Text that is not JSON, or not the kind of JSON a manifest holds.
class JsonError : public StudioError
{
public:
   using StudioError::StudioError;
};

/// An edit was refused (an unknown name, a file that exists already, ...).
class DocumentError : public StudioError
{
public:
   using StudioError::StudioError;
};

/// A manifest rule was broken; the message says where and how.
class ManifestError : public StudioError
{
public:
   using StudioError::StudioError;
};

/// A file could not be read or written.
class FileError : public StudioError
{
public:
   using StudioError::StudioError;
};

} // namespace jasper
