use std::net::IpAddr;

use url::Url;

pub fn site_of(raw_url: &str) -> Option<(String, String)> {
    let parsed = Url::parse(raw_url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    Some((parsed.scheme().to_ascii_lowercase(), site_host(&host)))
}

pub fn same_site(left_url: &str, right_url: &str) -> bool {
    let (Some(left), Some(right)) = (site_of(left_url), site_of(right_url)) else {
        return false;
    };
    left == right
}

fn site_host(host: &str) -> String {
    if host == "localhost" || host.ends_with(".localhost") {
        return "localhost".to_owned();
    }
    if host.parse::<IpAddr>().is_ok() {
        return host.to_owned();
    }
    let labels = host.split('.').collect::<Vec<_>>();
    if labels.len() <= 2 {
        return host.to_owned();
    }
    labels[labels.len() - 2..].join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_comparison_ignores_port_and_uses_registrable_host() {
        assert!(same_site(
            "http://127.0.0.1:8080/a",
            "http://127.0.0.1:9090/b"
        ));
        assert!(!same_site(
            "http://127.0.0.1:8080/a",
            "http://localhost:8080/b"
        ));
        assert!(same_site("http://a.localhost:1/", "http://b.localhost:2/"));
        assert!(same_site(
            "https://www.example.com/",
            "https://api.example.com/"
        ));
        assert!(!same_site("https://example.com/", "http://example.com/"));
        assert!(!same_site("http://a.test/", "http://b.test/"));
    }
}
