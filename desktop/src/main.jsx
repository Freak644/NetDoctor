import React, { useState, useEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  LayoutDashboard,
  Stethoscope,
  Network,
  History,
  Wrench,
  ShieldCheck,
  RefreshCw,
  Download,
} from "lucide-react";
import { Overview } from "./Overview";
import "./style.css";

const pages = {
  Overview: LayoutDashboard,
  Diagnostics: Stethoscope,
  Interfaces: Network,
  History,
  Repairs: Wrench,
  Privacy: ShieldCheck,
};
function App() {
  const [page, setPage] = useState("Overview"),
    [data, setData] = useState(),
    [samples, setSamples] = useState([]),
    [saved, setSaved] = useState([]);
  const [offline, setOffline] = useState(true),
    [external, setExternal] = useState(false),
    [record, setRecord] = useState(false),
    [live, setLive] = useState(false);
  const [busy, setBusy] = useState(false),
    [notice, setNotice] = useState(""),
    [prompt, setPrompt] = useState(null);
  const locked = useRef(false);
  async function perform(task) {
    if (locked.current) return;
    locked.current = true;
    setBusy(true);
    setNotice("");
    try {
      await task();
    } catch (e) {
      setNotice(String(e));
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  function run() {
    return perform(async () => {
      const result = await invoke("scan", { offline, external, record });
      setData(result);
      if (result.warning) setNotice("History unavailable. " + result.warning);
      setSamples((old) => [...old, result.full.metrics].slice(-60));
    });
  }
  useEffect(() => {
    run();
  }, [offline, external]);
  useEffect(() => {
    if (!live || prompt || busy || page === "Repairs") return;
    const id = setTimeout(run, 10000);
    return () => clearTimeout(id);
  }, [live, offline, external, record, busy, prompt, page]);
  useEffect(() => {
    if (page === "History")
      invoke("history")
        .then(setSaved)
        .catch((e) => setNotice(String(e)));
  }, [page, data]);
  function navigate(name) {
    setPage(name);
    setNotice("");
    setPrompt(null);
  }
  function changeMode(local) {
    setLive(false);
    setOffline(local);
    setExternal(false);
    setData(null);
    setSamples([]);
  }
  function repair(action, confirm = false) {
    setLive(false);
    return perform(async () => {
      const text = await invoke("repair_action", { action, confirm, offline });
      if (confirm) {
        setNotice(text);
        setData(null);
      } else setPrompt({ text, apply: () => repair(action, true) });
    });
  }
  function save(redacted) {
    perform(async () => setNotice(await invoke("export_report", { redacted })));
  }
  function erase() {
    perform(async () => {
      await invoke("clear_history");
      setSaved([]);
      setSamples([]);
      setNotice("Saved checks cleared.");
    });
  }
  const checks = data?.full.checks ?? [];
  const controls = [
    ["Local only", offline, changeMode],
    [
      "External DNS + portal",
      external,
      (on) => {
        setExternal(on);
        setData(null);
      },
      offline,
    ],
    ["Save history", record, setRecord],
    ["Live · 10s", live, setLive, page === "Repairs"],
  ];
  return (
    <div className="shell">
      <aside>
        <div className="brand">
          <Activity />
          NetDoctor
        </div>
        <small>NETWORK TOOLS</small>
        {Object.entries(pages).map(([name, Icon]) => (
          <button
            key={name}
            className={page === name ? "active" : ""}
            onClick={() => navigate(name)}
          >
            <Icon />
            {name}
          </button>
        ))}
        <footer>
          <small>
            <ShieldCheck /> No telemetry
          </small>
          NetDoctor · v1.0.0
        </footer>
      </aside>
      <main>
        <header>
          <div>
            <small>
              {offline ? "LOCAL INSPECTION" : "NETWORK DIAGNOSTICS"}
            </small>
            <h1>{page}</h1>
          </div>
          <button className="primary" disabled={busy} onClick={run}>
            <RefreshCw />
            {busy ? "Working…" : "Run diagnostics"}
          </button>
        </header>
        <section className="controls">
          {controls.map(([name, on, change, disabled]) => (
            <label key={name}>
              <input
                type="checkbox"
                checked={on}
                disabled={busy || !!disabled}
                onChange={(e) => change(e.target.checked)}
              />
              {name}
            </label>
          ))}
        </section>
        {!offline && (
          <p className="warning">
            Checks contact example.com and 1.1.1.1. Direct probes can bypass app
            proxies.
            {external &&
              " Public DNS and Google's HTTP portal test are enabled."}
          </p>
        )}
        {notice && (
          <p role="status" className="message">
            {notice}
          </p>
        )}
        {page === "Overview" && (
          <Overview {...{ data, samples, offline }} go={navigate} />
        )}
        {(page === "Diagnostics" || page === "Interfaces") && (
          <article>
            <h3>Check details</h3>
            <p>
              Expand a row to inspect local output. It may contain private
              network addresses.
            </p>
            {!data && <p>Run diagnostics for a fresh report.</p>}
            {checks.map(
              (c, i) =>
                (page === "Diagnostics" ||
                  [
                    "interfaces",
                    "routes",
                    "ipv6_routes",
                    "tunnel_interfaces",
                    "dns_config",
                  ].includes(c.name)) && (
                  <details key={c.name}>
                    <summary>
                      <span className={c.status}>{c.status}</span>
                      <strong>{c.name.replaceAll("_", " ")}</strong>
                      <small>{data.summaries[i]}</small>
                    </summary>
                    <pre>{c.detail}</pre>
                  </details>
                ),
            )}
          </article>
        )}
        {page === "History" && (
          <article>
            <header>
              <h3>Saved checks</h3>
              <button
                disabled={!saved.length || busy}
                onClick={() =>
                  setPrompt({
                    text: "Delete saved checks from this account? The CLI and desktop share this file.",
                    apply: erase,
                  })
                }
              >
                Clear history
              </button>
            </header>
            <p>Up to 120 checks stay on this device. Saving is optional.</p>
            {!saved.length && (
              <p>
                No saved checks yet. Enable Save history and run diagnostics.
              </p>
            )}
            {saved
              .slice()
              .reverse()
              .map((r, i) => (
                <div key={i} className="row">
                  <small>{new Date(r.timestamp * 1000).toLocaleString()}</small>
                  <b>{r.state}</b>
                  {r.latency_ms ?? "—"} ms · {r.loss_pct ?? "—"}% loss
                </div>
              ))}
          </article>
        )}
        {page === "Repairs" && (
          <article>
            <h3>Review a repair</h3>
            <p>
              Each operation requires confirmation within 60 seconds. Run an
              online check first. Only Wi-Fi radio changes support undo.
            </p>
            {[
              ["flush-dns", "Flush DNS cache"],
              ...(data?.linux
                ? [
                    ["enable-wifi", "Enable Wi-Fi radio"],
                    ["undo", "Undo Wi-Fi repair"],
                  ]
                : []),
            ].map(([a, t]) => (
              <div className="row" key={a}>
                {t}
                <button
                  disabled={offline || !data || busy}
                  onClick={() => repair(a)}
                >
                  Preview
                </button>
              </div>
            ))}
            {offline && <p>Local only mode blocks changes.</p>}
          </article>
        )}
        {page === "Privacy" && (
          <article>
            <h3>Export the latest report</h3>
            <p>
              Redacted reports include check outcomes, timestamp and performance
              metrics. Full reports can expose addresses, interfaces and DNS
              settings.
            </p>
            <div className="row">
              Redacted JSON
              <button disabled={!data || busy} onClick={() => save(true)}>
                <Download />
                Save to Downloads
              </button>
            </div>
            <div className="row">
              Full private JSON
              <button
                disabled={!data || busy}
                onClick={() =>
                  setPrompt({
                    text: "Save raw network information to your Downloads folder?",
                    apply: () => save(false),
                  })
                }
              >
                Review export
              </button>
            </div>
            <p>
              Local only starts enabled. Online checks test example.com and
              1.1.1.1. Optional public DNS queries go to Cloudflare and Google.
              Portal detection requests an unencrypted HTTP status from Google.
            </p>
          </article>
        )}
      </main>
      {prompt && (
        <div
          className="scrim"
          role="dialog"
          aria-modal="true"
          aria-label="Confirm operation"
          onKeyDown={(e) => {
            if (e.key === "Escape") setPrompt(null);
          }}
        >
          <article>
            <h3>Confirm operation</h3>
            <p>{prompt.text}</p>
            <div className="row">
              <button autoFocus onClick={() => setPrompt(null)}>
                Cancel
              </button>
              <button
                className="primary"
                onClick={() => {
                  setPrompt(null);
                  prompt.apply();
                }}
              >
                Confirm
              </button>
            </div>
          </article>
        </div>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")).render(<App />);
