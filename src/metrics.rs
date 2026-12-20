use anyhow::{Context, Result, ensure};
use flate2::read::MultiGzDecoder;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

#[derive(Default)]
struct Report {
    events: Vec<Value>,
    invalid_records: u64,
}

fn is_log_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".jsonl") || name.ends_with(".jsonl.gz"))
}

impl Report {
    fn read_file(&mut self, path: &Path) -> Result<()> {
        let file = File::open(path)?;
        let reader: Box<dyn Read> = if path.extension().is_some_and(|ext| ext == "gz") {
            Box::new(MultiGzDecoder::new(file))
        } else {
            Box::new(file)
        };
        for line in BufReader::new(reader).lines() {
            let line = line?;
            match serde_json::from_str::<Value>(&line) {
                Ok(value)
                    if value["schema_version"] == 1
                        && value["session_id"].is_string()
                        && value["event"].is_string() =>
                {
                    self.events.push(value)
                }
                _ => self.invalid_records += 1,
            }
        }
        Ok(())
    }

    fn summary(self) -> Value {
        type Key = (String, u64);
        let mut operations = BTreeMap::<Key, &Value>::new();
        let mut starts = BTreeSet::<Key>::new();
        let mut requests = BTreeMap::<Key, &Value>::new();
        let mut environment = BTreeMap::<String, (&str, &str)>::new();
        let mut outcomes = BTreeMap::<String, BTreeMap<String, u64>>::new();
        let mut hits = BTreeMap::<String, (u64, u64)>::new();
        let mut latencies =
            BTreeMap::<(String, String, String, String, String, String), Vec<u64>>::new();
        let mut cache = BTreeMap::<String, (u64, u64, u64, u64)>::new();
        let mut dropped = 0;
        let mut sessions = BTreeSet::new();
        let mut startups = BTreeSet::new();
        let mut shutdowns = BTreeSet::new();
        let mut event_counts = BTreeMap::<String, u64>::new();
        let mut duplicate_outcomes = 0;
        for event in &self.events {
            let session = text(event, "session_id");
            sessions.insert(session);
            let kind = text(event, "event");
            *event_counts.entry(kind.into()).or_default() += 1;
            match kind {
                "startup" => {
                    startups.insert(session);
                }
                "shutdown" => {
                    shutdowns.insert(session);
                }
                "backend" => {
                    environment
                        .entry(session.into())
                        .or_insert(("unknown", "unknown"))
                        .0 = text(event, "backend");
                }
                "gpu" => {
                    environment
                        .entry(session.into())
                        .or_insert(("unknown", "unknown"))
                        .1 = match event["software"].as_bool() {
                        Some(true) => "software",
                        Some(false) => "hardware",
                        None => "unknown",
                    };
                }
                "operation_start" => {
                    if let Some(id) = event["operation_id"].as_u64() {
                        starts.insert((session.into(), id));
                    }
                }
                "operation_end" => {
                    if let Some(id) = event["operation_id"].as_u64()
                        && operations.insert((session.into(), id), event).is_some()
                    {
                        duplicate_outcomes += 1;
                    }
                }
                "request" => {
                    if let Some(id) = event["id"].as_u64() {
                        requests.insert((session.into(), id), event);
                        if let Some(hit) = event["hit"].as_bool() {
                            let entry = hits.entry(text(event, "input_format").into()).or_default();
                            entry.0 += u64::from(hit);
                            entry.1 += 1;
                        }
                    }
                }
                "records_dropped" => dropped += number(event, "count"),
                "cache_inserted" | "cache_evicted" | "cache_cleared" | "cache_rejected" => {
                    let entry = cache.entry(text(event, "cache").into()).or_default();
                    entry.0 = entry.0.max(number(event, "cache_bytes"));
                    entry.1 = entry.1.max(number(event, "entries"));
                    entry.2 += u64::from(kind == "cache_evicted");
                    entry.3 += u64::from(kind == "cache_rejected");
                }
                _ => {}
            }
        }

        let incomplete_operations = starts
            .iter()
            .filter(|key| !operations.contains_key(*key))
            .count();
        let missing_starts = operations
            .keys()
            .filter(|key| !starts.contains(*key))
            .count();
        for end in operations.values() {
            let kind = text(end, "kind");
            let outcome = text(end, "outcome");
            *outcomes
                .entry(kind.into())
                .or_default()
                .entry(outcome.into())
                .or_default() += 1;
            if outcome == "ok" && matches!(kind, "book_open" | "directory_scan") {
                add_sample(
                    &mut latencies,
                    &environment,
                    end,
                    kind,
                    Dimensions {
                        format: text(end, "input_format"),
                        hit: "unknown",
                        purpose: "unknown",
                    },
                    "elapsed_us",
                );
            }
        }
        for event in &self.events {
            let session = text(event, "session_id");
            match text(event, "event") {
                "ready" | "frame" => {
                    let Some(id) = event["id"].as_u64() else {
                        continue;
                    };
                    let Some(request) = requests.get(&(session.into(), id)) else {
                        continue;
                    };
                    let Some(operation) = request["operation_id"].as_u64() else {
                        continue;
                    };
                    if operations
                        .get(&(session.into(), operation))
                        .is_none_or(|end| text(end, "outcome") != "ok")
                    {
                        continue;
                    }
                    let metric = if text(event, "event") == "ready" {
                        "frame_ready"
                    } else {
                        "next_frame"
                    };
                    let hit = match request["hit"].as_bool() {
                        Some(true) => "hit",
                        Some(false) => "miss",
                        None => "unknown",
                    };
                    add_sample(
                        &mut latencies,
                        &environment,
                        event,
                        metric,
                        Dimensions {
                            format: text(request, "input_format"),
                            hit,
                            purpose: "unknown",
                        },
                        "elapsed_us",
                    );
                }
                "book_enumerated" => {
                    let Some(id) = event["operation_id"].as_u64() else {
                        continue;
                    };
                    if operations
                        .get(&(session.into(), id))
                        .is_some_and(|end| text(end, "outcome") == "ok")
                    {
                        add_sample(
                            &mut latencies,
                            &environment,
                            event,
                            "book_enumeration",
                            Dimensions {
                                format: text(event, "input_format"),
                                hit: "unknown",
                                purpose: "unknown",
                            },
                            "elapsed_us",
                        );
                        add_sample(
                            &mut latencies,
                            &environment,
                            event,
                            "book_enumeration_queue_wait",
                            Dimensions {
                                format: text(event, "input_format"),
                                hit: "unknown",
                                purpose: "unknown",
                            },
                            "queue_wait_us",
                        );
                    }
                }
                "decode" | "thumb_ready" => {
                    let Some(id) = event["operation_id"].as_u64() else {
                        continue;
                    };
                    let Some(end) = operations.get(&(session.into(), id)) else {
                        continue;
                    };
                    if text(end, "outcome") != "ok" {
                        continue;
                    }
                    let purpose = if text(event, "event") == "thumb_ready" {
                        "thumbnail"
                    } else {
                        text(event, "purpose")
                    };
                    for (metric, field) in [
                        ("decode", "elapsed_us"),
                        ("decode_queue_wait", "queue_wait_us"),
                    ] {
                        add_sample(
                            &mut latencies,
                            &environment,
                            event,
                            metric,
                            Dimensions {
                                format: text(end, "input_format"),
                                hit: "unknown",
                                purpose,
                            },
                            field,
                        );
                    }
                }
                _ => {}
            }
        }

        let latency_rows: Vec<_> = latencies.into_iter().map(|((metric, format, hit, purpose, backend, gpu), mut samples)| {
            samples.sort_unstable();
            let n = samples.len();
            let median = (samples[(n - 1) / 2] as f64 + samples[n / 2] as f64) / 2.0;
            let p95 = samples[(n * 95).div_ceil(100) - 1];
            json!({"metric": metric, "input_format": format, "cache_hit": hit, "purpose": purpose,
                "backend": backend, "gpu": gpu, "samples": n,
                "median_us": median, "p95_us": p95, "max_us": samples[n - 1]})
        }).collect();
        let hits: BTreeMap<_, _> = hits
            .into_iter()
            .map(|(format, (hits, total))| {
                (
                    format,
                    json!({"hits": hits, "requests": total, "ratio": hits as f64 / total as f64}),
                )
            })
            .collect();
        let cache: BTreeMap<_, _> = cache.into_iter().map(|(kind, (bytes, entries, evictions, rejected))| {
            (kind, json!({"peak_bytes": bytes, "peak_entries": entries, "evictions": evictions, "insertion_rejections": rejected}))
        }).collect();
        let missing_startups = sessions.difference(&startups).count();
        let missing_shutdowns = sessions.difference(&shutdowns).count();
        json!({
            "schema_version": 1,
            "events": self.events.len(),
            "sessions": sessions.len(),
            "incomplete": self.invalid_records > 0 || dropped > 0 || incomplete_operations > 0
                || missing_starts > 0 || missing_startups > 0 || missing_shutdowns > 0 || duplicate_outcomes > 0,
            "invalid_records": self.invalid_records, "dropped_records": dropped,
            "unfinished_operations": incomplete_operations, "missing_operation_starts": missing_starts,
            "missing_session_startups": missing_startups, "missing_session_shutdowns": missing_shutdowns,
            "duplicate_outcomes": duplicate_outcomes, "event_counts": event_counts,
            "operation_outcomes": outcomes, "frame_cache": hits, "cache": cache,
            "latencies": latency_rows
        })
    }
}

fn text<'a>(event: &'a Value, field: &str) -> &'a str {
    event[field].as_str().unwrap_or("unknown")
}

fn number(event: &Value, field: &str) -> u64 {
    event[field].as_u64().unwrap_or(0)
}

type Samples = BTreeMap<(String, String, String, String, String, String), Vec<u64>>;
type Environments<'a> = BTreeMap<String, (&'a str, &'a str)>;

struct Dimensions<'a> {
    format: &'a str,
    hit: &'a str,
    purpose: &'a str,
}

fn add_sample(
    samples: &mut Samples,
    environment: &Environments<'_>,
    event: &Value,
    metric: &str,
    dimensions: Dimensions<'_>,
    field: &str,
) {
    if let Some(duration) = event[field].as_u64() {
        let (backend, gpu) = environment
            .get(text(event, "session_id"))
            .copied()
            .unwrap_or(("unknown", "unknown"));
        samples
            .entry((
                metric.into(),
                dimensions.format.into(),
                dimensions.hit.into(),
                dimensions.purpose.into(),
                backend.into(),
                gpu.into(),
            ))
            .or_default()
            .push(duration);
    }
}

pub fn summarize(paths: Vec<PathBuf>) -> Result<Value> {
    let mut files = BTreeSet::new();
    for path in paths {
        if path.is_dir() {
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                if entry.file_type()?.is_file() && is_log_file(&entry.path()) {
                    files.insert(entry.path());
                }
            }
        } else if is_log_file(&path) {
            files.insert(path);
        } else {
            anyhow::bail!("Expected a JSON Lines log, gzip log, or directory");
        }
    }
    ensure!(!files.is_empty(), "No diagnostic logs found");
    let mut report = Report::default();
    for file in files {
        report
            .read_file(&file)
            .context("Cannot read diagnostic log")?;
    }
    Ok(report.summary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;

    #[test]
    fn report_correlates_completed_requests_and_reads_gzip() -> Result<()> {
        let root =
            std::env::temp_dir().join(format!("panelope-metrics-test-{}", std::process::id()));
        fs::create_dir_all(&root)?;
        let plain = root.join("first.jsonl");
        let gzip = root.join("second.jsonl.gz");
        let records = [
            json!({"event":"startup"}),
            json!({"event":"backend", "backend":"x11"}),
            json!({"event":"gpu", "software":true}),
            json!({"event":"operation_start", "operation_id":1}),
            json!({"event":"request", "operation_id":1, "id":1, "hit":true, "input_format":"zip"}),
            json!({"event":"ready", "id":1, "elapsed_us":100}),
            json!({"event":"operation_end", "operation_id":1, "kind":"frame_ready", "outcome":"ok"}),
            json!({"event":"frame", "id":1, "elapsed_us":300}),
            json!({"event":"operation_start", "operation_id":2}),
            json!({"event":"request", "operation_id":2, "id":2, "hit":false, "input_format":"zip"}),
            json!({"event":"ready", "id":2, "elapsed_us":999}),
            json!({"event":"cache_inserted", "cache":"page", "cache_bytes":40, "entries":1}),
            json!({"event":"cache_evicted", "cache":"page", "cache_bytes":0, "entries":0}),
        ];
        let mut first = File::create(&plain)?;
        let mut second = GzEncoder::new(File::create(&gzip)?, Compression::default());
        for (index, mut record) in records.into_iter().enumerate() {
            record["schema_version"] = json!(1);
            record["session_id"] = json!("session");
            let writer: &mut dyn Write = if index < 6 { &mut first } else { &mut second };
            writeln!(writer, "{record}")?;
        }
        second.finish()?;
        let report = summarize(vec![plain, gzip])?;
        fs::remove_dir_all(root)?;
        assert_eq!(report["frame_cache"]["zip"]["ratio"], 0.5);
        assert_eq!(report["cache"]["page"]["peak_bytes"], 40);
        assert_eq!(report["cache"]["page"]["evictions"], 1);
        assert_eq!(report["unfinished_operations"], 1);
        assert_eq!(report["incomplete"], true);
        let latencies = report["latencies"].as_array().unwrap();
        assert_eq!(latencies.len(), 2);
        assert_eq!(latencies[0]["metric"], "frame_ready");
        assert_eq!(latencies[0]["samples"], 1);
        assert_eq!(latencies[0]["p95_us"], 100);
        assert_eq!(latencies[1]["metric"], "next_frame");
        assert_eq!(latencies[1]["max_us"], 300);
        Ok(())
    }
}
