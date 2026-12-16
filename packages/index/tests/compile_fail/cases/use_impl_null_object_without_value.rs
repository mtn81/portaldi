use portaldi::*;

#[impl_null_object]
pub trait Hoge: DITarget {
    fn find(&self) -> Option<u32>;
}

fn main() {}
