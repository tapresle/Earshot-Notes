use super::*;
use std::any::type_name;
use std::collections::BTreeMap;

fn rust_type(c_type: &str) -> &'static str {
    match c_type {
        "void" => "()",
        "int" => "i32",
        "char *" => "*mut i8",
        "const char *" => "*const i8",
        "const float *" => "*const f32",
        "earshot_whisper *" => "*mut whisper_sys::EarshotWhisper",
        other => panic!("no Rust type for the C type {other:?}"),
    }
}

fn split_type_and_name(declaration: &str) -> (String, String) {
    let spaced = declaration.replace('*', " * ");
    let mut tokens: Vec<&str> = spaced.split_whitespace().collect();
    let name = tokens.pop().unwrap_or_default().to_owned();
    (tokens.join(" "), name)
}

fn header_functions() -> BTreeMap<String, String> {
    let code: String = include_str!("../native/earshot_whisper.h")
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//") && !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ");
    code.split(';')
        .filter_map(|statement| {
            let statement = statement.rsplit(['{', '}']).next().unwrap_or_default();
            let (head, params) = statement.split_once('(')?;
            let params = params.trim().strip_suffix(')')?;
            let (returns, name) = split_type_and_name(head);
            let params: Vec<&str> = if params.trim() == "void" {
                Vec::new()
            } else {
                params
                    .split(',')
                    .map(|param| rust_type(&split_type_and_name(param).0))
                    .collect()
            };
            let returns = match rust_type(&returns) {
                "()" => String::new(),
                rust => format!(" -> {rust}"),
            };
            let signature = format!("unsafe extern \"C\" fn({}){returns}", params.join(", "));
            Some((name, signature))
        })
        .collect()
}

#[test]
fn loads_every_function_the_header_declares_with_its_signature() {
    let rust: BTreeMap<String, String> = [
        (LOAD, type_name::<LoadFn>()),
        (TRANSCRIBE, type_name::<TranscribeFn>()),
        (FREE, type_name::<FreeFn>()),
        (LAST_ERROR, type_name::<LastErrorFn>()),
    ]
    .into_iter()
    .map(|(name, signature)| (name.to_str().unwrap().to_owned(), signature.to_owned()))
    .collect();

    assert_eq!(rust, header_functions());
}
