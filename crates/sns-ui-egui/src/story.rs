//! Plain-language journey of packets, derived from the canonical trace.
//! Presentation only: it never advances or changes the simulation.
use sns_engine::TraceEvent;
use sns_i18n::Language;
use sns_model::Project;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// A request leaves or travels forward.
    Go,
    /// Address resolution or switching, needed for the journey.
    Info,
    /// The expected answer arrived.
    Success,
    /// The packet could not get through.
    Failure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub event_index: usize,
    pub tone: Tone,
    pub text: String,
    /// Technical identifiers, shown at the Expert level only.
    pub detail: String,
}

fn text<'a>(event: &'a TraceEvent, key: &str) -> &'a str {
    event
        .payload
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("—")
}

fn device_name(project: &Project, id: &str) -> String {
    project
        .devices
        .iter()
        .find(|d| d.id.as_str() == id)
        .map(|d| sns_topology::display_label(project, d))
        .unwrap_or_else(|| id.to_owned())
}

/// One sentence for an event that matters to a learner; `None` for internal facts.
pub fn step(
    project: &Project,
    language: Language,
    index: usize,
    event: &TraceEvent,
) -> Option<Step> {
    let reason = text(event, "reason");
    let (tone, key, params, detail): (Tone, &str, Vec<(&str, String)>, String) = match event
        .kind
        .as_str()
    {
        "icmp.echo.requested" => (
            Tone::Go,
            "story_ping_sent",
            vec![("target", text(event, "destination").to_owned())],
            format!(
                "TTL {}",
                event
                    .payload
                    .get("ttl")
                    .map_or("—".into(), |v| v.to_string())
            ),
        ),
        "icmpv6.echo.request" => (
            Tone::Go,
            "story_ping_sent",
            vec![("target", text(event, "destination").to_owned())],
            format!(
                "Hop Limit {} · {}",
                event
                    .payload
                    .get("hop_limit")
                    .map_or("—".into(), |value| value.to_string()),
                text(event, "interface")
            ),
        ),
        "ndp.solicitation.sent" => (
            Tone::Info,
            "story_ndp_solicitation",
            vec![("target", text(event, "target").to_owned())],
            format!(
                "{} · {}",
                text(event, "interface"),
                text(event, "destination")
            ),
        ),
        "conntrack.verdict" => (
            if text(event, "verdict") == "drop" {
                Tone::Failure
            } else {
                Tone::Info
            },
            if text(event, "verdict") == "drop" {
                "story_conntrack_drop"
            } else {
                "story_conntrack_accept"
            },
            vec![(
                "state",
                language.text(text(event, "classification")).to_owned(),
            )],
            format!(
                "{} · {}",
                text(event, "interface"),
                text(event, "connection")
            ),
        ),
        "conntrack.expired" => (
            Tone::Info,
            "story_conntrack_expired",
            vec![("connection", text(event, "connection").to_owned())],
            String::new(),
        ),
        "ndp.advertisement.sent" => (
            Tone::Info,
            "story_ndp_advertisement",
            vec![("target", text(event, "target").to_owned())],
            text(event, "interface").to_owned(),
        ),
        "ndp.timeout" => (
            Tone::Failure,
            "story_ndp_timeout",
            vec![("target", text(event, "address").to_owned())],
            text(event, "interface").to_owned(),
        ),
        "vlan.tag_added" | "vlan.tag_removed" => (
            Tone::Info,
            if event.kind == "vlan.tag_added" {
                "story_vlan_tag_added"
            } else {
                "story_vlan_tag_removed"
            },
            vec![
                ("port", text(event, "interface").to_owned()),
                (
                    "vlan",
                    event
                        .payload
                        .get("vlan")
                        .map_or("—".into(), |value| value.to_string()),
                ),
            ],
            String::new(),
        ),
        "stp.data_blocked" => (
            Tone::Failure,
            "story_stp_data_blocked",
            vec![("port", text(event, "interface").to_owned())],
            text(event, "state").to_owned(),
        ),
        "stp.port_state"
            if text(event, "state") == "blocking" || text(event, "role") == "alternate" =>
        {
            (
                Tone::Info,
                "story_stp_port_blocked",
                vec![("port", text(event, "interface").to_owned())],
                text(event, "role").to_owned(),
            )
        }
        "stp.port_state" if text(event, "state") == "listening" => (
            Tone::Info,
            "story_stp_listening",
            vec![
                ("port", text(event, "interface").to_owned()),
                ("until", text(event, "transition_us").to_owned()),
            ],
            text(event, "role").to_owned(),
        ),
        "ethernet.dropped" if reason == "switch.demo_limit" => (
            Tone::Info,
            "switch.demo_limit",
            vec![],
            text(event, "interface").to_owned(),
        ),
        "arp.request" => (
            Tone::Info,
            "story_arp_request",
            vec![("target", text(event, "target_ip").to_owned())],
            text(event, "interface").to_owned(),
        ),
        "arp.reply" => (
            Tone::Info,
            "story_arp_reply",
            vec![],
            text(event, "interface").to_owned(),
        ),
        "switch.forward" => (Tone::Info, "story_switch_forward", vec![], ports(event)),
        "switch.flood" => (Tone::Info, "story_switch_flood", vec![], ports(event)),
        "ipv4.forwarded" => (
            Tone::Go,
            "story_forwarded",
            vec![("next_hop", text(event, "next_hop").to_owned())],
            format!(
                "{} -> {}",
                text(event, "incoming"),
                text(event, "interface")
            ),
        ),
        "ipv6.forwarded" => (
            Tone::Go,
            "story_forwarded",
            vec![("next_hop", text(event, "next_hop").to_owned())],
            format!(
                "{} → {} · Hop Limit {}",
                text(event, "ingress"),
                text(event, "interface"),
                event.payload["hop_limit"],
            ),
        ),
        "ipv6.slaac.configured" | "ipv6.dad.conflict" => {
            let configured = event.kind == "ipv6.slaac.configured";
            (
                if configured {
                    Tone::Success
                } else {
                    Tone::Failure
                },
                if configured {
                    "story_slaac_configured"
                } else {
                    "story_slaac_conflict"
                },
                vec![("address", text(event, "address").to_owned())],
                text(event, "interface").to_owned(),
            )
        }
        "icmp.echo.received" => (
            Tone::Go,
            "story_echo_received",
            vec![("source", text(event, "source").to_owned())],
            String::new(),
        ),
        "icmp.echo.reply" | "icmpv6.echo.reply" => {
            let micros: u64 = text(event, "rtt_us").parse().unwrap_or(0);
            (
                Tone::Success,
                "story_echo_reply",
                vec![
                    ("source", text(event, "source").to_owned()),
                    ("ms", format!("{}", micros.div_ceil(1000))),
                ],
                format!("rtt {micros} µs"),
            )
        }
        "icmp.error" if reason == "routing.no_route" => {
            (Tone::Failure, "story_no_route", vec![], reason.to_owned())
        }
        "icmpv6.error" if reason == "ipv6.no_route" && event.event_schema_version >= 13 => {
            (Tone::Failure, "story_no_route", vec![], reason.to_owned())
        }
        "icmp.error" if reason == "arp.timeout" => {
            (Tone::Failure, "story_arp_failed", vec![], reason.to_owned())
        }
        "icmpv6.error" if reason == "ndp.timeout" => return None,
        "icmp.error" | "icmpv6.error" => (Tone::Failure, "story_error", vec![], reason.to_owned()),
        "icmp.timeout" | "icmpv6.echo.timeout" => {
            (Tone::Failure, "story_timeout", vec![], reason.to_owned())
        }
        "dns.query.sent" => (
            Tone::Info,
            "story_dns_query",
            vec![
                ("name", text(event, "name").to_owned()),
                ("server", text(event, "server").to_owned()),
            ],
            text(event, "record_type").to_owned(),
        ),
        "dns.response.received" => {
            let response = event.payload.get("response");
            let field = |key: &str| {
                response
                    .and_then(|r| r.get(key))
                    .and_then(|v| v.as_str())
                    .unwrap_or("—")
                    .to_owned()
            };
            let value = response
                .and_then(|r| r.get("records"))
                .and_then(|r| r.as_array())
                .and_then(|r| r.first())
                .and_then(|r| r.get("value"))
                .and_then(|v| v.as_str());
            match (field("code").as_str(), value) {
                ("ok", Some(value)) => (
                    Tone::Success,
                    "story_dns_answer",
                    vec![("name", field("name")), ("address", value.to_owned())],
                    "code ok".into(),
                ),
                (code, _) => (
                    Tone::Failure,
                    "story_dns_failed",
                    vec![("name", field("name"))],
                    format!("code {code}"),
                ),
            }
        }
        "routing.dropped" if reason == "ipv4.ttl_expired" => {
            (Tone::Failure, "story_ttl", vec![], reason.to_owned())
        }
        "routing.dropped" => (Tone::Failure, "story_dropped", vec![], reason.to_owned()),
        _ => return None,
    };
    let device = device_name(project, event.device_id.as_str());
    let mut values: Vec<(&str, &str)> = vec![("device", device.as_str())];
    values.extend(params.iter().map(|(k, v)| (*k, v.as_str())));
    let text = language.format(key, &values).ok()?;
    let detail = if detail.is_empty() {
        event.kind.clone()
    } else {
        format!("{} · {detail}", event.kind)
    };
    Some(Step {
        event_index: index,
        tone,
        text,
        detail,
    })
}

fn ports(event: &TraceEvent) -> String {
    let egress = event
        .payload
        .get("egress")
        .and_then(|v| v.as_array())
        .map(|ports| {
            ports
                .iter()
                .filter_map(|p| p.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    format!("{} -> {egress}", text(event, "ingress"))
}

/// The most recent narrated steps, oldest first; scans backwards so a long trace stays cheap.
pub fn recent(
    project: &Project,
    language: Language,
    trace: &[TraceEvent],
    limit: usize,
) -> Vec<Step> {
    let mut steps: Vec<_> = trace
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(i, e)| step(project, language, i, e))
        .take(limit)
        .collect();
    steps.reverse();
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv6_journey_retells_the_neighbor_events_in_six_languages() {
        let scenario: sns_model::Scenario =
            serde_json::from_str(include_str!("../../../fixtures/valid/ipv6-scenario.json"))
                .unwrap();
        let mut engine =
            sns_engine::Engine::new(scenario, None, sns_engine::Limits::default()).unwrap();
        engine.run(5000, None).unwrap();
        for language in Language::ALL {
            for (kind, tone, address) in [
                ("ndp.solicitation.sent", Tone::Info, "2001:db8:1::3"),
                ("ndp.advertisement.sent", Tone::Info, "2001:db8:1::3"),
                ("icmpv6.echo.reply", Tone::Success, "2001:db8:1::3"),
                ("ndp.timeout", Tone::Failure, "2001:db8:1::99"),
            ] {
                let (index, event) = engine
                    .trace()
                    .iter()
                    .enumerate()
                    .find(|(_, event)| event.kind == kind)
                    .unwrap();
                let sentence = step(engine.project(), language, index, event).unwrap();
                assert_eq!(sentence.event_index, index);
                assert_eq!(sentence.tone, tone);
                assert!(sentence.text.contains(address));
                assert!(sentence.detail.starts_with(kind));
            }
        }
    }
}
