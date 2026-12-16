use syn::Attribute;

pub fn attr_of<'a>(attrs: &'a [Attribute], name: &str) -> Option<&'a Attribute> {
    attrs
        .iter()
        .find(|&a| a.path().get_ident().filter(|i| *i == name).is_some())
}

/// Splits `attrs` into the attributes named `name` and the others.
pub fn partition_attrs(attrs: &[Attribute], name: &str) -> (Vec<Attribute>, Vec<Attribute>) {
    attrs
        .iter()
        .cloned()
        .partition(|a| a.path().get_ident().is_some_and(|i| i == name))
}
