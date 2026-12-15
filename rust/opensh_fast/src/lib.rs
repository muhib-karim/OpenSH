//! Native Rust accelerator for OpenSH.

pub mod context;
pub mod guard;
pub mod lexer;

#[cfg(feature = "extension-module")]
mod py_bindings {
    use crate::{context, guard};
    use pyo3::prelude::*;

    #[pyfunction]
    fn destructive_reason(cmd: &str) -> Option<&'static str> {
        guard::destructive_reason(cmd)
    }

    #[pyfunction]
    fn batch_destructive_reasons(cmds: Vec<String>) -> Vec<Option<&'static str>> {
        cmds.iter().map(|c| guard::destructive_reason(c)).collect()
    }

    #[pyfunction]
    fn redact_secrets(text: &str) -> String {
        context::redact_secrets(text)
    }

    #[pyfunction]
    fn score_context_items(query: &str, items: Vec<String>, top_k: usize) -> Vec<(usize, f64)> {
        context::score_context_items(query, &items, top_k)
    }

    #[pymodule]
    fn opensh_fast(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(destructive_reason, m)?)?;
        m.add_function(wrap_pyfunction!(batch_destructive_reasons, m)?)?;
        m.add_function(wrap_pyfunction!(redact_secrets, m)?)?;
        m.add_function(wrap_pyfunction!(score_context_items, m)?)?;
        Ok(())
    }
}
