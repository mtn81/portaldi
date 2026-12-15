use portaldi::*;

pub trait Hoge: DITarget {}

def_async_di_provider_raw!(dyn Hoge by null_object);

fn main() {}
