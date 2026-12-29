import argparse
import json
import sys
import threading
import time

from pss import PSS_METHOD, find_pids_with_arg, read_children, read_pss_bytes


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--interval-ms", type=float, required=True)
    return parser.parse_args()


def read_values(pids: set[int]) -> dict[int, int]:
    values: dict[int, int] = {}
    if len(pids) <= 1:
        for pid in pids:
            value = read_pss_bytes(pid)
            if value is not None:
                values[pid] = value
        return values

    def worker(pid: int) -> None:
        value = read_pss_bytes(pid)
        if value is not None:
            values[pid] = value

    threads = [threading.Thread(target=worker, args=(pid,), daemon=True) for pid in pids]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return values


def discover_children(seeds: set[int]) -> set[int]:
    discovered = set(seeds)
    queue = list(seeds)
    while queue:
        pid = queue.pop()
        for child in read_children(pid):
            if child not in discovered:
                discovered.add(child)
                queue.append(child)
    return discovered


def main() -> int:
    args = parse_args()
    if not (0 < args.interval_ms <= 10.0):
        print("interval must be in (0, 10] ms", file=sys.stderr)
        return 2
    interval_s = args.interval_ms / 1000.0
    lock = threading.Lock()
    state = {"new_roots": [], "match": None}
    stop = threading.Event()

    def reader() -> None:
        for line in sys.stdin:
            parts = line.strip().split(" ", 1)
            if not parts or not parts[0]:
                continue
            if parts[0] == "STOP":
                stop.set()
                return
            if parts[0] == "ROOT" and len(parts) > 1 and parts[1].strip().isdigit():
                with lock:
                    state["new_roots"].append(int(parts[1].strip()))
            elif parts[0] == "MATCH" and len(parts) > 1:
                with lock:
                    state["match"] = parts[1].strip()
        stop.set()

    threading.Thread(target=reader, daemon=True).start()
    print("READY", flush=True)
    tracked: set[int] = set()
    samples: list[tuple[float, int, int]] = []
    next_sample = time.monotonic()
    while not stop.is_set():
        with lock:
            new_roots = list(state["new_roots"])
            state["new_roots"].clear()
            match = state["match"]
        tracked.update(new_roots)
        seeds = set(tracked)
        if match:
            matched = find_pids_with_arg(match)
            if matched:
                seeds.update(matched)
                with lock:
                    if state["match"] == match:
                        state["match"] = None
        if not seeds:
            stop.wait(0.001)
            next_sample = time.monotonic()
            continue
        discovered = discover_children(seeds)
        values = read_values(discovered)
        if values:
            tracked = set(values.keys())
            samples.append((time.monotonic(), sum(values.values()), len(values)))
        next_sample += interval_s
        delay = next_sample - time.monotonic()
        if delay > 0:
            stop.wait(delay)
        else:
            next_sample = time.monotonic()
    with lock:
        new_roots = list(state["new_roots"])
        state["new_roots"].clear()
        match = state["match"]
    tracked.update(new_roots)
    seeds = set(tracked)
    if match:
        seeds.update(find_pids_with_arg(match))
    if seeds:
        values = read_values(discover_children(seeds))
        if values:
            samples.append((time.monotonic(), sum(values.values()), len(values)))
    if not samples:
        samples.append((time.monotonic(), 0, 0))
    peak = max(sample[1] for sample in samples)
    peak_processes = max(sample[2] for sample in samples)
    gaps = [
        (samples[index][0] - samples[index - 1][0]) * 1000.0
        for index in range(1, len(samples))
    ]
    result = {
        "peak_pss_bytes": int(peak),
        "pss_samples": len(samples),
        "pss_observed_max_gap_ms": round(max(gaps), 3) if gaps else 0.0,
        "pss_method": PSS_METHOD,
        "pss_peak_process_count": int(peak_processes),
    }
    print(json.dumps(result), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
