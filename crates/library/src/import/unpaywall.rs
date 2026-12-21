//! Unpaywall (`api.unpaywall.org/v2/{doi}?email=`): only asked when the user entered an
//! email in Settings › Library & PDFs (the email is sent with every request).

use serde_json::Value;

pub const BASE: &str = "https://api.unpaywall.org";

pub fn url(base: &str, doi: &str, email: &str) -> String {
    format!("{base}/v2/{}?email={}", super::http::encode_path(doi), super::http::encode_query(email))
}

/// Best open-access PDF: `best_oa_location.url_for_pdf`, else the first location with a PDF.
pub fn parse_pdf(json: &Value) -> Option<String> {
    let pdf = |loc: &Value| {
        loc.get("url_for_pdf").and_then(Value::as_str).filter(|u| u.starts_with("http")).map(str::to_string)
    };
    if !json.get("is_oa").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    json.get("best_oa_location").and_then(pdf).or_else(|| json.get("oa_locations")?.as_array()?.iter().find_map(pdf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_best_location() {
        let p = format!("{}/../../fixtures/http/unpaywall/dps.json", env!("CARGO_MANIFEST_DIR"));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        assert_eq!(parse_pdf(&v).as_deref(), Some("https://example.org/pdf/dps.pdf"));
        assert_eq!(parse_pdf(&serde_json::json!({"is_oa": false, "best_oa_location": null})), None);
        let v = serde_json::json!({"is_oa": true, "best_oa_location": {"url_for_pdf": null}, "oa_locations": [{"url_for_pdf": "https://x.org/a.pdf"}]});
        assert_eq!(parse_pdf(&v).as_deref(), Some("https://x.org/a.pdf"));
        assert_eq!(url(BASE, "10.1/x", "a@b.org"), "https://api.unpaywall.org/v2/10.1/x?email=a%40b.org");
    }
}
