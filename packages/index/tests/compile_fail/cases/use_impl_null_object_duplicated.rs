use portaldi::*;

#[impl_null_object]
pub trait Hoge: DITarget {
    #[when_null_object(None)]
    #[when_null_object(Some(1))]
    fn find(&self) -> Option<u32>;
}

fn main() {}
