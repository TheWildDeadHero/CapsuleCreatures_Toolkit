/// @file
/// Reads the fields an object and its pages share. Each function throws ManifestError.
#pragma once

#include <cstdint>
#include <map>
#include <string>
#include <vector>

#include "compilers/object_compiler.h"

namespace jasper
{

class ObjectFields
{
public:
   using Routes = std::vector<std::vector<uint8_t>>;

   /// @param vehicles  the world's vehicle class names
   /// @param routes    the map's move routes; new ones are added
   ObjectFields(const WorldNames& names, const std::vector<std::string>& vehicles, Routes& routes);

   /// The movement of an object or page; what it leaves out comes from the base.
   ObjectMovement movement(const json::Object& fields, const std::string& where, const ObjectMovement& base);

   static uint32_t sprite(const json::Value& value, const std::string& where);
   static int facing(const json::Value& value, const std::string& where);
   static int trigger(const json::Value& value, const std::string& where);

   /// The bits of an object's options.
   static int options(const json::Value& value, const std::string& where);

   /// Its speed and frequency in one number.
   static int motion(const json::Object& fields, const std::string& where);

private:
   int add_route(const json::Value& value, const std::string& where);

   /// A movement's settings, as its argument and flags.
   void read_settings(const json::Value& value, const std::string& where, ObjectMovement& found) const;
   int mirror(const json::Object& given, const std::string& place) const;

   const WorldNames& names_;
   const std::vector<std::string>& vehicles_;
   Routes& routes_;

   /// The place of each route, by its bytes as a text, which compares faster than a vector.
   std::map<std::string, int> route_index_;
};

} // namespace jasper
