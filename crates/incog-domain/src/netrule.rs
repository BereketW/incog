//! Host allow-lists for restricted networks (`[network] allow_domains`).
//!
//! A pattern is either a host name (`github.com`, matches only that name), a
//! wildcard (`*.github.com`, matches any name below it but not the name
//! itself), or an IP address literal (`10.0.0.5`, `::1`). Matching ignores case
//! and a trailing dot.

use std::net::IpAddr;

/// Checks one `allow_domains` entry and returns it in canonical form.
pub fn normalize_domain_pattern(raw: &str) -> Result<String, String> {
    let p = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    let bad = |why: &str| Err(format!("allow_domains entry {raw:?}: {why}"));
    if p.is_empty() {
        return bad("empty");
    }
    if p.contains("://") || p.contains('/') {
        return bad("a host name only, without scheme or path (e.g. \"github.com\")");
    }
    let unbracketed = p.trim_start_matches('[').trim_end_matches(']');
    if unbracketed.parse::<IpAddr>().is_ok() {
        return Ok(unbracketed.to_string());
    }
    if p.contains(':') {
        return bad("no port here; ports go in allow_tcp_ports");
    }
    let name = match p.strip_prefix("*.") {
        Some(rest) => rest,
        None => p.as_str(),
    };
    if name.contains('*') {
        return bad("`*` is only allowed as a leading `*.` (e.g. \"*.github.com\")");
    }
    let label_ok = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    if name.len() > 253 || !name.split('.').all(label_ok) {
        return bad("not a valid host name");
    }
    if p.starts_with("*.") && !name.contains('.') {
        return bad("a wildcard needs at least two labels (\"*.example.com\", not \"*.com\")");
    }
    Ok(p)
}

/// Whether `host` (as a client asked for it) matches one of `patterns`
/// (already normalized).
pub fn domain_allowed(patterns: &[String], host: &str) -> bool {
    let host = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    let host_ip = host.parse::<IpAddr>().ok();
    patterns.iter().any(|p| {
        if let Some(suffix) = p.strip_prefix("*.") {
            host_ip.is_none()
                && host.len() > suffix.len() + 1
                && host.ends_with(suffix)
                && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
        } else if let (Some(a), Ok(b)) = (host_ip, p.parse::<IpAddr>()) {
            a == b
        } else {
            *p == host
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pats(list: &[&str]) -> Vec<String> {
        list.iter()
            .map(|p| normalize_domain_pattern(p).unwrap())
            .collect()
    }

    #[test]
    fn exact_names_match_only_themselves() {
        let p = pats(&["GitHub.com."]);
        assert!(domain_allowed(&p, "github.com"));
        assert!(domain_allowed(&p, "GITHUB.COM."));
        assert!(!domain_allowed(&p, "api.github.com"));
        assert!(!domain_allowed(&p, "evilgithub.com"));
        assert!(!domain_allowed(&p, "github.com.evil.net"));
    }

    #[test]
    fn wildcards_match_subdomains_not_the_apex() {
        let p = pats(&["*.npmjs.org"]);
        assert!(domain_allowed(&p, "registry.npmjs.org"));
        assert!(domain_allowed(&p, "a.b.npmjs.org"));
        assert!(!domain_allowed(&p, "npmjs.org"));
        assert!(!domain_allowed(&p, "evilnpmjs.org"));
        assert!(!domain_allowed(&p, ".npmjs.org"));
    }

    #[test]
    fn ip_literals_compare_as_addresses() {
        let p = pats(&["10.0.0.5", "[::1]"]);
        assert!(domain_allowed(&p, "10.0.0.5"));
        assert!(domain_allowed(&p, "[0:0:0:0:0:0:0:1]"));
        assert!(!domain_allowed(&p, "10.0.0.6"));
        assert!(!domain_allowed(&pats(&["*.0.0.5"]), "10.0.0.5"));
    }

    #[test]
    fn bad_patterns_are_rejected_with_a_reason() {
        for bad in [
            "",
            "https://github.com",
            "github.com/org",
            "github.com:443",
            "*",
            "*.com",
            "git*.com",
            "a..b",
            "-x.com",
        ] {
            assert!(normalize_domain_pattern(bad).is_err(), "{bad:?} accepted");
        }
        assert_eq!(
            normalize_domain_pattern(" *.Example.COM ").unwrap(),
            "*.example.com"
        );
    }
}
