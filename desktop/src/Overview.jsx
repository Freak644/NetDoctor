import React from "react";
import { Activity, Cable, Globe, Timer, ShieldCheck } from "lucide-react";

function Trend({ samples }) {
  const top = Math.max(10, ...samples.map((s) => s.latency_ms ?? 0));
  const points = samples.map((s, i) =>
    s.latency_ms == null
      ? null
      : [
          8 + (i * 584) / Math.max(samples.length - 1, 1),
          136 - (s.latency_ms * 117) / top,
        ],
  );
  const path = points
    .map((p, i) => (p ? (points[i - 1] ? "L" : "M") + p.join(" ") : ""))
    .join(" ");
  return (
    <article className="trend">
      <header>
        <h3>Latency trend</h3>
        <small>Last {samples.length} checks</small>
      </header>
      <div className="plot">
        <svg
          viewBox="0 0 600 150"
          role="img"
          aria-label="Round trip times in milliseconds"
        >
          {[18, 57, 96, 135].map((y) => (
            <path
              key={y}
              d={"M0 " + y + "H600"}
              stroke="#293849"
              strokeDasharray="4 5"
            />
          ))}
          <path
            d={path}
            fill="none"
            stroke="#63ebc8"
            strokeWidth="3"
            strokeLinejoin="round"
          />
          {points.map(
            (p, i) =>
              p && (
                <circle key={i} cx={p[0]} cy={p[1]} r="4" fill="#63ebc8">
                  <title>{samples[i].latency_ms} ms</title>
                </circle>
              ),
          )}
        </svg>
        {!path && <span>Online checks add latency samples here.</span>}
      </div>
      <small>
        ICMP round trip ·{" "}
        {path ? "Scale 0–" + top.toFixed(1) + " ms" : "No measurements"} ·
        Missing values leave gaps
      </small>
    </article>
  );
}

export function Overview({ data, samples, offline, go }) {
  const metrics = data?.full.metrics;
  const value = (x, unit) => (x == null ? "—" : x.toFixed(1) + unit);
  const checks = data?.full.checks ?? [];
  const failed = checks.filter((c) => c.status === "fail").length;
  const status = !data
    ? "Ready"
    : offline
      ? "Local only"
      : failed
        ? "Check failed"
        : metrics.state === "HTTPS reachable"
          ? "Reachable"
          : "Unverified";
  const statCards = [
    [Globe, "Connectivity", status],
    [Timer, "Average latency", value(metrics?.latency_ms, " ms")],
    [Activity, "Packet loss", value(metrics?.loss_pct, "%")],
  ];
  const names = offline
    ? {
        interfaces: "Interfaces",
        routes: "IPv4 routes",
        dns_config: "DNS settings",
        tunnel_indicators: "Tunnels",
      }
    : {
        dns: "Name lookup",
        tcp: "TCP connection",
        https: "HTTPS",
        gateway: "Gateway",
      };
  return (
    <>
      <div className="metrics">
        {statCards.map(([Icon, title, v]) => (
          <article key={title}>
            <small>
              <Icon />
              {title}
            </small>
            <h2>{v}</h2>
          </article>
        ))}
      </div>
      <div className="split">
        <Trend samples={samples} />
        <article>
          <header>
            <h3>{offline ? "Local checks" : "Connection tests"}</h3>
            <Cable />
          </header>
          {Object.entries(names).map(([key, title]) => {
            const status = checks.find((c) => c.name === key)?.status;
            return (
              <div className="row" key={key}>
                {title}
                <span className={status}>{status ?? "—"}</span>
              </div>
            );
          })}
          <button className="link" onClick={() => go("Diagnostics")}>
            View all checks →
          </button>
        </article>
      </div>
      <article className="findings">
        <header>
          <h3>
            <ShieldCheck /> Findings
          </h3>
          {metrics && (
            <small>
              {new Date(metrics.timestamp * 1000).toLocaleTimeString()}
            </small>
          )}
        </header>
        {!data ? (
          <p>Run a check to start.</p>
        ) : (
          data.full.findings.map((n, i) => <p key={i}>{n}</p>)
        )}
        {offline && (
          <button className="link" onClick={() => go("Interfaces")}>
            Inspect network interfaces →
          </button>
        )}
      </article>
    </>
  );
}
