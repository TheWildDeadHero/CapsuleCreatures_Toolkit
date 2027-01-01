/// The checksum of the engine's save files and shapes: FNV-1a with 32 bits.
struct SaveChecksum
{
   private static let BASIS: UInt32 = 0x811C9DC5
   private static let PRIME: UInt32 = 0x01000193

   private(set) var value = BASIS

   init(_ parts: any Sequence<UInt8>...)
   {
      parts.forEach { add($0) }
   }

   mutating func add(_ bytes: some Sequence<UInt8>)
   {
      for byte in bytes
      {
         value = (value ^ UInt32(byte)) &* SaveChecksum.PRIME
      }
   }
}
