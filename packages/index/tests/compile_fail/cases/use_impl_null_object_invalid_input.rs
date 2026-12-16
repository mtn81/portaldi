use portaldi::*;

#[impl_null_object(Hoge)]
pub trait Hoge: DITarget {}

#[impl_null_object]
pub struct Fuga;

fn main() {}
