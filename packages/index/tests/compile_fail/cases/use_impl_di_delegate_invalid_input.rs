use portaldi::*;

#[impl_di_delegate(Hoge)]
pub trait Hoge: DITarget {}

#[impl_di_delegate]
pub struct Fuga;

#[impl_di_delegate]
pub trait Piyo: DITarget {
    fn reset(&mut self);
}

#[impl_di_delegate]
pub trait Foo: DITarget {
    type Iter<'a>: Iterator<Item = &'a str>
    where
        Self: 'a;
}

fn main() {}
