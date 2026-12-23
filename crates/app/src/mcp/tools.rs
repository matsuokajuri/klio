//! Agent 能用的工具。每个都是对已载入日志的一次查询。

use jiff::civil::{Date, DateTime};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use klio_core::{Change, Channel, Event, Incident, Kind, Level, Origin, Source, evt, lang, remark};
use serde_json::{Value, json};

use super::Outcome;
use crate::autopsy::{self, Examined};
use crate::data::{Loaded, ranking, source_of};

/// 一次最多给多少条，免得把对方的上下文塞满。
const MOST: usize = 200;
const LONGEST: usize = 6000;

fn key(kind: Kind) -> &'static str {
    match kind {
        Kind::Stop => "blue_screen_or_power_loss",
        Kind::Crash => "program_crash",
        Kind::Hang => "program_hang",
        Kind::Service => "service_failure",
        Kind::Hardware => "disk_or_hardware",
        Kind::Update => "update_or_install",
    }
}

fn level_key(level: Level) -> &'static str {
    match level {
        Level::Critical => "critical",
        Level::Error => "error",
        Level::Warning => "warning",
        Level::Info => "info",
    }
}

pub fn list() -> Vec<Value> {
    let when = |edge: &str| {
        json!({
            "type": "string",
            "description": format!("{edge}, as a local date (2026-12-22), a local time \
                (2026-12-22T09:30) or a time with an offset (2026-12-22T09:30:00+09:00)")
        })
    };
    let limit = json!({
        "type": "integer", "minimum": 1, "maximum": MOST,
        "description": "How many to return, 50 if left out"
    });
    let offset = json!({
        "type": "integer", "minimum": 0,
        "description": "How many of the newest to skip, for the next page"
    });
    let id = |what: &str| {
        json!({
            "type": "object",
            "properties": { "id": { "type": "string", "description": what } },
            "required": ["id"],
            "additionalProperties": false
        })
    };
    let tool = |name: &str, title: &str, description: &str, schema: Value| {
        json!({
            "name": name,
            "title": title,
            "description": description,
            "inputSchema": schema,
            "annotations": {
                "readOnlyHint": true, "destructiveHint": false,
                "idempotentHint": true, "openWorldHint": false
            }
        })
    };
    vec![
        tool(
            "get_overview",
            "Overview of recent problems",
            "Call this first. Gives the current time, how far back each log reaches, how many \
             problems of each kind were found in the last 24 hours, 7 days and 30 days, the \
             subjects with the most problems, and the newest ones.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        ),
        tool(
            "list_incidents",
            "List problems",
            "Lists the problems Klio found, newest first. A problem may rest on several log \
             records. Use get_incident for the explanation of one.",
            json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": Kind::ALL.map(key) },
                    "query": {
                        "type": "string",
                        "description": "Only problems mentioning this text, such as a program or an error code"
                    },
                    "from": when("Earliest time"),
                    "to": when("Latest time"),
                    "limit": limit,
                    "offset": offset
                },
                "additionalProperties": false
            }),
        ),
        tool(
            "get_incident",
            "Explain one problem",
            "Everything about one problem: what happened, possible causes, what to do, the \
             evidence, when it first appeared, which updates, drivers and programs were installed \
             in the three days before that, the original event messages, and for kernel errors the \
             analysis of the crash dump. Installed shortly before does not mean it was the cause.",
            id("The id from list_incidents or get_overview, such as System/12345"),
        ),
        tool(
            "list_changes",
            "List what was installed or removed",
            "Windows updates and drivers installed, and programs installed or removed, newest \
             first. Useful for what changed before a problem began. Programs that do not use an \
             MSI package usually leave no record. Times before knownSince are incomplete.",
            json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Only changes mentioning this text, such as a program or a KB number"
                    },
                    "from": when("Earliest time"),
                    "to": when("Latest time"),
                    "limit": limit,
                    "offset": offset
                },
                "additionalProperties": false
            }),
        ),
        tool(
            "search_records",
            "Search raw log records",
            "Searches the raw records of the System and Application logs, newest first, together \
             with the records of installed updates and drivers from two smaller logs. Many \
             records marked as errors are harmless; where Klio knows, it says so in remark.",
            json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Text in the source name or the event data, or an event id"
                    },
                    "source": { "type": "string", "description": "Part of the source (provider) name" },
                    "event_id": { "type": "integer" },
                    "level": {
                        "type": "string", "enum": Level::ALL.map(level_key),
                        "description": "This level or worse"
                    },
                    "log": { "type": "string", "enum": ["System", "Application"] },
                    "from": when("Earliest time"),
                    "to": when("Latest time"),
                    "limit": limit,
                    "offset": offset
                },
                "additionalProperties": false
            }),
        ),
        tool(
            "get_record",
            "Read one log record",
            "One raw record in full, with the message Windows shows for it, plus the records \
             written just before and after it.",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Such as System/12345" },
                    "around": {
                        "type": "integer", "minimum": 0, "maximum": 30,
                        "description": "How many records to include on each side, 5 if left out"
                    }
                },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
    ]
}

pub fn call(name: &str, arguments: &Value, data: &Loaded, tz: &TimeZone) -> Outcome {
    if data.events.is_empty() && !data.errors.is_empty() {
        return Err(data.errors.join(tc!("分句", "；")));
    }
    let query = Query { data, tz };
    match name {
        "get_overview" => Ok(query.overview()),
        "list_incidents" => query.incidents(arguments),
        "get_incident" => query.incident(arguments),
        "list_changes" => query.changes(arguments),
        "search_records" => query.records(arguments),
        "get_record" => query.record(arguments),
        _ => Err(tf!("没有名为 {name} 的工具", name)),
    }
}

/// 参数类型不对时说清楚，而不是当作没给。
fn text<'a>(arguments: &'a Value, name: &str) -> Result<Option<&'a str>, String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.trim()).filter(|t| !t.is_empty())),
        Some(other) => Err(tf!("{name} 应该是字符串，收到的是 {other}", name, other)),
    }
}

fn whole(arguments: &Value, name: &str) -> Result<Option<usize>, String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => match value.as_u64() {
            Some(n) => Ok(Some(n as usize)),
            None => Err(tf!(
                "{name} 应该是不小于 0 的整数，收到的是 {value}",
                name,
                value
            )),
        },
    }
}

fn choice<T: Copy>(
    arguments: &Value,
    name: &str,
    options: &[T],
    key: impl Fn(T) -> &'static str,
) -> Result<Option<T>, String> {
    let Some(asked) = text(arguments, name)? else {
        return Ok(None);
    };
    let found = options
        .iter()
        .find(|&&o| key(o).eq_ignore_ascii_case(asked));
    found.copied().map(Some).ok_or_else(|| {
        let known: Vec<_> = options.iter().map(|&o| key(o)).collect();
        tf!(
            "{name} 只能是 {options}",
            name,
            options = lang::list(&known)
        )
    })
}

/// 截短，并去掉 Windows 夹在日期里的方向标记，它们看不见却会妨碍比对。
fn cut(text: &str) -> String {
    let text = text.replace(['\u{200E}', '\u{200F}'], "");
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}… {}", &text[..end], t!("（后面还有，已省略）")),
        None => text,
    }
}

fn id_of(source: Source) -> String {
    format!("{}/{}", source.channel.name(), source.record)
}

struct Query<'a> {
    data: &'a Loaded,
    tz: &'a TimeZone,
}

impl Query<'_> {
    fn clock(&self, time: Timestamp) -> String {
        let zoned = time.to_zoned(self.tz.clone());
        zoned.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
    }

    /// 只写日期时，起点是当天零点，终点是当天结束。
    fn moment(&self, arguments: &Value, name: &str) -> Result<Option<Timestamp>, String> {
        let Some(asked) = text(arguments, name)? else {
            return Ok(None);
        };
        let local = |at: DateTime| at.to_zoned(self.tz.clone()).ok().map(|z| z.timestamp());
        let day = || {
            let date: Date = asked.parse().ok()?;
            if name == "to" {
                Some(local(date.tomorrow().ok()?.into())? - SignedDuration::from_nanos(1))
            } else {
                local(date.into())
            }
        };
        let found = asked.parse::<Timestamp>().ok().or_else(|| {
            // 只有日期的文字也能解析成零点的时刻，要先按日期处理。
            if asked.len() <= 10 {
                day()
            } else {
                local(asked.parse().ok()?)
            }
        });
        found
            .map(Some)
            .ok_or_else(|| tf!("{name} 不是能识别的时间：{asked}", name, asked))
    }

    fn range(&self, arguments: &Value) -> Result<(Timestamp, Timestamp), String> {
        let from = self.moment(arguments, "from")?.unwrap_or(Timestamp::MIN);
        let to = self.moment(arguments, "to")?.unwrap_or(Timestamp::MAX);
        if from > to {
            return Err(t!("from 比 to 还晚").into());
        }
        Ok((from, to))
    }

    fn brief(&self, incident: &Incident) -> Value {
        let mut out = json!({
            "id": incident.sources.first().map(|&s| id_of(s)),
            "time": self.clock(incident.time),
            "kind": key(incident.kind),
            "title": incident.title,
        });
        if !incident.note.is_empty() {
            out["note"] = json!(incident.note);
        }
        out
    }

    fn line(&self, event: &Event) -> Value {
        let mut out = json!({
            "id": id_of(source_of(event)),
            "time": self.clock(event.time),
            "level": level_key(event.level),
            "source": &*event.provider,
            "eventId": event.id,
        });
        let brief = event.brief();
        if !brief.is_empty() {
            out["data"] = json!(brief);
        }
        if let Some(change) = self.data.change(source_of(event)) {
            out["change"] = json!(change.text);
        } else if let Some(remark) = remark(&self.data.events, event) {
            out["remark"] = json!({ "canBeIgnored": remark.ignorable, "text": remark.text });
        }
        out
    }

    fn overview(&self) -> Value {
        let now = Timestamp::now();
        let since = |hours| now - SignedDuration::from_hours(hours);
        let incidents = &self.data.incidents;
        let tally = |hours| {
            let recent = incidents.iter().filter(|i| i.time >= since(hours));
            let mut counts = Kind::ALL.map(|kind| (key(kind), 0));
            for incident in recent {
                counts[incident.kind as usize].1 += 1;
            }
            counts
                .into_iter()
                .map(|(name, n)| (name.to_owned(), json!(n)))
                .collect::<Value>()
        };
        let month: Vec<usize> = (0..incidents.len())
            .filter(|&n| incidents[n].time >= since(30 * 24))
            .collect();
        let top: Vec<_> = ranking(incidents, &month)
            .iter()
            .take(10)
            .map(|rank| {
                let mut newest = self.brief(&incidents[rank.newest]);
                newest["count"] = json!(rank.count);
                newest
            })
            .collect();
        let logs: Vec<_> = self
            .data
            .oldest
            .iter()
            // 本机的安装日志只取了一小部分，条数和起点都不能代表整个日志。
            .filter(|(c, _)| self.data.origin != Origin::Local || !Channel::INSTALLS.contains(c))
            .map(|(channel, oldest)| {
                let count = self.data.events.iter().filter(|e| e.channel == *channel);
                json!({
                    "log": channel.name(),
                    "oldestRecord": self.clock(*oldest),
                    "records": count.count(),
                })
            })
            .collect();
        let mut out = json!({
            "now": self.clock(now),
            "logs": logs,
            "problems": {
                "last24Hours": tally(24),
                "last7Days": tally(7 * 24),
                "last30Days": tally(30 * 24),
            },
            "mostFrequentLast30Days": top,
            "newest": incidents.iter().take(10).map(|i| self.brief(i)).collect::<Vec<_>>(),
        });
        if !self.data.errors.is_empty() {
            out["couldNotRead"] = json!(self.data.errors);
        }
        out
    }

    fn incidents(&self, arguments: &Value) -> Outcome {
        let kind = choice(arguments, "kind", &Kind::ALL, key)?;
        let needle = text(arguments, "query")?.unwrap_or_default().to_lowercase();
        let (from, to) = self.range(arguments)?;
        let found = self.data.incidents.iter().filter(|i| {
            kind.is_none_or(|k| k == i.kind) && (from..=to).contains(&i.time) && i.matches(&needle)
        });
        page(arguments, "incidents", found, |i| self.brief(i))
    }

    fn change(&self, change: &Change) -> Value {
        json!({
            "id": id_of(change.source),
            "time": self.clock(change.time),
            "change": change.text,
        })
    }

    fn changes(&self, arguments: &Value) -> Outcome {
        let needle = text(arguments, "query")?.unwrap_or_default().to_lowercase();
        let (from, to) = self.range(arguments)?;
        let found = self.data.changes.iter();
        let found = found.filter(|c| (from..=to).contains(&c.time) && c.matches(&needle));
        let mut out = page(arguments, "changes", found, |c| self.change(c))?;
        out["knownSince"] = json!(self.data.changes_since().map(|time| self.clock(time)));
        Ok(out)
    }

    fn records(&self, arguments: &Value) -> Outcome {
        let worst = choice(arguments, "level", &Level::ALL, level_key)?;
        let log = choice(arguments, "log", &Channel::LOCAL, Channel::name)?;
        let needle = text(arguments, "query")?.unwrap_or_default().to_lowercase();
        let source = text(arguments, "source")?
            .unwrap_or_default()
            .to_lowercase();
        let number = whole(arguments, "event_id")?;
        let (from, to) = self.range(arguments)?;
        let found = self.data.events.iter().filter(|e| {
            worst.is_none_or(|w| e.level <= w)
                && log.is_none_or(|c| c == e.channel)
                && number.is_none_or(|n| n == e.id as usize)
                && (from..=to).contains(&e.time)
                && klio_core::model::contains(&e.provider, &source)
                && e.matches(&needle)
        });
        page(arguments, "records", found, |e| self.line(e))
    }

    fn source(&self, arguments: &Value) -> Result<Source, String> {
        let asked = text(arguments, "id")?.ok_or(t!("缺少 id"))?;
        // 日志名里自己也可能有斜杠。
        let parsed = asked.rsplit_once('/').and_then(|(log, record)| {
            let known = Channel::LOCAL.into_iter().chain(Channel::INSTALLS);
            let mut known = known.filter(|c| c.name().eq_ignore_ascii_case(log));
            Some(Source {
                channel: known.next()?,
                record: record.parse().ok()?,
            })
        });
        parsed.ok_or_else(|| tf!("id 应该像 System/12345，收到的是 {asked}", asked))
    }

    fn owner(&self, source: Source) -> Option<&Incident> {
        self.data
            .incidents
            .iter()
            .find(|i| i.sources.contains(&source))
    }

    fn message(&self, source: Source) -> Value {
        match evt::read_raw(&self.data.origin, source) {
            Ok(raw) => json!(raw.message.map(|m| cut(&m))),
            Err(err) => json!(tf!("（读取失败：{err}）", err = format!("{err:#}"))),
        }
    }

    fn incident(&self, arguments: &Value) -> Outcome {
        let source = self.source(arguments)?;
        let incident = self.owner(source).ok_or_else(|| {
            tf!(
                "{id} 不属于任何问题；用 get_record 看这条记录本身",
                id = id_of(source)
            )
        })?;
        let facts = |facts: &[(&'static str, String)]| -> Vec<Value> {
            let lines = facts.iter();
            lines
                .map(|(label, value)| json!(tf!("{label}：{value}", label, value)))
                .collect()
        };
        let mut out = self.brief(incident);
        if let Some(until) = incident.until {
            out["startedAgain"] = json!(self.clock(until));
        }
        out["whatHappened"] = json!(incident.what);
        out["possibleCauses"] = json!(incident.causes);
        out["whatToDo"] = json!(incident.advice);
        out["evidence"] = json!(facts(&incident.facts));
        if let Some(first) = incident.first {
            out["firstAppeared"] = json!(self.clock(first));
        }
        if !incident.changes.is_empty() {
            let name = match incident.first {
                Some(_) => "changesInTheThreeDaysBeforeItFirstAppeared",
                None => "changesInTheThreeDaysBefore",
            };
            out[name] = incident.changes.iter().map(|c| self.change(c)).collect();
        }
        if let Some(window) = incident.dump {
            let dump = match autopsy::examine(window) {
                Examined::Done(done) => Some(json!({
                    "conclusion": done.verdict.headline,
                    "reasons": done.verdict.reasons,
                    "whatToDo": done.verdict.advice,
                    "evidence": facts(&done.verdict.facts),
                    "file": done.path.as_ref().map(|p| p.display().to_string()),
                })),
                _ if !window.expected => None,
                Examined::Denied => Some(json!({
                    "notAvailable": t!("转储只有管理员能读。用户可以在 Klio 里打开这个问题，点“以管理员身份读取”。")
                })),
                Examined::Failed(err) => Some(json!({ "notAvailable": err })),
                _ => Some(json!({ "notAvailable": t!("没有找到这次的转储文件") })),
            };
            if let Some(dump) = dump {
                out["crashDump"] = dump;
            }
        }
        // 连续写了很多条时内容都差不多，看前几条就够。
        let records = incident.sources.iter().take(4);
        out["records"] = records
            .map(|&s| json!({ "id": id_of(s), "message": self.message(s) }))
            .collect();
        out["recordCount"] = json!(incident.sources.len());
        Ok(out)
    }

    fn record(&self, arguments: &Value) -> Outcome {
        let source = self.source(arguments)?;
        let around = whole(arguments, "around")?.unwrap_or(5).min(30);
        let events = &self.data.events;
        let at = events
            .iter()
            .position(|e| source_of(e) == source)
            .ok_or_else(|| tf!("没有 {id}，可能已经被系统覆盖", id = id_of(source)))?;
        let mut out = self.line(&events[at]);
        out["data"] = events[at].data.iter().map(|d| json!(cut(d))).collect();
        out["message"] = self.message(source);
        if let Some(incident) = self.owner(source) {
            out["partOf"] = self.brief(incident);
        }
        // 日志从新到旧存放，给出时按先后顺序。
        let near = |part: &[Event]| -> Value { part.iter().rev().map(|e| self.line(e)).collect() };
        out["after"] = near(&events[at.saturating_sub(around)..at]);
        out["before"] = near(&events[at + 1..events.len().min(at + 1 + around)]);
        Ok(out)
    }
}

/// 取一页，并说明一共有多少。
fn page<T>(
    arguments: &Value,
    name: &str,
    found: impl Iterator<Item = T>,
    show: impl Fn(T) -> Value,
) -> Outcome {
    let limit = whole(arguments, "limit")?.unwrap_or(50).clamp(1, MOST);
    let offset = whole(arguments, "offset")?.unwrap_or(0);
    let (mut total, mut shown) = (0, Vec::new());
    for item in found {
        if total >= offset && shown.len() < limit {
            shown.push(show(item));
        }
        total += 1;
    }
    let mut out = json!({ "total": total, "returned": shown.len() });
    if offset + shown.len() < total {
        out["nextOffset"] = json!(offset + shown.len());
    }
    out[name] = json!(shown);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tests::{at, crash, event, file, install};

    fn sample() -> Loaded {
        let mut events = vec![
            crash(at("2026-12-20T10:00:00Z"), 1, "alpha.exe"),
            crash(at("2026-12-21T10:00:00Z"), 2, "beta.exe"),
            crash(at("2026-12-22T10:00:00Z"), 3, "alpha.exe"),
        ];
        for n in 0..300u32 {
            let time = at("2026-12-21T12:00:00Z") + SignedDuration::from_secs(n.into());
            events.push(event(time, 100 + u64::from(n), "Noise", 7, &["hello"]));
        }
        Loaded::build(file(), events, vec![], &TimeZone::UTC)
    }

    fn ask(name: &str, arguments: Value) -> Outcome {
        call(name, &arguments, &sample(), &TimeZone::UTC)
    }

    fn ids(value: &Value) -> Vec<&str> {
        let items = value.as_array().unwrap();
        items.iter().map(|i| i["id"].as_str().unwrap()).collect()
    }

    #[test]
    fn incidents_can_be_narrowed_down() {
        let all = ask("list_incidents", Value::Null).unwrap();
        assert_eq!(all["total"], 3);
        assert_eq!(ids(&all["incidents"])[0], "Application/3");
        let some = ask(
            "list_incidents",
            json!({ "query": "ALPHA", "to": "2026-12-21" }),
        )
        .unwrap();
        assert_eq!(ids(&some["incidents"]), ["Application/1"]);
        // 只写日期的终点包含那一整天。
        let day = json!({ "from": "2026-12-21", "to": "2026-12-21" });
        assert_eq!(ask("list_incidents", day).unwrap()["total"], 1);
        let precise = json!({ "from": "2026-12-21T19:00:01+09:00" });
        assert_eq!(ask("list_incidents", precise).unwrap()["total"], 1);
        let local = json!({ "from": "2026-12-21T10:00" });
        assert_eq!(ask("list_incidents", local).unwrap()["total"], 2);
    }

    #[test]
    fn long_results_come_in_pages() {
        let first = ask("search_records", json!({ "source": "noise" })).unwrap();
        assert_eq!(
            (&first["total"], &first["returned"]),
            (&json!(300), &json!(50))
        );
        assert_eq!(first["nextOffset"], 50);
        let last = json!({ "source": "noise", "offset": 200, "limit": 9999 });
        let last = ask("search_records", last).unwrap();
        assert_eq!(last["returned"], 100);
        assert!(last.get("nextOffset").is_none());
        let none = ask("search_records", json!({ "event_id": 1 })).unwrap();
        assert_eq!(none["total"], 0);
        let bad = ask(
            "search_records",
            json!({ "level": "error", "query": "bad.dll" }),
        );
        assert_eq!(bad.unwrap()["total"], 3);
    }

    #[test]
    fn a_record_comes_with_its_neighbours_in_order() {
        let record = ask(
            "get_record",
            json!({ "id": "Application/102", "around": 2 }),
        )
        .unwrap();
        assert_eq!(
            ids(&record["before"]),
            ["Application/100", "Application/101"]
        );
        assert_eq!(
            ids(&record["after"]),
            ["Application/103", "Application/104"]
        );
        let first = ask("get_record", json!({ "id": "application/1" })).unwrap();
        assert_eq!(first["before"], json!([]));
        assert_eq!(first["partOf"]["title"], "alpha.exe");
    }

    #[test]
    fn an_incident_is_explained_in_full() {
        let found = ask("get_incident", json!({ "id": "Application/2" })).unwrap();
        assert_eq!(found["kind"], "program_crash");
        assert!(found["whatHappened"].as_str().unwrap().contains("beta.exe"));
        assert!(found["evidence"].to_string().contains("bad.dll"));
        assert!(found.get("crashDump").is_none());
        let error = ask("get_incident", json!({ "id": "Application/100" })).unwrap_err();
        assert!(error.contains("get_record"));
    }

    #[test]
    fn changes_are_listed_and_tied_to_the_first_appearance() {
        let device = Event {
            channel: Channel::DEVICES,
            ..event(
                at("2026-12-18T10:00:00Z"),
                9,
                "Microsoft-Windows-Kernel-PnP",
                400,
                &["PCI", "oem7.inf", "{4d36e968-}", "", "3.1", "Maker"],
            )
        };
        let data = Loaded::build(
            file(),
            vec![
                event(at("2026-12-01T00:00:00Z"), 1, "Noise", 7, &[]),
                install(at("2026-12-17T10:00:00Z"), 2, "Tool"),
                device,
                crash(at("2026-12-19T10:00:00Z"), 3, "a.exe"),
                install(at("2026-12-20T10:00:00Z"), 4, "Later"),
                crash(at("2026-12-22T10:00:00Z"), 5, "a.exe"),
            ],
            vec![],
            &TimeZone::UTC,
        );
        let ask = |name, arguments| call(name, &arguments, &data, &TimeZone::UTC).unwrap();
        let all = ask("list_changes", json!({}));
        let device = "Microsoft-Windows-Kernel-PnP/Configuration/9";
        assert_eq!(
            ids(&all["changes"]),
            ["Application/4", device, "Application/2"]
        );
        let some = json!({ "query": "TOOL", "to": "2026-12-18" });
        assert_eq!(
            ids(&ask("list_changes", some)["changes"]),
            ["Application/2"]
        );

        let found = ask("get_incident", json!({ "id": "Application/5" }));
        assert_eq!(found["firstAppeared"], "2026-12-19T10:00:00+00:00");
        let before = &found["changesInTheThreeDaysBeforeItFirstAppeared"];
        assert_eq!(ids(before), [device, "Application/2"]);
        let record = ask("get_record", json!({ "id": device }));
        assert_eq!(
            record["change"],
            "安装了设备驱动：Maker oem7.inf 3.1（显卡）"
        );
    }

    #[test]
    fn wrong_arguments_are_explained() {
        for (name, arguments, hint) in [
            ("list_incidents", json!({ "kind": "x" }), "program_crash"),
            (
                "list_incidents",
                json!({ "from": "yesterday" }),
                "yesterday",
            ),
            (
                "list_incidents",
                json!({ "from": "2026-12-22", "to": "2026-12-01" }),
                "晚",
            ),
            ("list_incidents", json!({ "limit": -1 }), "limit"),
            ("list_incidents", json!({ "query": 5 }), "query"),
            ("get_record", json!({}), "id"),
            ("get_record", json!({ "id": "Security/1" }), "System/12345"),
            ("get_record", json!({ "id": "System/99" }), "没有"),
        ] {
            let error = ask(name, arguments.clone()).unwrap_err();
            assert!(error.contains(hint), "{arguments}: {error}");
        }
    }

    #[test]
    fn the_overview_counts_every_kind() {
        let overview = ask("get_overview", json!({})).unwrap();
        for part in ["last24Hours", "last7Days", "last30Days"] {
            let counts = overview["problems"][part].as_object().unwrap();
            assert_eq!(counts.len(), Kind::COUNT);
        }
        assert_eq!(overview["logs"][0]["records"], 303);
        assert_eq!(overview["newest"].as_array().unwrap().len(), 3);
    }
}
