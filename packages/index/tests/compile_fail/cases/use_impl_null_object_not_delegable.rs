use portaldi::*;

#[impl_null_object]
pub trait Hoge: DITarget {
    fn reset(&mut self);
}

#[impl_null_object]
pub trait Fuga: DITarget {
    #[when_null_object("fuga")]
    fn kind() -> &'static str
    where
        Self: Sized,
    {
        "kind"
    }
}

fn main() {}
