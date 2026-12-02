use std::path::Path;

use oxc_allocator::Allocator;
use oxc_codegen::Codegen;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{JsxOptions, JsxRuntime, TransformOptions, Transformer};

use crate::RuntimeError;

/// Strips TypeScript types and lowers JSX into classic `__h` / `__Frag` calls via `oxc`.
pub fn transpile_tsx(source: &str, filename: &str) -> Result<String, RuntimeError> {
    let allocator = Allocator::default();
    let path = Path::new(filename);
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());

    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.diagnostics.is_empty() {
        return Err(RuntimeError::Transpile(format_diagnostics(
            &parsed.diagnostics,
            source,
        )));
    }

    let mut program = parsed.program;
    let sem = SemanticBuilder::new()
        .with_excess_capacity(2.0)
        .build(&program);
    if !sem.diagnostics.is_empty() {
        return Err(RuntimeError::Transpile(format_diagnostics(
            &sem.diagnostics,
            source,
        )));
    }

    let scoping = sem.semantic.into_scoping();
    let mut opts = TransformOptions::default();
    opts.jsx = JsxOptions {
        jsx_plugin: true,
        display_name_plugin: false,
        jsx_self_plugin: false,
        jsx_source_plugin: false,
        runtime: JsxRuntime::Classic,
        pragma: Some("__h".to_string()),
        pragma_frag: Some("__Frag".to_string()),
        ..JsxOptions::enable()
    };

    let ret = Transformer::new(&allocator, path, &opts).build_with_scoping(scoping, &mut program);
    if !ret.diagnostics.is_empty() {
        return Err(RuntimeError::Transpile(format_diagnostics(
            &ret.diagnostics,
            source,
        )));
    }

    let generated = Codegen::new().build(&program).code;
    Ok(rewrite_module_exports(&generated))
}

fn format_diagnostics(diags: &[oxc_diagnostics::OxcDiagnostic], source: &str) -> String {
    diags
        .iter()
        .cloned()
        .map(|d| d.render_with_source_code(source))
        .collect::<Vec<_>>()
        .join("\n")
}

fn rewrite_module_exports(code: &str) -> String {
    let mut out = String::with_capacity(code.len() + 64);
    for line in code.lines() {
        let indent_len = line.len() - line.trim_start().len();
        let (indent, trimmed) = line.split_at(indent_len);
        if let Some(rest) = trimmed.strip_prefix("export default") {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                out.push_str(indent);
                out.push_str("globalThis.__widget_default =");
                out.push_str(rest);
            } else {
                out.push_str(line);
            }
        } else if let Some(rest) = trimmed.strip_prefix("export ") {
            out.push_str(indent);
            out.push_str(rest);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transpiles_tsx_with_classic_jsx_pragma() {
        let src = r#"
export default function Demo(props: { title?: string }) {
  return <div className="flex"><span>{props?.title ?? "hi"}</span></div>;
}
"#;
        let js = transpile_tsx(src, "widget.tsx").expect("transpile should succeed");
        assert!(js.contains("__h("));
        assert!(js.contains("globalThis.__widget_default = function Demo"));
        assert!(!js.contains("props: {"));
    }
}
