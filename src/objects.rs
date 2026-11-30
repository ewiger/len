//! Configuration objects share the `decl` parser and checker with inline
//! objects. Construction performs no I/O, inference, or adapter execution.
//!
//! `.len/config.toml` uses `[objects."module.Name"]`, with a `type` and
//! a `value` table. References use `{ "$ref" = "Name" }`; strings are literals.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Configuration {
    objects: BTreeMap<String, Object>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Object {
    #[serde(rename = "type")]
    ty: String,
    value: BTreeMap<String, toml::Value>,
}

impl Configuration {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Document {
            #[serde(default)]
            objects: BTreeMap<String, Object>,
        }
        let document: Document = toml::from_str(text).map_err(|error| error.to_string())?;
        let configuration = Self {
            objects: document.objects,
        };
        // Validate all entries, even ones for modules not loaded in this run.
        for (id, object) in &configuration.objects {
            identifier(id, true)?;
            if id.starts_with("std.") {
                return Err("configuration cannot add objects to the standard library".into());
            }
            if !id.contains('.') {
                return Err(format!("object `{id}` needs a module-qualified identity"));
            }
            identifier(&object.ty, true)?;
            record(&object.value)?;
        }
        Ok(configuration)
    }

    pub fn source(&self, module: &str) -> String {
        let mut source = String::new();
        for (id, object) in &self.objects {
            let Some((owner, name)) = id.rsplit_once('.') else {
                continue;
            };
            if owner != module {
                continue;
            }
            let value = record(&object.value).expect("configuration validated on construction");
            source.push_str(&format!("decl {name}: {} {value}\n", object.ty));
        }
        source
    }
}

fn record(fields: &BTreeMap<String, toml::Value>) -> Result<String, String> {
    let mut source = String::from("{\n");
    for (field, value) in fields {
        field_identifier(field)?;
        source.push_str(&format!("{field}: {}\n", contents(value)?));
    }
    source.push('}');
    Ok(source)
}

fn contents(value: &toml::Value) -> Result<String, String> {
    match value {
        toml::Value::String(text) => serde_json::to_string(text).map_err(|e| e.to_string()),
        toml::Value::Integer(number) => Ok(number.to_string()),
        toml::Value::Boolean(boolean) => Ok(boolean.to_string()),
        toml::Value::Table(fields) => {
            if fields.len() == 1 && fields.contains_key("$ref") {
                let reference = fields["$ref"].as_str().ok_or("a reference is a name string")?;
                identifier(reference, true)?;
                Ok(reference.to_string())
            } else {
                record(&fields.iter().map(|(k,v)| (k.clone(),v.clone())).collect())
            }
        }
        _ => Err("object values currently support strings, integers, booleans, references and nested records".into()),
    }
}

fn identifier(text: &str, qualified: bool) -> Result<(), String> {
    let valid = !text.is_empty()
        && (qualified || !text.contains('.'))
        && text.split('.').all(|part| {
            let mut chars = part.chars();
            chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
                && chars.all(|c| c.is_alphanumeric() || c == '_')
                && !crate::syntax::is_reserved(part)
        });
    if valid {
        Ok(())
    } else {
        Err(format!("`{text}` is not a declaration name"))
    }
}

fn field_identifier(text: &str) -> Result<(), String> {
    let mut chars = text.chars();
    if chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
    {
        Ok(())
    } else {
        Err(format!("`{text}` is not a field name"))
    }
}
