use portaldi::*;

#[impl_null_object]
pub trait Hoge: DITarget {
    const NAME: &'static str;
}

#[impl_null_object]
pub trait Fuga: DITarget {
    type Iter<'a>: Iterator<Item = &'a str>
    where
        Self: 'a;
}

fn main() {}
