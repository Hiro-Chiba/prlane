//! Prints the GraphQL queries as JSON for `tools/check-queries.mjs`.

use prlane::query;

fn main() {
    println!(
        "{}",
        serde_json::json!({
            "list": query::LIST,
            "page": query::PAGE,
            "watch": query::PROBE,
            "detail": query::DETAIL,
            "checks": query::CHECKS,
        })
    );
}
