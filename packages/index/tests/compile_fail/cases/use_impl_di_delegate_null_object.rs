use portaldi::*;

#[impl_di_delegate]
pub trait Hoge: DITarget {
    fn find(&self) -> Option<u32>;
}

def_di_provider!(dyn Hoge by null_object);

fn main() {}
