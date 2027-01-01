namespace Jade.Core.Compilers.Battles;

/// <summary>Writes the layout of a record as C++.</summary>
internal static class LayoutWriter
{
   /// <summary>The layout's tables.</summary>
   public static List<string> write(RecordLayout layout)
   {
      List<CustomRole> custom = layout.every_custom.ToList();
      return
      [
         "namespace capsule::monster {", "", "namespace {",
         .. table("uint16_t", "kOffsets", layout.offsets.Select(offset => $"0x{offset:X4}")),
         .. table("uint8_t", "kWidths", layout.widths.Select(width => $"{width}")),
         .. table("uint8_t", "kCounts", layout.counts.Select(count => $"{count}")), .. custom_rows(custom),
         $"static_assert({layout.bytes} <= kMaxRecordBytes, \"a larger record than this platform's engine holds\");",
         $"static_assert({layout.party_size} <= kMaxPartySize, \"a larger party than this platform's engine holds\");",
         $"static_assert({layout.move_slots} <= kMaxMoveSlots);", "} // namespace", "",
         $"const Layout kLayout = {{kOffsets, kWidths, kCounts, {(custom.Count > 0 ? "kCustom" : "nullptr")}, " +
         $"0x{layout.hash:X8}u, {layout.bytes}, {layout.box_bytes}, {layout.stat_count}, {layout.move_slots}, " +
         $"{layout.party_size}, {layout.custom.Count}, {layout.unstored.Count}, {{0}}, 0x{layout.record_hash:X8}u}};",
         "", "} // namespace capsule::monster",
      ];
   }

   private static string[] table(string type, string name, IEnumerable<string> values)
   {
      return
      [
         $"const {type} {name}[] = {{{string.Join(", ", values)}}};",
         $"static_assert(sizeof({name}) / sizeof({name}[0]) == static_cast<int>(Role::NUM_ROLES));",
      ];
   }

   private static List<string> custom_rows(List<CustomRole> roles)
   {
      return roles.Count == 0
         ? []
         :
         [
            "const RoleSlot kCustom[] = {",
            .. roles.Select(role => $"    {{0x{role.name_hash:X8}u, {role.default_value}u, " +
                               $"{role.offset?.ToString() ?? "0xFFFF"}, {role.width}, {role.count}}},   " +
                               $"// {role.name} (role 0x{role.id:X2}{(role.offset is null ? ", unstored" : "")})"),
            "};", "static_assert(sizeof(kCustom) / sizeof(kCustom[0]) <= kMaxCustomRoles);",
         ];
   }
}
