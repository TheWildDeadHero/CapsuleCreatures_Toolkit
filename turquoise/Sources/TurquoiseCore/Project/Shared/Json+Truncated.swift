extension Json
{
   /// A number without the part after its point, as Python's int() gives it, or nil.
   var truncated: Int?
   {
      if case .double(let value) = self { return Int(exactly: value.rounded(.towardZero)) }
      return integer
   }
}
