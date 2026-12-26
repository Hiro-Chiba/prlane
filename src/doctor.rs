//! `prlane doctor`: measures what the queries really cost on this account.

use crate::client::{Github, Reply, Transport};
use crate::config::Config;
use crate::files::Paths;
use crate::pace::RESERVE_DIVISOR;
use crate::query::{self, Light, ListData, NodesData, RateLimit, RawDetail};
use crate::text::{day_start, hm, iso, month_start, now, width};
use serde_json::json;
use std::time::Instant;

pub fn run(cfg: &Config, host: &str, paths: &Paths) -> Result<String, String> {
    let l = cfg.labels();
    let fail = |e: crate::client::FetchError| match &e {
        // Here, unlike on the screen, the technical reason helps.
        crate::client::FetchError::Network(why) => format!("{}: {why}", e.message(l)),
        _ => e.message(l),
    };
    let mut net = Github::connect(host).map_err(fail)?;
    let mut out = Vec::new();
    let t = now();
    let names = [l.doctor_list, l.doctor_watch, l.doctor_detail];
    let widest = names.map(width).into_iter().max().unwrap_or(0);
    let row = |name: &str, prs, cost, ms| {
        let pad = " ".repeat(widest - width(name));
        (l.doctor_row)(&format!("{name}{pad}"), prs, cost, ms)
    };
    let merged = |from| format!("is:pr is:merged author:@me merged:>={}", iso(from));

    let clock = Instant::now();
    let r: Reply<ListData> = net
        .send(
            query::LIST,
            json!({
                "open": "is:pr is:open archived:false author:@me sort:updated-desc",
                "merged": merged(day_start(t)), "month": merged(month_start(t)),
                "ours": "", "limited": false,
                "first": query::LIST_PAGE,
            }),
        )
        .map_err(fail)?;
    let list_ms = clock.elapsed().as_millis() as u64;
    out.push((l.doctor_login)(&r.data.viewer.login, host));
    if let Some(w) = &r.warning {
        out.push(w.message(l));
    }
    out.push(l.doctor_header.to_owned());
    let cost = |rl: &Option<RateLimit>| rl.as_ref().map_or(0, |r| r.cost);
    let open: Vec<String> = r
        .data
        .open
        .nodes
        .iter()
        .flatten()
        .map(|p| p.id.clone())
        .collect();
    let listed = open.len() + r.data.merged.nodes.len();
    let list_cost = cost(&r.data.rate_limit);
    out.push(row(l.doctor_list, listed, list_cost, list_ms));
    let mut last = r.data.rate_limit;
    let (mut watch_cost, mut detail_cost) = (1, 0);

    if !open.is_empty() {
        let clock = Instant::now();
        let r: Reply<NodesData<Light>> = net
            .send(query::PROBE, json!({ "ids": open }))
            .map_err(fail)?;
        let ms = clock.elapsed().as_millis() as u64;
        watch_cost = cost(&r.data.rate_limit);
        out.push(row(l.doctor_watch, open.len(), watch_cost, ms));

        let ids = &open[..open.len().min(query::DETAIL_MAX)];
        let clock = Instant::now();
        let r: Reply<NodesData<RawDetail>> = net
            .send(
                query::DETAIL,
                json!({"ids": ids, "threads": query::THREADS_PER_PR}),
            )
            .map_err(fail)?;
        let ms = clock.elapsed().as_millis() as u64;
        detail_cost = cost(&r.data.rate_limit);
        out.push(row(l.doctor_detail, ids.len(), detail_cost, ms));
        last = r.data.rate_limit;
    }

    if let Some(q) = last {
        // At most one detail query goes with each list when nothing changes.
        let hourly = watch_cost * (3_600 / cfg.watch_seconds)
            + (list_cost + detail_cost) * (3_600 / cfg.list_seconds);
        out.push((l.doctor_total)(
            hourly,
            q.limit,
            hourly * 100 / q.limit.max(1),
        ));
        out.push((l.doctor_left)(q.remaining, q.limit, &hm(q.reset_at)));
        let spare = q.remaining.saturating_sub(q.limit / RESERVE_DIVISOR);
        let left = u32::try_from((q.reset_at - t).clamp(0, 3_600)).unwrap_or(0);
        out.push(
            if hourly * left / 3_600 <= spare {
                l.doctor_ok
            } else {
                l.doctor_tight
            }
            .to_owned(),
        );
    }
    out.push((l.doctor_data)(&paths.data_dir().display().to_string()));
    Ok(out.join("\n"))
}
