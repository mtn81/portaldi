use portaldi::*;

#[impl_di_delegate]
pub trait Hoge: DITarget {
    #[when_null_object(None)]
    fn find(&self) -> Option<u32>;
}

fn main() {}
