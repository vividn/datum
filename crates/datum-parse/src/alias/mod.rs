//! Alias expansion (DB-backed + spec-driven).
//!
//! In R2 step 3/N the alias pre-pass currently living in
//! `datum-commands/src/args.rs` (`try_expand_alias`, `expand_argv`) moves
//! here so the bespoke parser can run it before producing a
//! `CommandIntent`. The lookup is polymorphic over the alias source so
//! the WASM build can plug a non-SQLite resolver (e.g. an in-memory map
//! populated by the web app).
//!
//! Note: spec-derived alias autogen lives on `FieldSpec::
//! regenerate_derived_aliases` in `datum-core::field_spec::spec`, not in
//! this module. The originally-planned `alias::autogen` placeholder was
//! removed once it became clear the canonical home was the spec itself.

mod array;
pub mod expand;
pub mod regions;
pub mod scope;

pub use expand::{
    expand_argv, expand_stacked_flags, maybe_collapse_switch_chain, sh_quote, shell_join,
    shell_split, spell_color, spelled_with_spec_keys, split_argv_at_commas, try_expand_alias,
    unescaped, AliasStep, MapResolver, NoResolver, ResolvedAlias, Resolver, KNOWN_SUBCOMMANDS,
    MAX_ALIAS_HOPS, MULTI_COMMA,
};
pub use scope::{
    expand_into_sides, expand_wrapped, verb_is_time_relevant, ExpandedSides, TimeFlags,
};

/// Whether `name` is a plain word, the only kind an alias may be named
/// (da-uqv4r): what a shell takes as a first word and runs by name, so
/// `alias list --names` offers every one. Letters, digits and `_-.+@:`, not
/// starting with `-`.
pub fn is_plain_alias_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_-.+@:".contains(c))
}

/// `Err` saying what an alias name may hold, unless it is a plain word.
pub fn check_alias_name(name: &str) -> Result<(), String> {
    match is_plain_alias_name(name) {
        true => Ok(()),
        false => Err(format!(
            "alias name '{name}' is not a plain word: use letters, digits and _ - . + @ :, \
             not starting with -"
        )),
    }
}
