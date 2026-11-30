//! 实际求值：替换变量，展开默认值、必填项和替换的写法。

use super::InterpolateError;
use super::expansion::{Expansion, expansion};
use super::vars::record;
use super::{UsedVars, Vars};

pub fn interpolate(
    input: &str,
    vars: &Vars,
    used: &mut UsedVars,
) -> Result<String, InterpolateError> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find('$') {
        let at = input.len() - rest.len() + pos;
        out.push_str(&rest[..pos]);
        let (token, tail) = expansion(input, at)?;
        match token {
            Expansion::Escaped => out.push('$'),
            Expansion::Plain(name) => {
                record(used, name);
                let value = vars.get(name).ok_or_else(|| InterpolateError::Missing {
                    name: name.to_owned(),
                    path: String::new(),
                })?;
                out.push_str(value);
            }
            Expansion::Braced { name, op } => {
                out.push_str(&expand_braced(name, op, vars, used)?);
            }
        }
        rest = tail;
    }
    out.push_str(rest);
    Ok(out)
}

fn expand_braced(
    name: &str,
    op: &str,
    vars: &Vars,
    used: &mut UsedVars,
) -> Result<String, InterpolateError> {
    record(used, name);
    let value = vars.get(name);
    let set_nonempty = value.is_some_and(|v| !v.is_empty());
    let mut resolve = |word: &str| interpolate(word, vars, used);
    let required = |message: &str| InterpolateError::Required {
        name: name.to_owned(),
        message: message.to_owned(),
        path: String::new(),
    };
    if op.is_empty() {
        return value.cloned().ok_or_else(|| InterpolateError::Missing {
            name: name.to_owned(),
            path: String::new(),
        });
    }
    let present = |cond: bool| value.filter(|_| cond).cloned();
    if let Some(word) = op.strip_prefix(":-") {
        present(set_nonempty).map_or_else(|| resolve(word), Ok)
    } else if let Some(word) = op.strip_prefix('-') {
        present(value.is_some()).map_or_else(|| resolve(word), Ok)
    } else if let Some(message) = op.strip_prefix(":?") {
        present(set_nonempty).ok_or_else(|| required(message))
    } else if let Some(message) = op.strip_prefix('?') {
        present(value.is_some()).ok_or_else(|| required(message))
    } else if let Some(word) = op.strip_prefix(":+") {
        if set_nonempty {
            resolve(word)
        } else {
            Ok(String::new())
        }
    } else if let Some(word) = op.strip_prefix('+') {
        if value.is_some() {
            resolve(word)
        } else {
            Ok(String::new())
        }
    } else {
        unreachable!("expansion validates the operator")
    }
}
