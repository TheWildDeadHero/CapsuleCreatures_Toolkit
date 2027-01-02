/// What the compiler says of one asset.
struct AssetReport
{
   let key: Json

   /// Why it doesn't compile, or nil.
   var error: String?

   /// What it became; also when it is refused only afterwards, such as a sprite of too many tiles.
   var compiled: CompiledAsset?

   /// The compiled sprite, or nil.
   var sprite: CompiledSprite?
   {
      guard case .sprite(let sprite) = compiled else
      {
         return nil
      }

      return sprite
   }

   /// The compiled door, or nil.
   var door: CompiledDoor?
   {
      guard case .door(let door) = compiled else
      {
         return nil
      }

      return door
   }

   /// The compiled text box style, or nil.
   var text_box: CompiledTextBox?
   {
      guard case .text_box(let box) = compiled else
      {
         return nil
      }

      return box
   }
}
