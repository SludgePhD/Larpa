use crate::Context;

pub fn default_formatter(context: &Context) -> String {
    let desc = context.command_desc();
    let name = desc.canonical_name();
    let version = desc.version().unwrap_or("<no version>");

    [name, " ", version].concat()
}
