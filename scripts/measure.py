"""Measure offline CLI startup and inspection with a privacy check."""
import json
import statistics
import subprocess
import sys
import time

binary = sys.argv[1] if len(sys.argv) > 1 else "netdoctor"
times = []
for _ in range(20):
    start = time.perf_counter()
    raw = subprocess.check_output(
        [binary, "diagnose", "--offline", "--json", "--redact"], timeout=45
    )
    times.append(1000 * (time.perf_counter() - start))
    report = json.loads(raw)
    if not report["redacted"] or any("detail" in c for c in report["checks"]):
        raise SystemExit("Expected a redacted report")
print(f"20 runs, median {statistics.median(times):.1f} ms, p95 {sorted(times)[18]:.1f} ms")
