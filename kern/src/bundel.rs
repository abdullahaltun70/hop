//! Bundelformaat: een versleutelde stroom van bestanden. Van stroom K. Zie SPEC.md.

/// Map van een onderdeel in de bundel: "onderdelen/<veilige id>".
/// Vervangt elk teken buiten [A-Za-z0-9._-] door '_' (dus ':' wordt '_').
pub fn onderdeel_map(id: &str) -> String {
    let veilig: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    format!("onderdelen/{veilig}")
}
