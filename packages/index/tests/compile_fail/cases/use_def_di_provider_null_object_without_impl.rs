use portaldi::*;

pub trait Hoge: DITarget {}

def_di_provider!(dyn Hoge by null_object);

fn main() {}
