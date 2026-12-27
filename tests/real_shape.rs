//! Reads answers generated from GitHub's published schema, to catch a field
//! that has another type than expected. See docs/testing.md.

use prlane::config::Rules;
use prlane::query::*;
use prlane::{client, digest};

#[test]
#[ignore = "needs samples from tools/check-queries.mjs in PRLANE_SAMPLES"]
fn answers_with_the_real_shape() {
    let dir = std::path::PathBuf::from(std::env::var("PRLANE_SAMPLES").expect("PRLANE_SAMPLES"));
    let open = |name: &str| std::fs::File::open(dir.join(format!("{name}.json"))).unwrap();
    let ok = client::Limits::default();

    let mine = client::read_reply::<OrganizationsData>(200, &ok, open("organizations")).unwrap();
    assert!(!mine.data.viewer.organizations.nodes.is_empty());
    let list = client::read_reply::<ListData>(200, &ok, open("list")).unwrap();
    assert!(!list.data.open.nodes.is_empty());
    let page = client::read_reply::<PageData>(200, &ok, open("page")).unwrap();
    assert!(!page.data.page.nodes.is_empty());
    let watch = client::read_reply::<NodesData<Light>>(200, &ok, open("watch")).unwrap();
    assert!(watch.data.nodes.iter().any(Option::is_some));
    let detail = client::read_reply::<NodesData<RawDetail>>(200, &ok, open("detail")).unwrap();
    for d in detail.data.nodes.iter().flatten() {
        digest::detail(d, "me", &Rules::default());
    }
    let checks = client::read_reply::<NodesData<RawChecks>>(200, &ok, open("checks")).unwrap();
    let others = client::read_reply::<OthersData>(200, &ok, open("others")).unwrap();
    let pulls = others.data.repository.unwrap().pull_requests;
    assert!(!pulls.nodes.is_empty());
    assert!(
        checks
            .data
            .nodes
            .iter()
            .flatten()
            .any(|c| !digest::failed_checks(c).is_empty())
    );
}
