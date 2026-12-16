use portaldi::*;

#[impl_null_object]
pub trait Hoge: DITarget {
    fn name(&self) -> &'static str
    where
        Self: Sized,
    {
        "hoge"
    }
}

fn main() {}
