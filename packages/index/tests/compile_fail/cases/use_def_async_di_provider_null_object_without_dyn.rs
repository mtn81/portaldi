use portaldi::*;

pub trait Hoge: DITarget {}

def_async_di_provider!(Hoge by null_object);

fn main() {}
