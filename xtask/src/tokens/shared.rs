//! Values written once: each distinct literal becomes a private const.

use std::{collections::HashMap, fmt::Write as _};

use super::Result;

#[derive(Default)]
pub(super) struct Shared {
    /// Const names by type and literal.
    names: HashMap<(String, String), String>,
    /// Literals by const name, to catch two literals named alike.
    taken: HashMap<String, (String, String)>,
    /// How many numbered consts each prefix has.
    counts: HashMap<String, usize>,
    /// Consts not yet written out.
    consts: String,
}

impl Shared {
    /// The const holding `literal` of type `ty`, declared as `name` if it is
    /// new.
    pub(super) fn intern(&mut self, ty: &str, literal: &str, name: String) -> Result<String> {
        let key = (ty.to_owned(), literal.to_owned());
        if let Some(existing) = self.names.get(&key) {
            return Ok(existing.clone());
        }
        if self.taken.insert(name.clone(), key.clone()).is_some() {
            return Err(format!("two generated consts are named {name}"));
        }
        writeln!(self.consts, "const {name}: {ty} = {literal};").map_err(|e| e.to_string())?;
        self.names.insert(key, name.clone());
        Ok(name)
    }

    /// As [`intern`](Self::intern), named `PREFIX_<n>` with the next free `n`.
    pub(super) fn intern_numbered(
        &mut self,
        ty: &str,
        literal: &str,
        prefix: &str,
    ) -> Result<String> {
        if let Some(existing) = self.names.get(&(ty.to_owned(), literal.to_owned())) {
            return Ok(existing.clone());
        }
        let count = self.counts.entry(prefix.to_owned()).or_default();
        let name = format!("{prefix}_{count}");
        *count += 1;
        self.intern(ty, literal, name)
    }

    /// A theme's literals for one slot, by mode (light, dark, then content
    /// on a dark and on a light surface): `THEME_SLOT` when light and dark
    /// agree, otherwise `THEME_LIGHT_SLOT` and `THEME_DARK_SLOT`; a surface
    /// takes an existing const of the same literal, else `THEME_ON_DARK_SLOT`
    /// or `THEME_ON_LIGHT_SLOT`.
    pub(super) fn intern_modes(
        &mut self,
        ty: &str,
        literals: &[String],
        theme: &str,
        slot: &str,
    ) -> Result<Vec<String>> {
        let modes = ["LIGHT", "DARK", "ON_DARK", "ON_LIGHT"];
        if literals.len() > modes.len() {
            return Err(format!("{theme}_{slot}: more modes than names"));
        }
        let same = literals.len() >= 2 && literals[0] == literals[1];
        literals
            .iter()
            .zip(modes)
            .enumerate()
            .map(|(i, (literal, mode))| {
                let name = if same && i < 2 {
                    format!("{theme}_{slot}")
                } else {
                    format!("{theme}_{mode}_{slot}")
                };
                self.intern(ty, literal, name)
            })
            .collect()
    }

    /// The consts declared since the last call.
    pub(super) fn take_consts(&mut self) -> String {
        std::mem::take(&mut self.consts)
    }
}
